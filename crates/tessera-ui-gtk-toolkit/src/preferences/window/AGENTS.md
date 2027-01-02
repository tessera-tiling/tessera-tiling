# crates/tessera-ui-gtk-toolkit/src/preferences/window

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Parts of the Preferences window assembled by `../window.rs`: the realization of one page, the question host, keyboard focus and the page header. The window is the `WindowHost` of the core `WindowController`; these files decide nothing.

## Key Files
| File | Description |
|---|---|
| `page.rs` | `PageView`: the `PageRenderer` of GTK. Realizes the tree of the page the controller holds; the names the search and the accessibility tree find by are in `page/names.rs`, the key controller of the Layouts gallery and the key caps of its order hint in `page/keys.rs`, the Rules editor sheet in `page/editor.rs`. |
| `present.rs` | `PreferencesServices` and `present_preferences*`: opening the window. |
| `build.rs`, `drive.rs` | `App` parts: building and rendering the window; applying changes, timers, ticks and teardown. |
| `native.rs` | `NativeWindow`: what the window reads back for the controller and the tests. |
| `question.rs` | `Question`: shows the tree of the controller's question as a modal alert of the look and reports its presses and its close as `WindowInput`s. |
| `focus.rs` | `focus_widget`, `find_anchor`: the control a node names, and the widget tree that holds it. |
| `header.rs` | `PageHeader`: the title of the page on screen and the width report. |
| `tests.rs` | Unit tests of the window host (pages in a window, live session). |

## Subdirectories
| Directory | Purpose |
|---|---|
| `page/` | Parts of `PageView` (see `page/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- Everything is `pub(super)` or `pub(crate)`; the public entry points are in `../window.rs`.
- The window keeps no value of its own; it carries out commands and reports inputs. A decision found here (what Escape does, when a toast ends, which section opens) belongs in `tessera-ui`.
- A drop-down reports from inside its own selection: `Edit::Choice` is posted from an idle, never inline.

### Testing Requirements
- `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-gtk-toolkit --lib --test preferences_window --test preferences_navigation --test a11y --run-ignored only --test-threads 1`. The window contract runs in the `window_contract` targets of `tessera-ui-gtk` and `tessera-ui-adwaita`.

## Dependencies

### Internal
- `../navigation.rs`, `../chrome.rs`, `../sheet.rs`, `tessera-ui`.

### External
- `gtk4`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
