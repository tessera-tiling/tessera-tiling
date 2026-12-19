# crates/tessera-ui-qt/src/preferences/pictures

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Pictures of the Preferences pages, handed to QML as text or `data:` URLs.

## Key Files
| File | Description |
|---|---|
| `../pictures.rs` | Qt binding of the rich controls: the `data:` URLs QML images need and the neutral gallery, rules, diagnostics and About states the bridge drives |
| `diagram.rs` | Picture beside a Mouse switch: the core paints onto a `VectorPainter`, this records it as text |

## For AI Agents

### Working In This Directory
The core paints; here only record and encode. `../pictures.rs` is listed in the crate charter's Known deviations for layout cycle-order splitting; do not add policy to it.

### Testing Requirements
`env QT_QPA_PLATFORM=offscreen cargo test -p tessera-ui-qt --test qt_ui` (`tests/qt_ui/components/rich_*.rs`).

## Dependencies

### Internal
`tessera-ui` (`paint_mouse_diagram`, `VectorPainter`), `percent-encoding`.

### External
`percent-encoding`, `serde_json`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
