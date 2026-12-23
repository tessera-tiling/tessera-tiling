# crates/tessera-ui/src/view_model/pages/rules/state

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
The two parts of `RulesState` (`../state.rs`).

## Key Files
| File | Description |
|---|---|
| `asks.rs` | The changes that the Rules page asks the session for: add, replace, remove, enable, move and undo. |
| `settle.rs` | How a pending change settles when the session answers. |

## For AI Agents
`cargo nextest run --locked -p tessera-ui --test rules_state --test rules_edit --test rules_undo`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
