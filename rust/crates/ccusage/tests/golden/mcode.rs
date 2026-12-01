use std::ffi::OsString;
use std::path::{Path, PathBuf};

use ccusage_test_support::{Instant, instant, set_modified};

const FLASH: &str = "MiniMax-M3.1-Flash";
const M3: &str = "MiniMax-M3";
const UNPRICED: &str = "minimax-mystery-1";

fn assistant(id: &str, at: &str, model: &str, usage: &str) -> String {
    format!(
        r#"{{"message_id":"{id}","turn_id":"turn_1","message":{{"role":"assistant","content":[],"api":"anthropic-messages","provider":"minimax_api","model":"{model}","usage":{{{usage},"cost":{{"input":0,"output":0,"cacheRead":0,"cacheWrite":0,"total":0}}}},"stopReason":"stop","timestamp":{timestamp}}}}}"#,
        timestamp = instant(at).millis()
    )
}

pub(crate) fn seed(root: &Path) -> Vec<(&'static str, Vec<OsString>)> {
    let data = root.join("mcode/.minimax");
    let sessions = data.join("v2/sessions");
    let write = |path: PathBuf, lines: &[String], modified: Instant| {
        std::fs::create_dir_all(path.parent().expect("fixture file has a parent"))
            .expect("failed to create MiniMax Code fixture directory");
        std::fs::write(&path, lines.join("\n")).expect("failed to write MiniMax Code fixture file");
        set_modified(&path, modified);
    };

    let a1 = assistant(
        "msg-a1",
        "2025-12-30T10:00:00Z",
        FLASH,
        r#""input":1000,"output":200,"cacheRead":4000,"cacheWrite":300,"totalTokens":5500"#,
    );
    let a2 = assistant(
        "msg-a2",
        "2025-12-31T14:59:59Z",
        FLASH,
        r#""input":700,"output":150,"cacheRead":2500,"cacheWrite":0,"totalTokens":3350"#,
    );
    let session_a = sessions.join("2025/12/30/09-59-00-000-session_bXZzX2E");
    write(
        session_a.join("snapshots/g000000000000--ctx_a.jsonl"),
        &[
            r#"{"message_id":"msg-user-a","turn_id":"turn_1","message":{"role":"user","content":[{"type":"text","text":"hi"}],"timestamp":1767088740000}}"#.to_string(),
            a1.clone(),
            a2.clone(),
        ],
        instant("2025-12-31T15:00:00Z"),
    );
    write(
        session_a.join("messages.jsonl"),
        &[
            r#"{"message_id":"msg-summary-a","turn_id":"turn_2","message":{"role":"compactionSummary","summary":"hi","tokensBefore":3350,"timestamp":1767196800000}}"#.to_string(),
            a2,
            assistant(
                "msg-a3",
                "2025-12-31T15:30:00Z",
                M3,
                r#""input":300,"output":80,"cacheRead":1200,"cacheWrite":0,"totalTokens":1580"#,
            ),
            assistant(
                "msg-a4",
                "2026-01-01T12:00:00Z",
                UNPRICED,
                r#""input":50,"output":5,"cacheRead":0,"cacheWrite":0,"totalTokens":55"#,
            ),
            assistant(
                "msg-a5",
                "2026-01-01T12:01:00Z",
                FLASH,
                r#""input":0,"output":0,"cacheRead":0,"cacheWrite":0,"totalTokens":0"#,
            ),
            r#"{"message_id":"msg-a6","turn_id":"turn_2","message":{"role":"assistant","model":"MiniMax-M3.1-Flash","usage":{"input":9999,"output":9999}}}"#.to_string(),
            r#"{"message_id":"msg-a7","turn_id":"turn_2","message":{"role":"assistant","model":"MiniMax-M3.1-Flash","usage":{"input":9999,"#.to_string(),
        ],
        instant("2026-01-02T08:00:00Z"),
    );
    write(
        sessions.join("2025/12/27/22-00-00-000-session_bXZzX3N0YWxl/messages.jsonl"),
        &[assistant(
            "msg-stale",
            "2025-12-27T22:00:00Z",
            FLASH,
            r#""input":100,"output":50,"cacheRead":0,"cacheWrite":0,"totalTokens":150"#,
        )],
        instant("2025-12-27T22:00:00Z"),
    );
    write(
        sessions.join("2026/01/01/09-00-00-000-session_bXZzX2NoaWxk/messages.jsonl"),
        &[assistant(
            "msg-b1",
            "2026-01-01T09:00:00Z",
            FLASH,
            r#""input":250,"output":50,"cacheRead":128,"cacheWrite":0,"totalTokens":428"#,
        )],
        instant("2026-01-01T09:00:00Z"),
    );
    write(
        data.join("v2/observability/events/2025/12/31/runtime-events-2025-12-31.jsonl"),
        &[assistant(
            "msg-ignored",
            "2025-12-31T12:00:00Z",
            FLASH,
            r#""input":9999,"output":9999,"cacheRead":0,"cacheWrite":0,"totalTokens":19998"#,
        )],
        instant("2025-12-31T12:00:00Z"),
    );

    vec![(
        "MINIMAX_DATA_DIR",
        vec![
            data.into_os_string(),
            root.join("mcode/missing").into_os_string(),
        ],
    )]
}
