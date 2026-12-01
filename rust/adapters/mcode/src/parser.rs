use std::{path::Path, sync::Arc};

use ccusage_adapter_common::{jsonl, units::UnitError};
use ccusage_core::{
    Skip, SkipKind,
    cost::{EntryPricing, PriceTable, UsageGranularity, price_entry},
    pricing::MatchKind,
};
use jiff::tz::TimeZone as JiffTimeZone;
use serde::Deserialize;
use serde_json::Value;

use super::paths;
use crate::{Diagnostics, LoadedEntry, TimestampMs, TokenUsageRaw, date_at, fast::LinePrefilter};

#[derive(Debug, Deserialize)]
struct McodeLine {
    #[serde(default, deserialize_with = "jsonl::non_empty_string")]
    message_id: Option<String>,
    message: Option<McodeMessage>,
}

#[derive(Debug, Deserialize)]
struct McodeMessage {
    #[serde(default, deserialize_with = "jsonl::non_empty_string")]
    role: Option<String>,
    #[serde(default, deserialize_with = "jsonl::non_empty_string")]
    model: Option<String>,
    usage: Option<McodeUsage>,
    #[serde(default, deserialize_with = "jsonl::lenient_i64")]
    timestamp: Option<i64>,
}

// NOTE(2026-12-01, MiniMax Code 0.7.10): MiniMax Code records Anthropic-style disjoint counters: `input` excludes `cacheRead` and `cacheWrite`. It writes every `cost` field as zero, so cost is calculated from tokens.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct McodeUsage {
    #[serde(default, deserialize_with = "jsonl::lenient_u64")]
    input: u64,
    #[serde(default, deserialize_with = "jsonl::lenient_u64")]
    output: u64,
    #[serde(default, deserialize_with = "jsonl::lenient_u64")]
    cache_read: u64,
    #[serde(default, deserialize_with = "jsonl::lenient_u64")]
    cache_write: u64,
}

pub(super) struct McodeEntry {
    pub(super) entry: LoadedEntry,
    message_id: Option<String>,
}

pub(super) fn read_message_file(
    file: &Path,
    tz: &JiffTimeZone,
    pricing: PriceTable<'_>,
    diagnostics: &Diagnostics,
) -> Result<Vec<McodeEntry>, UnitError> {
    let prefilter = LinePrefilter::all(&[br#""usage""#]);
    let session_id: Arc<str> = Arc::from(paths::session_id(file));
    let mut entries = Vec::new();
    jsonl::read_records::<McodeLine>(
        file,
        Some(&prefilter),
        diagnostics,
        is_usage,
        |number, line, diagnostics| {
            let Some(message) = line.message else {
                return;
            };
            let Some(usage) = message
                .usage
                .filter(|_| message.role.as_deref() == Some("assistant"))
            else {
                return;
            };
            let usage = TokenUsageRaw {
                input_tokens: usage.input,
                output_tokens: usage.output,
                cache_creation_input_tokens: usage.cache_write,
                cache_read_input_tokens: usage.cache_read,
                speed: None,
                cache_creation: None,
            };
            if ccusage_core::total_usage_tokens(usage) == 0 {
                return;
            }
            let Some(timestamp) = message.timestamp.and_then(TimestampMs::from_instant_millis)
            else {
                diagnostics.record(Skip::record(
                    file,
                    number,
                    SkipKind::InvalidTimestamp,
                    "MiniMax Code usage has no valid timestamp",
                ));
                return;
            };
            let model = message.model.unwrap_or_else(|| "unknown".to_string());
            let candidates = [(model.as_str(), MatchKind::Fuzzy)];
            let priced = price_entry(
                EntryPricing {
                    granularity: UsageGranularity::Request,
                    usage,
                    reasoning_tokens: 0,
                    reported_model: Some(&model),
                    candidates: &candidates,
                    stored_cost: None,
                    timestamp: Some(timestamp),
                },
                pricing,
            );
            let (cost, estimated_pricing) = (priced.cost, priced.estimated);
            let missing_pricing_model = priced
                .missing_pricing
                .then(|| ccusage_core::model_aliases::resolve_model_name(&model).into_owned());
            entries.push(McodeEntry {
                message_id: line.message_id,
                entry: LoadedEntry {
                    date: date_at(timestamp, tz),
                    timestamp,
                    project: Arc::from("mcode"),
                    session_id: Arc::clone(&session_id),
                    project_path: Arc::from("MiniMax Code"),
                    cost,
                    extra_total_tokens: 0,
                    credits: None,
                    message_count: None,
                    model: Some(model),
                    usage_limit_reset_time: None,
                    missing_pricing_model,
                    estimated_pricing,
                    usage,
                    message_id: None,
                    version: None,
                    recorded_cost: None,
                    stored_cost: None,
                },
            });
        },
    )?;
    Ok(entries)
}

fn is_usage(value: &Value) -> bool {
    value
        .get("message")
        .is_some_and(|message| message.get("usage").is_some())
}

/// A compaction snapshot and the active file can both hold a message, so a session counts each message ID once.
pub(super) fn entry_key(entry: &McodeEntry) -> String {
    let usage = entry.entry.usage;
    serde_json::json!([
        entry.entry.session_id.as_ref(),
        entry.message_id,
        entry.entry.timestamp.as_millis(),
        usage.input_tokens,
        usage.output_tokens,
        usage.cache_read_input_tokens,
        usage.cache_creation_input_tokens,
    ])
    .to_string()
}
