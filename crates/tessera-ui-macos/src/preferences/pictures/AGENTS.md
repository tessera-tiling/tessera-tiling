# crates/tessera-ui-macos/src/preferences/pictures

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The Mouse-page diagram view.

## Key Files
| File | Description |
|---|---|
| `diagram.rs` | `DiagramView`: an `NSView` that passes the neutral shapes of a `RowDiagram` to the core's `paint_mouse_diagram` through the AppKit vector painter. |
| `tests.rs` | Unit tests of the pictures. |

## For AI Agents

### Working In This Directory
Obey the crate charter (`crates/tessera-ui-macos/AGENTS.md`): AppKit work runs on the main thread, no private macOS APIs, no visual literals outside `tessera-ui` tokens, no `std::env`. Drawing decisions come from the core; this directory only paints.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-macos` (cross-platform and golden tests). Native cases: `cargo test -p tessera-ui-macos --test native_views -- <case> --exact`; runs that need Accessibility trust use the `app.tesseratiling.Smoke` bundle under `/tmp/tessera-mac-ax.lock` (see the crate charter).

## Dependencies

### Internal
`tessera-ui`

### External
`objc2`, `objc2-app-kit`, `objc2-foundation`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
