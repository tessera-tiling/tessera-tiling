# crates/tessera-ui-gtk-toolkit/tests/support

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Shared test helpers: GLib main-loop pumping, widget-tree walkers, accessible-property readers, X11 and input helpers, and fixtures for Preferences windows. Every test binary of this crate compiles this whole module through `#[path]`, and so do the plain GTK, libadwaita and app crates; each binary uses a part of it, so dead code is allowed once at the top of `mod.rs`.

## Key Files
| File | Description |
|---|---|
| `mod.rs` | Module root, re-exports and the main-loop pumping helpers. |
| `accessible.rs` | Safe reads of accessible properties, relations and states GTK stores for a widget. |
| `atspi.rs` | Reads this process's AT-SPI tree over the accessibility bus. |
| `audit.rs` | Accessibility rules for a page, read from the widget tree. |
| `conformance.rs` | Peer conformance and probe helpers. |
| `error_banner.rs` | The "could not save this change" banner, shared by the GTK and libadwaita checks. |
| `areas.rs` | Finders and actions for the realized Areas page. |
| `pages.rs` | Fixtures: an open window per locale, finders for sidebar, section stack, search, rule editor. |
| `fakes.rs` | Test doubles and probes of the HUD. |
| `input.rs` | Key events, confirmed text, and real X pointer/keyboard input (xdotool). |
| `looks.rs` | The provider looks the tests loop over. |
| `structure.rs` | Structural snapshot of the open window, read from its widget tree. |
| `test_env.rs` | Live-test guard; re-exports `tessera_ui_test_support::test_support::test_env`. |
| `tree.rs` | Widget-tree walkers and finders. Do not copy these into a test file. |
| `x11.rs` | picom compositor lifecycle, display discovery, window origin queries, root capture. |

## For AI Agents

### Working In This Directory
- Not a test target. A change affects every including binary, including those in `tessera-ui-adwaita` and `tessera-app`; keep them building.
- Add a helper here only when more than one test file needs it.

### Testing Requirements
- Exercised by every target in `../`; for example `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-gtk-toolkit --test preferences_window --test-threads 1`.

## Dependencies

### Internal
- `tessera-ui-test-support`, `tessera-ui`, `tessera-ui-gtk-toolkit`.

### External
- `gtk4`, `x11rb`, `zbus`, `tempfile`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
