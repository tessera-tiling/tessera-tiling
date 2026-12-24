# crates/tessera-ui-adwaita/src/preferences

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
The libadwaita preferences window: frame, palette and the page, group and dialog wrappers that implement `GtkLook`.

## Key Files
| File | Description |
|---|---|
| `chrome.rs` | `AdwChrome`: `AdwApplicationWindow` with `AdwOverlaySplitView` and two header bars, built from `chrome.ui`; compact breakpoint collapses the sidebar. |
| `chrome.ui` | GtkBuilder template for the window frame. |
| `widgets.rs` | Module declarations and module docs for the widgets directory. |
| `chrome/parity.rs` | The parity stylesheet (`parity_css`, `sidebar_focus_rule`, `install_parity_style`) and its `band_tests`. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `chrome/` | The parity stylesheet and the tests of the libadwaita window chrome (`chrome.rs`) |
| `widgets/` | Page, group and dialog wrappers (see `widgets/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- Charter rules apply (`../AGENTS.md`): no new literal size, colour, font or icon, no branch for one page or control id, no duplicated `tessera-ui` tables or texts. Window structure, sizes and text come from `tessera-ui`; this directory only picks the libadwaita widget that obeys. The charter lists `AdwChrome::build`'s stub `focus_navigation` closure as a known deviation.
- `chrome/`: Keep the window-opening tests `#[ignore]`d for the live session. The chrome code itself is `chrome.rs`; its stylesheet is `parity.rs`. Tests: `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-adwaita --lib preferences::chrome --run-ignored only`

### Testing Requirements
`xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-adwaita --test preferences --run-ignored only --test-threads 1` plus `--test chrome`.

## Dependencies

### Internal
`tessera-ui` (`toolkit`, `hud`, `preferences`), `tessera-ui-gtk` (`ChromeParts`, `GtkLook`, `PageFrame`).

### External
`gtk4`, `glib`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
