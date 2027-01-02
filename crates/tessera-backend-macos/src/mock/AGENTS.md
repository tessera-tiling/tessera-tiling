# crates/tessera-backend-macos/src/mock

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose

The parts of `MockAxClient`, declared by `../mock.rs`. Compiled only with the `test-doubles` feature.

## Key Files

| File | Description |
|---|---|
| `client.rs` | The `AxClient` implementation of `MockAxClient` |
| `script.rs` | Test-facing knobs and probes: scripted faults, events and counters |
| `state.rs` | `MockAxState`: windows, displays, hotkeys, sinks and scripted faults |

## For AI Agents

`cargo nextest run --locked -p tessera-backend-macos`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
