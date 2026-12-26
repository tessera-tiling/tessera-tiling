# crates/tessera-ui/src/preferences/pages/layouts

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Parts of the Layouts page tree (`../layouts.rs`).

## Key Files
| File | Description |
|---|---|
| `gallery.rs` | The layout gallery: the cycle, its rows and the main pane options |
| `detail.rs` | The detail of the chosen layout: options, split and monitors |
| `table.rs` | The table of where each layout is used, per area |
| `behavior.rs` | The behavior cards: new windows, main pane and placement steps |
| `custom.rs` | The custom layout card: the folder it reads, the sample and the check command |
| `ids.rs` | The node ids of the page |

## For AI Agents
- Pure data and rules; no toolkit widget, OS handle or platform `cfg`.
- Tests: `cargo nextest run --locked -p tessera-ui -E '(binary(=ui_b) and test(/^pages_layouts::/)) or (binary(=ui_b) and test(/^pages_layouts_state::/))'`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
