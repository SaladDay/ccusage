# ccusage-adapter-mcode

The MiniMax Code adapter: it turns per-session `messages.jsonl` files and their
compaction snapshots into the usage entries the reports render.

## Data source

- `${MINIMAX_DATA_DIR:-~/.minimax}/v2/sessions/**/messages.jsonl`
- `${MINIMAX_DATA_DIR:-~/.minimax}/v2/sessions/**/snapshots/*.jsonl`

Only `assistant` messages with usage count. Compaction moves the active file into
`snapshots/`, so a message present in both counts once per session. Usage records
without a valid timestamp are skipped with a diagnostic. MiniMax Code writes zero
costs, so cost is always calculated from tokens.

## Build layer

Built in the `adapters` Crane artifact layer.
