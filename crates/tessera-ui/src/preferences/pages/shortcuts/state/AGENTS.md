# crates/tessera-ui/src/preferences/pages/shortcuts/state

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Handlers of `ShortcutsPageState` (`../state.rs`).

## Key Files
| File | Description |
|---|---|
| `events.rs` | What the reader did on the Shortcuts page |
| `bases.rs` | Editing the base combinations |
| `search.rs` | The search anchors, the filter choices and revealing a command |
| `speech.rs` | What a screen reader hears after an input on the page |

## For AI Agents
- Pure data and rules; no toolkit widget, OS handle or platform `cfg`.
- Tests: `cargo nextest run --locked -p tessera-ui -E '(binary(=ui_a) and test(/^pages_shortcuts_state::/)) or (binary(=ui_a) and test(/^shortcut_announcements::/))'`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
