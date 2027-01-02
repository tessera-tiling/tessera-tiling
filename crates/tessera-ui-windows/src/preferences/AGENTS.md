# crates/tessera-ui-windows/src/preferences

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
The parts of the WinUI Preferences window. The host-neutral helpers extract the page shell and navigation from the core's tables, lay out the page parts the core declares, and paint the core's pictures as SVG. The painter calls these functions and tests call the same ones, so layout is checked without WinUI. The parent module `../preferences.rs` is `#[doc(hidden)] pub`.

## Key Files
| File | Description |
|---|---|
| `pages.rs` | `NavEntry`, `PageShell`, `RowShell`; `PaneRule`; `navigation_entries`, `contributed_glyph`, `page_shell`, `pane_rule`: read from `tessera_ui::preferences::navigation` and the drawn values; `contributed_glyph` is the glyph of an extension's section, the built-in sections draw the neutral symbol. |
| `paint.rs` | `PlacedMonitor`, `MonitorPaint`, `monitor_paint`, `description_note`, `is_consumed_description`, `verbatim`, `MONITOR_BORDER_DIP` (known deviation: a stroke inset of this crate). |
| `../preferences.rs` | `WinUiThemePalette`: semantic colour palette for WinUI 3 / Win32 surfaces (tests in `tests.rs`). |
| `window.rs`, `window/` | `WinUiApp`, the controller-driven coordinator, with `owner.rs`, `change_port.rs`, `host.rs`, `reads.rs` (host-neutral); Windows only: `component.rs` (`PreferencesWindow`, `Message`; `component/chrome.rs`, `component/messages.rs`), `confirm.rs` (`ConfirmDialog`), `remote.rs` (live bridge and asks). |
| `svg.rs` | `plan_svg`, `preview_svg`, `diagram_svg`, `badge_label`, `BadgeLabel`: a `PicturePlan` or `DiagramPlan` painted through the shared `VectorPainter`; keeps no colour of its own. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `window/` | The window coordinator and its Windows-only parts (see `window/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- Read every value from `tessera-ui` (known deviation: `MONITOR_BORDER_DIP`); do not add a table, label or colour that duplicates it.
- Keep `pages.rs`, `paint.rs`, `svg.rs` and the host-neutral `window/` files free of Win32 types so they compile and test on every host.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-windows --test page_paint --test headings_uia --test winui_pages --test peer_factory`.

## Dependencies

### Internal
`tessera-ui`, `tessera-i18n`, `tessera-ui-tables`, `tessera-ui-platform-windows`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
