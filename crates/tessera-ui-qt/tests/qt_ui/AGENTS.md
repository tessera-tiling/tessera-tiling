# crates/tessera-ui-qt/tests/qt_ui

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
The `qt_ui` binary: every Qt test that runs on the offscreen platform, in one process. `main.rs` lists the modules and documents what the binary does not prove (Plasma styling, layer-shell on a live compositor, GNOME Shell extension, live Plasma fonts, Orca output).

## Key Files
| File | Description |
|---|---|
| `main.rs` | Binary entry, module list, `UNRUN` exit handling |
| `escape.rs, hud.rs, hud_button.rs, locale.rs, question_dialog.rs, save_toast.rs, shim_load.rs, installed_probe.rs` | Single-topic modules: Escape handling, HUD, the button of its card, locale, question dialog, toast/failure band, shim loading, live-item probe of real pages |
| `icon_probe.rs` | The Qt dump reports only the image load states QML exposes |
| `window_contract.rs` | The Qt window host obeys the `WindowController` contract |

## Subdirectories
| Directory | Purpose |
|---|---|
| `components/` | The Qt binding of the Preferences components, each loaded by the real QML engine: rows and controls, rule and layout editors, the gallery, the About and diagnostics pages |
| `pages/` | Pages of the Preferences window that own their own bridge: areas, layouts, shortcuts, save toast |
| `provider/` | The Qt provider itself: its place in the provider registry, peer factory, the toast the bridge hands to QML, translators, wake trigger, chords and drawn-value probes |
| `window/` | The Preferences window as a whole: sidebar, header, pages, shortcut rows and frame |

## For AI Agents

### Working In This Directory
Add a module under the folder that matches what it proves and register it in that folder's `mod.rs`. The binary is opt-in (`test = false`, `harness = false`) and exits 3 when a prerequisite is missing.

### Testing Requirements
`env QT_QPA_PLATFORM=offscreen cargo test -p tessera-ui-qt --test qt_ui`; one module: append `-- qt_ui::components::rules_editor` (substring filter on the module path).

## Dependencies

### Internal
`../support/`, `tessera-ui-qt` (`platform::shim`, `Root`), `tessera-ui-test-support`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
