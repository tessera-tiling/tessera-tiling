# crates/tessera-ui-platform-freedesktop/examples

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Preview binaries that put the real tray item and the real notification on the session bus for screen capture. Linux only; they are fixtures, not part of the shipped application.

## Key Files
| File | Description |
|---|---|
| `tray_preview.rs` | Publishes the real tray item and its menu and keeps it there until the file named by `TESSERA_PREVIEW_DONE` appears. |
| `notification_preview.rs` | Posts the real layout notice through the session bus notification service and stays alive until `TESSERA_PREVIEW_DONE` appears. |

## For AI Agents

### Working In This Directory
- Preview harnesses may read environment variables (`TESSERA_PREVIEW_DONE`); production code in `src/` must not.
- Run only against a private session bus, never the owner's.

### Testing Requirements
`cargo check -p tessera-ui-platform-freedesktop --examples`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
