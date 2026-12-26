# tessera-frame

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Responsibility

`tessera-frame` is the length-prefixed byte codec of Tessera's Rust IPC channels: a big-endian `u32` length followed by the payload. The largest accepted payload and whether an empty payload is valid are parameters (`FrameLimits`); what a channel does with a clean end of stream and how it maps `FrameError` is left to the caller. It is pure `std::io` bytes: no transport, peer, protocol or tiling type.

## Key Files
| File | Description |
|---|---|
| `src/lib.rs` | `FrameLimits`, `FrameError`, `write_frame`, `read_frame`, and the `#[cfg(test)]` unit tests. |

## Subdirectories

| Directory | Purpose |
|---|---|
| `src/` | The whole crate: a length-prefixed byte codec (big-endian `u32` length plus payload) over `std::io` |

## Owns

- `src/lib.rs`: `FrameLimits`, `FrameError` (`TooLarge`, `Empty`, `Header`, `Io`), `read_frame`, `write_frame` and their tests. A declared length is checked against the limits before any payload allocation.
- `Cargo.toml`: the manifest; its only dependency is `thiserror`.
- **Invariants:** `#![forbid(unsafe_code)]`; `clippy::disallowed_methods` is denied outside tests.
- **Allowed dependencies:** `thiserror`. No `tessera-*` crate.

## Must not

- Depend on any `tessera-*` crate, name a channel (sidecar, GNOME socket) or hold a channel's limit: each channel states its own `FrameLimits`.
- Open a socket, read the clock or the environment, or log payload bytes.

## Used by

`tessera-backend-gnome` (the shell-extension socket) and the layout-worker wire contract of the official build.

## Testing

`cargo nextest run --locked -p tessera-frame`.
- `src/`: A declared length is checked against `FrameLimits` before any payload allocation. Name no channel and hold no channel's limit; no `tessera-*` dependency, socket, clock or environment; no logging of payload bytes. `#![forbid(unsafe_code)]`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
