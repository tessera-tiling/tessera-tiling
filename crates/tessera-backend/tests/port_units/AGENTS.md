# crates/tessera-backend/tests/port_units

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
The `port_units` target: unit-level behaviour of the backend port types, through the public API.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Target root; declares the modules |
| `capabilities.rs` | Operation order, tiling minimum and capability report rules |
| `confirm.rs` | Frame request ledger and settling, with fake reader and transport |
| `error.rs` | Error classes and the retry decision |
| `event_sink.rs` | `EventSink` filtering, deferral, coalescing and overflow |
| `events_drag.rs` | Drag size and move thresholds, hover focus blocking |
| `events_queue.rs`, `queue.rs` | `EventQueue` order, coalescing, overflow and resync |
| `operation.rs` | Settle budgets and operation results |
| `outputs.rs` | Output enumeration and geometry facet defaults |
| `physical_size.rs` | Plausibility of a reported monitor physical size |
| `shortcuts.rs`, `shortcuts_behavior.rs` | Binding display, registration planning, query state and hotkey verdicts |
| `snapshot_cache.rs`, `snapshot_cache_behavior.rs` | When `SnapshotCache` reuses, rereads or clears a snapshot |

## For AI Agents

### Working In This Directory
- Time is passed in or moved by a fake clock; never sleep.
- A new module is declared in `main.rs`.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend --test port_units`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
