use std::path::{Path, PathBuf};

use ccusage_adapter_common::{
    collect_files_with_extension,
    roots::{self, RootsEnv},
};
use ccusage_core::Diagnostics;

pub(super) const MINIMAX_DATA_DIR_ENV: &str = "MINIMAX_DATA_DIR";

fn roots() -> Vec<PathBuf> {
    roots::resolve(RootsEnv::List(MINIMAX_DATA_DIR_ENV), || {
        crate::cli::home::home_dir()
            .map(|home| home.join(".minimax"))
            .into_iter()
            .collect()
    })
}

// NOTE(2026-12-01, MiniMax Code 0.7.10): Compaction moves the active `messages.jsonl` into `snapshots/g<generation>--<id>.jsonl` and starts a new one, so earlier usage lives only in the snapshots.
pub(super) fn discover_message_files(diagnostics: &Diagnostics) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for root in roots() {
        collect_files_with_extension(&root.join("v2/sessions"), "jsonl", &mut files, diagnostics);
    }
    files.retain(|file| session_dir(file).is_some());
    files.sort();
    files.dedup();
    files
}

fn session_dir(file: &Path) -> Option<&Path> {
    let parent = file.parent()?;
    if file.file_name()? == "messages.jsonl" {
        Some(parent)
    } else if parent.file_name()? == "snapshots" {
        parent.parent()
    } else {
        None
    }
}

/// Directories are named `<time>-session_<base64url session ID>`; the decoded ID is the one `mcode --session` accepts.
pub(super) fn session_id(file: &Path) -> String {
    let name = session_dir(file)
        .and_then(Path::file_name)
        .and_then(|name| name.to_str())
        .unwrap_or("unknown");
    name.split_once("session_")
        .and_then(|(_, encoded)| decode_base64url(encoded))
        .unwrap_or_else(|| name.to_string())
}

fn decode_base64url(encoded: &str) -> Option<String> {
    let mut bytes = Vec::new();
    let (mut buffer, mut bits) = (0u32, 0);
    for byte in encoded.bytes() {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'-' => 62,
            b'_' => 63,
            _ => return None,
        };
        buffer = (buffer << 6) | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            bytes.push((buffer >> bits) as u8);
        }
    }
    String::from_utf8(bytes).ok().filter(|id| !id.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ccusage_test_support::{Environment, fs_fixture};

    #[test]
    fn discovers_active_and_compacted_message_files() {
        let fixture = fs_fixture!({
            "v2/sessions/2026/12/01/02-37-11-716-session_bXZzX2E/messages.jsonl": "",
            "v2/sessions/2026/12/01/02-37-11-716-session_bXZzX2E/snapshots/g000000000000--ctx_1.jsonl": "",
            "v2/sessions/2026/12/01/02-37-11-716-session_bXZzX2E/other.jsonl": "",
            "v2/observability/events/2026/12/01/runtime-events-2026-12-01.jsonl": "",
        });
        Environment::with_var(MINIMAX_DATA_DIR_ENV, fixture.root()).run(|| {
            let files = discover_message_files(&Diagnostics::new("mcode"));

            assert_eq!(
                files,
                [
                    fixture.path("v2/sessions/2026/12/01/02-37-11-716-session_bXZzX2E/messages.jsonl"),
                    fixture.path("v2/sessions/2026/12/01/02-37-11-716-session_bXZzX2E/snapshots/g000000000000--ctx_1.jsonl"),
                ]
            );
            assert!(files.iter().all(|file| session_id(file) == "mvs_a"));
        })
    }

    #[test]
    fn keeps_the_directory_name_when_the_session_id_does_not_decode() {
        assert_eq!(
            session_id(Path::new("sessions/2026/12/01/legacy/messages.jsonl")),
            "legacy"
        );
    }
}
