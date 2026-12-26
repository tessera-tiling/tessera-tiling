# crates/tessera-ui-gtk-toolkit/src/preferences

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
The GTK Preferences window. It is the host of the core `WindowController` (`tessera_ui::preferences::window_controller`): it obeys each `WindowCommand` with GTK widgets, realizes the tree of the page the controller holds, and reports what the reader did as a `WindowInput`; every accepted edit reaches the session as a `PreferencesChange` through the controller. The look (`GtkLook`, `PlainLook`) and the frame (`WindowChrome`) are the seam that `tessera-ui-adwaita` implements.

## Key Files
| File | Description |
|---|---|
| `chrome.rs` | `PlainChrome`: the window frame; the seams (`GtkLook`, `WindowChrome`, `PageFrame`, `DialogHost`, `present_window`) are in `chrome/seams.rs`, `PlainLook` in `chrome/look.rs`, the tiling state in `chrome/tiling.rs`, sizes and the section list in `chrome/sizing.rs`. |
| `launcher.rs` | `PreferencesLauncher`: the one Preferences window; hands the application's actions (open, reload, language, reset of the layouts) to the window as inputs. |
| `window.rs` | `App`: the controller, its `ChangePort` adapter and the native window it drives (`WindowHost`); `PreferencesServices` and `present_preferences*` in `window/present.rs`. |
| `navigation.rs` | `NavigationShell`: section list, search field and results (`navigation/search.rs`, `navigation/sections.rs`). |
| `sheet.rs` | Modal sheets (`NativeDialog`, `SHEET_LAYER_NAME`); the dialog hosts in `sheet/dialogs.rs`, `PlainDialog` in `sheet/plain_dialog.rs`. |
| `toast.rs` | The layer the toast the controller floats is drawn in; the timer is the controller's. |
| `test_support.rs` | Test only: display check, label walk, `pump_until`. |
| `pictures.rs`, `style.rs`, `widgets.rs` | Module roots of the subdirectories of the same name. |
| `widgets/common.rs` | Small labels and helpers: `children`, `find_where`, `weight`, `bold`, `heading`, `heading_with_level`, `repaint_whole_line`, focus and accessibility helpers. |
| `welcome.rs` | The Welcome window (known deviation: its 640x540 default size is set here, not in `tessera-ui`) |
| `welcome/margins.rs` | Where the parts of the open Welcome window stand, read from GTK after layout |

## Subdirectories
| Directory | Purpose |
|---|---|
| `chrome/` | The window frame and the seams a look plugs into (see `chrome/AGENTS.md`) |
| `navigation/` | Parts of the section list and search (see `navigation/AGENTS.md`) |
| `pictures/` | Cairo pictures: layout previews, diagrams (see `pictures/AGENTS.md`) |
| `sheet/` | Dialog hosts and the modal sheet (see `sheet/AGENTS.md`) |
| `style/` | CSS and palette for the window chrome (see `style/AGENTS.md`) |
| `widgets/` | The shared vocabulary of native controls that peers and looks build with. Rows, groups and pages are not built here; the core declares them as trees and `GtkFactory` realizes them. A look outside this crate (libadwaita) reuses the focus hand-off and announcement helpers |
| `window/` | The page view, the question host, focus and header (see `window/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- Section order, search matching, validation, texts and state belong to `tessera-ui`; this directory only realizes trees and sends events back.
- A page keeps no value of its own: peers report, the core page state decides and declares the tree again; the controller owns the section, the questions, the toast, the timers and the Escape layers.
- Libadwaita-specific code goes to `tessera-ui-adwaita`, through the `GtkLook`/`WindowChrome` traits; never branch on `Adw*` names here.
- X11 focus-avoidance hints (`_NET_WM_USER_TIME`) live in `chrome/seams.rs` (the window maps through `present_window`).
- `widgets/`: Add a helper only when two or more peers or looks share it; one-off widgets stay in the peer. Announcements go through `announce_on_window`, which uses `crate::platform` so a session without an AT bus does not crash. Tests: `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-gtk-toolkit --test peer_factory --test a11y --test-threads 1`.

### Testing Requirements
- Window and golden: `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-gtk-toolkit --test preferences_window --test preferences_search --test-threads 1`.
- Navigation: `--test preferences_navigation`; accessibility: `--test a11y`; parity: `--test parity`.

### Common Patterns
- Each file opens with a `//!` doc naming what the core decides and what the file does.
- `pub(crate)` or `pub(super)` for internals; traits (`GtkLook`, `DialogHost`, `PageFrame`) are the public seam.

## Dependencies

### Internal
- `tessera-ui` (preferences model, pages, navigation, capture), `tessera-ui-tables`, `tessera-i18n`, `tessera-settings`, `crate::peers`.

### External
- `gtk4`, `tracing`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
