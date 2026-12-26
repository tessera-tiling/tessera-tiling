# crates/tessera-app/src/wiring/sync

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-24

## Purpose
Parts of the folder sync follower in `../sync.rs`.

## Key Files
| File | Description |
|---|---|
| `base.rs` | What this computer recorded at its last export or import, and the edits made since. |
| `error.rs` | `SyncError`: why a sync step failed, and the message id the user reads for it. |
| `export.rs` | Publishes the shared configuration, layout and session files of this computer. |
| `files.rs` | The one way from a key or a file name of another computer to a file here; every write and removal of sync passes it. |
| `import.rs` | Snapshot selection, validation and application. |
| `local.rs` | The synced files of this computer; a file that could not be read is not treated as removed by the user. |
| `pane.rs` | What the session knows about folder sync, for the page that shows it. |
| `own.rs` | The snapshot under the id of this computer |
| `report.rs` | Read-only status of the folder |

## For AI Agents

### Working In This Directory
- A file or folder that is gone as a whole was lost, not removed: it comes back from the record.
- The folder on disk is in the Pro extension; the core build opens none.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test licensing -E 'test(/sync/)'`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
