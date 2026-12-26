# crates/tessera-app/src/wiring/preferences/model

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Parts of the preferences model snapshot: the About and Debug facts, controls the session cannot back, and the reasons a row is unavailable.

## Key Files
| File | Description |
|---|---|
| `about.rs` | Facts the About and Debug panes state. |
| `controls.rs` | `unavailable_controls`: controls the session cannot back. |
| `reasons.rs` | Reasons a row is unavailable; `shortcut_collision_text`, `shortcut_collision_holder`. |
| `tests.rs, private_state.rs` | Unit tests (`private_state.rs`: model checks that set private session state; the rest is in `tests/preferences/preferences_model_*.rs`). |

## For AI Agents

### Working In This Directory
The availability matrix and macOS shortcut withholding are charter known deviations; add no further matrix rules here.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --lib wiring::preferences::model`; `cargo nextest run --locked -p tessera-app --test preferences preferences_flow::`.

## Dependencies

### Internal
`tessera_backend`, `tessera_i18n`, `tessera_ui`, `super`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
