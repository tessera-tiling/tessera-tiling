# crates/tessera-backend-x11/src/xfwm4/ewmh

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
EWMH and ICCCM protocol surface: interned atoms, pure property decoders, manageability facts, property reads and client messages.

## Key Files
| File | Description |
|---|---|
| `atoms.rs` | EWMH/ICCCM property names and interned atoms |
| `decode.rs` | Pure decoders of property bytes; `PropertyError` (`Empty`, `Length`, `OutOfRange`) |
| `frame.rs` | Client frame and Motif hints, geometry and extents |
| `manage.rs` | Facts on which windows Tessera manages and which desktop a window is on |
| `read.rs` | Property reads over a connection or a batch |
| `messages.rs` | Client messages sent to the window manager |
| `strut.rs` | `_NET_WM_STRUT_PARTIAL` / `_NET_WM_STRUT` work-area reservations |
| `background.rs` | A server-side window background that includes the first paint of the client |

## For AI Agents

### Working In This Directory
- Keep decoders pure (bytes in, value or `PropertyError` out) so they test without a server.
- Eligibility verdicts belong to `tessera_core`; `manage.rs` only reduces X11 facts to its inputs.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-x11 --lib`; the `ewmh_*` modules of the `x11_behavior` target exercise these decoders (see `../../../tests/AGENTS.md`).

## Dependencies

### Internal
`tessera-core`, `tessera-backend`.

### External
`x11rb`, `thiserror`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
