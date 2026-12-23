# crates/tessera-ui-qt/src/preferences/app

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Two parts of `QtApp` (`../app.rs`): how the window runs and what it shows beside the rows.

## Key Files
| File | Description |
|---|---|
| `driver.rs` | Posts input to the controller, redraws the page, follows the live session and runs integration jobs, clipboard and native commands |
| `notices.rs` | Page notice and head, order hint, feedback band with its retry button, and the question JSON |

## For AI Agents

### Working In This Directory
Screen policy and text come from `tessera-ui`; here only pass them on.

### Testing Requirements
`env QT_QPA_PLATFORM=offscreen cargo test -p tessera-ui-qt --test qt_ui`.

## Dependencies

### Internal
`tessera-ui`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
