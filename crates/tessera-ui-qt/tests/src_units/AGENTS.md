# crates/tessera-ui-qt/tests/src_units

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Public-API tests of the Qt colour palette, with no running Qt application.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Module list |
| `palette.rs` | Every colour role resolves with enough contrast, colours come from the theme, and every name a QML panel reads is defined |

## For AI Agents

### Working In This Directory
Add a module in `main.rs`. Tests that start Qt belong in `../qt_ui/`, `../runtime/` or `../x11/`.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-qt --test src_units`.

## Dependencies

### Internal
`tessera-ui-qt`, `tessera-ui`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
