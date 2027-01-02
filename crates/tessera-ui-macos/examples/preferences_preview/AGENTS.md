# crates/tessera-ui-macos/examples/preferences_preview

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Read-only AppKit preview of the Preferences window. It opens the real window, refuses every edit (unless `TESSERA_PREVIEW_ACCEPT=1`), and can dump one line per view for numeric comparison or be photographed through the window server.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Entry point; a no-op off macOS. |
| `imp.rs` | The preview itself: opens the real Preferences window and refuses edits. |
| `dump.rs` | `TESSERA_PREVIEW_DUMP=<file>`: one line per view (`depth class x y w h hidden radius font size text`) in points from the content view's top-left. |
| `capture.sh` | Captures every page (light/dark, wide/430 pt narrow) with `screencapture -l` from the signed `app.tesseratiling.Smoke` bundle, opened with `open -n --env`, a private HOME, under `lockf -k /tmp/tessera-mac-ax.lock`. |
| `vdisplay.m` | Objective-C helper for a virtual display used by the capture. |

## For AI Agents

### Working In This Directory
Do not run the binary from a terminal when it needs Accessibility; use `capture.sh` as documented in its header (`capture.sh <binary> <out dir> [state ...]`). Env knobs seen in the sources: `TESSERA_PREVIEW_TEXT_SCALE`, `TESSERA_LANG`, `TESSERA_SIGN_IDENTITY`, `TESSERA_CAPTURE_NOTICES`, `TESSERA_CAPTURE_PAGES`, `TESSERA_CAPTURE_DUMP` (prototype parity gate: page switch, `TESSERA_PREVIEW_SWITCH_TO`, `TESSERA_PREVIEW_DUMP`, `TESSERA_PREVIEW_PAGE_SCROLL`, and `TESSERA_PREVIEW_MEASURE_INTERACTION=hover|pressed`, which writes `<dump>.state.json` for the "New rule" button). Example code may read the environment; the library may not.

### Testing Requirements
No tests. Build check: `cargo build -p tessera-ui-macos --example preferences_preview --target aarch64-apple-darwin`.

## Dependencies

### Internal
`tessera-ui`, `tessera-ui-macos`

### External
`objc2`, `objc2-app-kit`, `objc2-foundation`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
