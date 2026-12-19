# crates/tessera-backend-macos/tests/smoke_macos_live

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Live smokes that need `NSScreen`, `NSWindow` or the Accessibility client on the process main thread. `main.rs` is the single runner (`[[test]] name = "macos_live"`, `harness = false`, `test = false`, so `cargo test` skips it).

## Key Files
| File | Description |
|---|---|
| `main.rs` | Runner executing the cases on the main thread |
| `macos_displays_live.rs` | Real `NSScreen`/CoreGraphics check of `AxClient::displays` |
| `macos_screen_windows_live.rs` | Real `CGWindowListCopyWindowInfo` check of `AxClient::screen_windows` |
| `macos_fullscreen_live.rs` | Real native fullscreen on a window of a child process |

## For AI Agents

### Working In This Directory
Run only in the signed `app.tesseratiling.Smoke` bundle under `lockf -k /tmp/tessera-mac-ax.lock`, never from a bare terminal or with an ad-hoc signed bundle. These modules opt into `unsafe`.

### Testing Requirements
`cargo test -p tessera-backend-macos --test macos_live` inside the bundle, in a logged-in session.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
