# crates/tessera-ui/src/preferences/change

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Parts of `PreferencesChange` (`../change.rs`).

## Key Files
| File | Description |
|---|---|
| `actions.rs` | The control ids and command action names a `PreferencesChange` maps to |
| `failure.rs` | `ChangeFailure`: why the session refused a change |

## For AI Agents
- Every change variant needs a control id in `preference_control_id`. Add it to `action_names` and `action_request` only if a named action triggers it.
- Tests: `cargo nextest run --locked -p tessera-ui --all-features`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
