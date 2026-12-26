# crates/tessera-backend-gnome/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Tests of the GNOME adapter: contract tests over fake sockets, Node runs of the shipped extension against a fake GI, and live tests on a headless GNOME Shell in the `gnome-wayland` container profile.

## Key Files
| File | Description |
|---|---|
| `contract.rs` | One `contract` target: `backend_conformance.rs`, `backend_id.rs` and `gnome/` (contract and security tests) |
| `gnome_behavior.rs` | One `gnome_behavior` target: `gnome_connector.rs`, `gnome_reconnect.rs`, `gnome_geometry.rs`, `gnome_workspaces.rs`, `gnome_hotkeys.rs`, `gnome_indicator.rs`, `gnome_event_wake.rs`, `state_ops_refusal.rs`, `ipc_decoding_gaps.rs`, `gnome_live_helper.rs` (fake-extension tests on a real Unix socket), `xwayland_display.rs` (the X11 display a live test uses) and the `js_*.rs` drivers below |
| `js_ops.rs`, `js_session.rs`, `js_hotkeys.rs`, `js_indicator.rs`, `ops.mjs` | Rust drivers of the Node harnesses (modules of `gnome_behavior`) |
| `trace_clock.rs` | Not built: `autotests = false` and no `[[test]]` target includes it (meant to check that two dates of `GnomeTraceClock` in a row strictly increase) |
| `src_units/` | Public-API tests of the protocol and of shortcut registration, with no Shell session |
| `smoke_gnome.rs` (`smoke_gnome/`), `smoke_gnome_restart.rs`, `smoke_gnome_driver_restart.rs` | Tier 4 live tests on a real headless GNOME Shell; the restart tests replace the Shell and stay their own binaries |

## Subdirectories
| Directory | Purpose |
|---|---|
| `gnome/` | Contract and security tests of the GNOME Wayland integration crate, modules of the `contract` target rooted at `contract.rs` |
| `js/` | Node harnesses that load the shipped `extension.js` unmodified against fake `gi` and Shell objects. Rust tests (`js_*.rs`) run them under `node` |
| `smoke_gnome/` | Live tests against the shipped `extension.js` in a real headless GNOME Shell. Outside the `gnome-wayland` live session they report UNRUN |
| `support/` | Test doubles shared by the GNOME integration tests: fake Shell extensions on real Unix sockets, scripted peers, tick helpers and a test peer verifier |

## For AI Agents

### Working In This Directory
- Use fake sockets and the Node harness, never source or README text.
- Live tests run only in the isolated container profile.
- Wait on the session wake descriptor for fake-Shell events; `support/tick.rs` has the shared helpers.
- `js/`: Harnesses exercise the real shipped files; do not stub the extension. Node is required.
- `smoke_gnome/`: These are modules of `smoke_gnome.rs`. The tests share one Shell, so they run one at a time. Tests that replace the Shell are separate binaries.
- `support/`: Not a test target; included by the test binaries. `../src/doubles/gnome_live.rs` still calls `thread::sleep`.

### Testing Requirements
See the focal commands in `../AGENTS.md`.

## Dependencies

### Internal
`tessera-backend`, `tessera-backend-test-support`, `tessera-backend-gnome`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
