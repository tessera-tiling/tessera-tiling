# crates/tessera-backend-macos/tests/contract

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Contract tests of the macOS Accessibility adapter over the mock client. `../contract.rs` is the root of the one `contract` test target.

## Key Files
| File | Description |
|---|---|
| `../contract.rs` | Target root declaring the modules |
| `capabilities.rs`, `permissions.rs` | Capability report and TCC permission behaviour |
| `geometry_outcome.rs`, `write_frame.rs`, `pointer_resize.rs` | Geometry write outcomes and frame writes |
| `outputs.rs`, `fullscreen.rs`, `drag_hover.rs`, `session_events.rs` | Outputs, native fullscreen (`AXFullScreen`) gate, drag/hover, events |
| `adapter_semantics.rs` | Shared adapter semantics |

## For AI Agents

### Working In This Directory
Add a new module to `../contract.rs`; run against `MockAxClient` only.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-macos --test contract`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
