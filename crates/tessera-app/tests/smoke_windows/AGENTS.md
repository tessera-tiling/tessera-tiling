# crates/tessera-app/tests/smoke_windows

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Live tests of the real `tessera` binary on an interactive Windows desktop. Included by `tests/smoke_windows.rs`. Every test is `#[ignore]`d.

## Key Files
| File | Description |
|---|---|
| `windows_drag_retile_live.rs` | Drag returns a window to its cell; a drop over a window swaps cells. |
| `windows_multi_output_live.rs` | A layout command acts on the display under the pointer. |
| `windows_notice_live.rs`, `notice.ps1` | Windows keeps the notice that Tessera sends at a start with a broken settings file. |

## For AI Agents

### Working In This Directory
Test-only directory. Add a file here and register it in the target file. A test that prints `UNRUN` did not pass.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --profile tier4 --run-ignored only --test smoke_windows` inside the matching live session. Never run it on the user's display or session bus.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
