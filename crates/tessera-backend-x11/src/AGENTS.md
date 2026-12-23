# crates/tessera-backend-x11/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Crate entry of the xfwm4 / X11 adapter, laid out in the canonical backend roles. `lib.rs` is gated by `#![cfg(target_os = "linux")]`, forbids `unsafe`, denies `clippy::disallowed_methods` and `clippy::disallowed_macros` outside tests, declares the role modules and re-exports the public API.

## Key Files
| File | Description |
|---|---|
| `lib.rs` | Lints, Linux gate, module declarations, public re-exports, test-only `common` module include |
| `adapter.rs` | `Xfwm4BackendFactory`, `XFWM4_SLUG`, `registry()` |
| `session.rs` | `Xfwm4Session`, `SessionOptions`, `X11Observer`, `TracedSession`, the session openers; `Xfwm4Session`, `SessionInner` and `EventDrain` are `#[doc(hidden)] pub` for `tests/src_units` (re-exported by `session_internals`) |
| `client.rs` | Window-handle checks of every request; parent of `batch` and `controller` |
| `contracts.rs` | Facet modules, the pointer-position and size-limits facets |
| `hotkeys.rs` | Global hotkey register and unregister on `Xfwm4Session`, key-grab rows |
| `error.rs` | `XFault` and the `BackendError` constructors for X11 faults |
| `xfwm4.rs` | Protocol module list and the RandR version helpers |

## Subdirectories
| Directory | Purpose |
|---|---|
| `session/` | `driver.rs` (`SessionDriver`, settle), `drain.rs` (event drain), `inventory.rs` (managed clients, root reads), `mouse_focus.rs` (focus-follows-mouse hysteresis); see `session/AGENTS.md`. The scripted-server tests of the drain, settle, sticky, inspection and output cache live in `tests/src_units/` |
| `client/` | See `client/AGENTS.md`. `batch.rs` + `batch/` (batched reads, read cache, transport; see `client/batch/AGENTS.md`), `controller.rs` + `controller/` (geometry reconciliation; see `client/controller/AGENTS.md`) |
| `contracts/` | `focus.rs`, `geometry.rs`, `workspace.rs`, `outputs.rs`, `picker.rs`: one facet family per file (see `contracts/AGENTS.md`) |
| `hotkeys/` | `inventory.rs` (`xfconf-query`), `worker.rs` (shortcut worker thread), `keymap.rs` (keymap and lock masks); see `hotkeys/AGENTS.md` |
| `scripted_x.rs`, `scripted_x/server.rs` | The scripted X server the session tests drive (`server.rs` holds the server state and its replies), behind the non-default `test-doubles` feature; only this crate's dev-dependency on itself enables it |
| `xfwm4/` | EWMH, RandR, keyboard, decorations, debug and drag-filter protocol (see `xfwm4/AGENTS.md`) |

## For AI Agents

### Working In This Directory
Follow `../AGENTS.md`. Never name `AppError`; never read `std::env`. A new facet goes to `contracts/`, a protocol decoder to `xfwm4/`.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-x11 --lib`

## Dependencies

### Internal
`tessera-backend`, `tessera-core`.

### External
`x11rb`, `rustix`, `thiserror`, `tracing`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
