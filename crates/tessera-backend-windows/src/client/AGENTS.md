# crates/tessera-backend-windows/src/client

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Test double for the `Win32Client` trait declared in `../client.rs`.

## Key Files
| File | Description |
|---|---|

## For AI Agents

### Working In This Directory
Keep the fake deterministic; behaviour the real client has (UIPI refusal, hung windows, DPI frame margins) is modelled here so contract tests run on any host.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-windows --test contract`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
