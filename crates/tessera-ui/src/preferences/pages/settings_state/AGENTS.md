# crates/tessera-ui/src/preferences/pages/settings_state

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Handlers of `SettingsState` (`../settings_state.rs`), the driver of the settings pages.

## Key Files
| File | Description |
|---|---|
| `inputs.rs` | The inputs of the pages (sides and rows): send and settle |
| `status.rs` | The screen state of the pages and the answers they wait for |

## For AI Agents
- Pure data and rules; no toolkit widget, OS handle or platform `cfg`.
- Tests: `cargo nextest run --locked -p tessera-ui -E '(binary(=ui_d) and test(/^settings_requests::/)) or (binary(=ui_a) and test(/^settings_state_draft::/)) or (binary(=ui_a) and test(/^pages_settings::/))'`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
