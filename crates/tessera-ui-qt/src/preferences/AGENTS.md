# crates/tessera-ui-qt/src/preferences

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
The Preferences window on the Rust side: state with no Qt type, the rich panels and their sections, and the pictures handed to QML.

## Key Files
| File | Description |
|---|---|
| `../preferences.rs` | `QtHost`: obeys every `WindowCommand` of the core's controller |
| `app.rs` | `QtApp`: the window the controller runs; `app/notices.rs` (page notice, bands, questions), `app/driver.rs` (input, redraws, live session, jobs, clipboard) |
| `pictures.rs` | `data:` URLs of the SVG layout previews for QML images; declares `pictures/diagram.rs` |
| `pages/` | One module per page (`about`, `areas`, `layouts`, `settings`): what the Qt window reads of it beside its bridge in `../platform/` |
| `widgets.rs` | The row model: `PageRow`, `RowData`, `rows_of_tree` and the row readers the `RowsModel` uses |
| `shell.rs` | Sidebar, search, header and the board and grid column counts |
| `toast.rs` | The toast node and style the core gives a change |
| `window.rs` | Sections, page trees and search |
| `navigation.rs` | The rich panels (rules editor, layout gallery, diagnostics) and the section of each |
| `app/driver.rs` | Posts input to the controller, redraws the page, follows the live session and runs integration jobs, clipboard and native commands |
| `app/notices.rs` | Page notice and head, order hint, feedback band with its retry button, and the question JSON |
| `pictures/diagram.rs` | Picture beside a Mouse switch: the core paints onto a `VectorPainter`, this records it as text |

## Subdirectories
| Directory | Purpose |
|---|---|
| `pictures/` | Pictures of the Preferences pages, handed to QML as text or `data:` URLs |
| `app/` | Two parts of `QtApp` (`app.rs`): how the window runs and what it shows beside the rows |

## For AI Agents

### Working In This Directory
- State here has no Qt type so tests can drive it directly; keep it so. Which pages exist and in what order is declared by `tessera-ui`.
- `app/`: Screen policy and text come from `tessera-ui`; here only pass them on.
- `pictures/`: The core paints; here only record and encode. `pictures.rs` is listed in the crate charter's Known deviations for layout cycle-order splitting; do not add policy to it.

### Testing Requirements
`env QT_QPA_PLATFORM=offscreen cargo test -p tessera-ui-qt --test qt_ui` (`tests/qt_ui/window/`); `cargo nextest run --locked -p tessera-ui-qt` for the pure state tests.

## Dependencies

### Internal
`tessera-ui`, `../platform/bridge.rs`.

### External
`thiserror`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
