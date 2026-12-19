# crates/tessera-ui-qt/examples

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
A single example that opens the real Preferences window on one page and hands its window id to a capture script, for screenshot evidence.

## Key Files
| File | Description |
|---|---|
| `preferences_preview.rs` | Qt/KDE preferences preview; build with `--features probe` so the event loop settles |

## For AI Agents

### Working In This Directory
This is a test/preview harness: it may read the process environment. It must use the real window and provider, not a mock of them. Build it with the `probe` feature, as the harness does.

### Testing Requirements
Build check: `cargo build -p tessera-ui-qt --features probe --example preferences_preview` (needs Qt 6). Its unit test (every page the capture scripts name is listed): `cargo nextest run --locked -p tessera-ui-qt --features probe --example preferences_preview`.

## Dependencies

### Internal
`tessera-ui-qt` (the provider), `tessera-ui`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
