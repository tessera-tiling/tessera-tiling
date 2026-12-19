# crates/tessera-backend-kwin/src/bin

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Binary that writes the rendered KWin script package into a directory the user names.

## Key Files
| File | Description |
|---|---|
| `tessera-kwin-package.rs` | Writes the script package (from `package::main_js()` and `package::metadata_json()`) where the user points it |

## For AI Agents

### Working In This Directory
It writes only where the user points it; it never enables the script or edits KDE configuration.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-kwin`

## Dependencies

### Internal
`tessera-backend-kwin` (`package`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
