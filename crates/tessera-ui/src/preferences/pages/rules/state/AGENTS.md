# crates/tessera-ui/src/preferences/pages/rules/state

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Handlers of `RulesPageState` (`../state.rs`).

## Key Files
| File | Description |
|---|---|
| `events.rs` | What the reader did on the Rules page and in the editor dialog |
| `editing.rs` | Opening, saving and closing the rule editor |
| `moves.rs` | Moving, removing and restoring rules |
| `pick.rs` | Picking the tested window by click |

## For AI Agents
- Pure data and rules; no toolkit widget, OS handle or platform `cfg`.
- Tests: `cargo nextest run --locked -p tessera-ui -E 'binary(=ui_b) and test(/^pages_rules_state::/)'`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
