# MiniMax Code Data Source (Experimental)

> MiniMax Code support is experimental. Expect breaking changes while both ccusage and [MiniMax Code](https://www.npmjs.com/package/@minimax-ai/code) continue to evolve.

ccusage reads MiniMax Code (`mcode`) session logs as one of its supported local data sources and exposes the same focused and unified reports as the other sources.

## Usage

```sh
# Daily MiniMax Code usage
ccusage mcode daily

# Weekly MiniMax Code usage
ccusage mcode weekly

# Monthly MiniMax Code usage
ccusage mcode monthly

# MiniMax Code sessions
ccusage mcode session

# Include MiniMax Code in the default all-source report
ccusage daily
```

## Data Location

The CLI reads session files from `MINIMAX_DATA_DIR` (defaults to `~/.minimax`), the same variable MiniMax Code uses for its data directory. `MINIMAX_DATA_DIR` can be one directory or a comma-separated list of directories.

```text
~/.minimax/v2/sessions/<yyyy>/<mm>/<dd>/<time>-session_<id>/messages.jsonl
~/.minimax/v2/sessions/<yyyy>/<mm>/<dd>/<time>-session_<id>/snapshots/g<generation>--<id>.jsonl
```

Compaction moves the active `messages.jsonl` into `snapshots/`, so both are read and each message ID counts once per session. Sub-agents write their own session directories. Session reports show the session ID that `mcode --session <id>` accepts.

## Token Mapping

Only `assistant` messages with non-zero usage are counted.

- **Input tokens** - `usage.input`
- **Output tokens** - `usage.output`
- **Cache read tokens** - `usage.cacheRead`
- **Cache creation tokens** - `usage.cacheWrite`

## Cost Calculation

MiniMax Code records every cost field as zero, so ccusage always estimates cost from token counts and model pricing.

## Environment Variables

| Variable           | Description                                                                       |
| ------------------ | --------------------------------------------------------------------------------- |
| `MINIMAX_DATA_DIR` | Override the data directory, or comma-separated data directories, of MiniMax Code |

## Troubleshooting

::: details No MiniMax Code usage data found
Ensure session directories exist under `~/.minimax/v2/sessions/`. Set `MINIMAX_DATA_DIR` if your MiniMax Code data lives elsewhere.
:::
