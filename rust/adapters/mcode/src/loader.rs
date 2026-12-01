use ccusage_adapter_common::{dedupe::dedupe_first_wins, read_units_flat, source::LoadContext};

use crate::{LoadedEntry, Result};

use super::{
    parser::{entry_key, read_message_file},
    paths::discover_message_files,
};

pub(crate) fn load_entries(cx: &LoadContext<'_>) -> Result<Vec<LoadedEntry>> {
    let mut files = discover_message_files(cx.diagnostics);
    let stale = cx.stale_files();
    files.retain(|file| !stale(file));
    let pricing = cx.pricing.table(cx.shared.mode);
    let loaded = read_units_flat(&files, cx.shared.single_thread, cx.diagnostics, |file| {
        read_message_file(file, cx.window.timezone(), pricing, cx.diagnostics)
    });
    let mut entries = dedupe_first_wins(loaded, entry_key)
        .into_iter()
        .map(|entry| entry.entry)
        .collect::<Vec<_>>();
    LoadedEntry::sort_by_timestamp(&mut entries);
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::super::paths::MINIMAX_DATA_DIR_ENV;
    use ccusage_core::{PricingMap, SkipKind, cli::SharedArgs};
    use ccusage_test_support::{Environment, fs_fixture};

    fn assistant(id: &str, timestamp: &str, usage: &str) -> String {
        format!(
            r#"{{"message_id":"{id}","turn_id":"turn_1","message":{{"role":"assistant","content":[],"api":"anthropic-messages","provider":"minimax_api","model":"MiniMax-M3.1-Flash","usage":{usage},"stopReason":"stop","timestamp":{timestamp}}}}}"#
        )
    }

    #[test]
    fn counts_compacted_and_active_messages_once_each() {
        ccusage_test_support::install_pricing_snapshots();
        let first = assistant(
            "msg-1",
            "1796092632006",
            r#"{"input":13529,"output":34,"cacheRead":1920,"cacheWrite":0,"totalTokens":15483,"cost":{"total":0}}"#,
        );
        let second = assistant(
            "msg-2",
            "1796092636667",
            r#"{"input":175,"output":3,"cacheRead":15360,"cacheWrite":10,"totalTokens":15548,"cost":{"total":0}}"#,
        );
        let fixture = fs_fixture!({
            "v2/sessions/2026/12/01/02-37-11-716-session_bXZzX2E/snapshots/g000000000000--ctx_1.jsonl": [
                r#"{"message_id":"msg-user","turn_id":"turn_1","message":{"role":"user","content":[{"type":"text","text":"usage"}],"timestamp":1796092631716}}"#,
                &first,
                &second,
            ]
            .join("\n"),
            "v2/sessions/2026/12/01/02-37-11-716-session_bXZzX2E/messages.jsonl": [
                r#"{"message_id":"msg-summary","turn_id":"turn_2","message":{"role":"compactionSummary","summary":"usage","tokensBefore":15548,"timestamp":1796092700000}}"#,
                &second,
            ]
            .join("\n"),
        });
        Environment::with_var(MINIMAX_DATA_DIR_ENV, fixture.root()).run(|| {
            let shared = SharedArgs {
                timezone: Some(ccusage_core::cli::ReportTimezone::UTC),
                ..SharedArgs::default()
            };
            let entries = ccusage_adapter_common::testing::entries(
                &crate::SOURCE,
                &shared,
                Default::default(),
                Some(&PricingMap::load_embedded()),
            )
            .unwrap();

            assert_eq!(entries.len(), 2);
            assert_eq!(entries[0].date.to_string(), "2026-12-01");
            assert_eq!(entries[0].session_id.as_ref(), "mvs_a");
            assert_eq!(entries[0].model.as_deref(), Some("MiniMax-M3.1-Flash"));
            assert_eq!(entries[0].usage.input_tokens, 13529);
            assert_eq!(entries[0].usage.output_tokens, 34);
            assert_eq!(entries[0].usage.cache_read_input_tokens, 1920);
            assert_eq!(entries[1].usage.cache_creation_input_tokens, 10);
            assert!(entries.iter().all(|entry| entry.cost > 0.0));
        })
    }

    #[test]
    fn skips_usage_without_a_timestamp_with_a_diagnostic() {
        let fixture = fs_fixture!({
            "v2/sessions/2026/12/01/02-37-11-716-session_bXZzX2E/messages.jsonl": [
                r#"{"message_id":"msg-1","message":{"role":"assistant","model":"MiniMax-M3.1-Flash","usage":{"input":100,"output":20}}}"#,
                &assistant("msg-2", "1796092632006", r#"{"input":0,"output":0,"cacheRead":0,"cacheWrite":0}"#),
            ]
            .join("\n"),
        });
        let (entries, diagnostics) = Environment::with_var(MINIMAX_DATA_DIR_ENV, fixture.root())
            .run(|| {
                ccusage_adapter_common::testing::load_entries(
                    &crate::SOURCE,
                    &SharedArgs::default(),
                    Default::default(),
                    Some(&PricingMap::load_embedded()),
                )
                .unwrap()
            });

        assert!(entries.is_empty());
        assert_eq!(diagnostics.skipped(SkipKind::InvalidTimestamp), 1);
    }
}
