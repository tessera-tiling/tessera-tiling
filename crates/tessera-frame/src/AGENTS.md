# crates/tessera-frame/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The whole crate: a length-prefixed byte codec (big-endian `u32` length plus payload) over `std::io`.

## Key Files
| File | Description |
|---|---|
| `lib.rs` | `FrameLimits`, `FrameError`, `write_frame`, `read_frame`, and the `#[cfg(test)]` unit tests. |

## For AI Agents

### Working In This Directory
- A declared length is checked against `FrameLimits` before any payload allocation.
- Name no channel and hold no channel's limit; no `tessera-*` dependency, socket, clock or environment; no logging of payload bytes.
- `#![forbid(unsafe_code)]`.

### Testing Requirements
`cargo nextest run --locked -p tessera-frame` (unit tests live in `lib.rs`).

### Common Patterns
`FrameError` is a `thiserror` enum (`TooLarge`, `Empty`, `Header`, `Io`).

## Dependencies

### Internal
None.

### External
`thiserror`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
