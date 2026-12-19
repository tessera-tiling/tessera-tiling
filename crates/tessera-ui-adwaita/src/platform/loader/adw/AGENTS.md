# crates/tessera-ui-adwaita/src/platform/loader/adw

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Typed wrappers over resolved libadwaita C functions, grouped by area as `impl Adw` blocks. `adw.rs` in the parent holds the `Adw` type, `assert_gtk_main_thread` and `assert_widget_type`.

## Key Files
| File | Description |
|---|---|
| `dialogs.rs` | `AdwDialog` presentation and `AdwAlertDialog` responses; `ResponseAppearance` mirrors `AdwResponseAppearance`. |
| `style.rs` | `AdwStyleManager` of the default display. |
| `toasts.rs` | `AdwToastOverlay` toast display. |

## For AI Agents

### Working In This Directory
Each new function needs an `ADW_CONTRACT` entry, a main-thread assertion and a `# Errors` doc returning `NativeError`. Keep the file split by libadwaita area.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-adwaita --lib platform::loader` (display-bound cases are `#[ignore]`d; run them under `xvfb-run -a dbus-run-session`).

## Dependencies

### Internal
`crate::platform::loader::AdwLibrary`, `crate::error::NativeError`.

### External
`gtk4`, `glib`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
