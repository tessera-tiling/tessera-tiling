# crates/tessera-app/src/wiring/preferences

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Handlers for each change the preferences window sends, plus the model snapshot it renders. The session stays the source of truth: a change is applied, saved and rolled back on failure.

## Key Files
| File | Description |
|---|---|
| `appearance.rs` | Language, decorations, notifications and the HUD. |
| `autostart.rs` | Start at login. |
| `behavior.rs` | Commands, the mouse, window moves, the overflow rule and the MCP listener. |
| `floating.rs` | Floating rules and workspace assignments. |
| `layout.rs` | Layout selection, cycle, scope, arrangement and per-workspace layout. |
| `margins.rs` | Margin, padding and minimum size. |
| `shortcuts.rs` | Shortcut changes; each has its own rollback (file and registration). |
| `support.rs` | Support opt-out, pasted supporter key, notice-shown mark. |
| `profiles.rs` | The profile chosen by hand or Automatic, and the folder of the configuration file. |
| `model.rs` | `preferences_model`: the snapshot the window renders, Debug tab rows included. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `floating/` | Rule and assignment handlers with tests (see `floating/AGENTS.md`) |
| `model/` | Model parts: About facts, unavailable controls, reasons and tests (see `model/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- The UI sends neutral events; the session changes state. Do not read native controls back and do not hold defaults in the UI crates.
- Text and sections come from `tessera-ui` and `tessera-i18n`; the availability matrix here is a charter known deviation.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test preferences preferences_flow::`, `--test lifecycle config::`, `--test preferences ui_and_parity::`, `--test layouts workspace_layouts::`.

## Dependencies

### Internal
`tessera_ui`, `tessera_settings`, `tessera_config`, `tessera_core`, `tessera_i18n`, `super`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
