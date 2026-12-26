# crates/tessera-backend-kwin/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Tests of the KWin adapter: private D-Bus contract tests, Node tests of the shipped script against a fake KWin, and live tests inside the `kwin-wayland` container profile.

## Key Files
| File | Description |
|---|---|
| `contract.rs` | One `contract` target: `kwin_contracts/` |
| `conformance_contract.rs` | `backend_conformance.rs` and `backend_id.rs`, in their own process: the conformance run holds the bus name and hangs any later suite of the same process |
| `kwin_behavior.rs` | One `kwin_behavior` target: `state_ops_refusal.rs`, `inspection_contract.rs`, `workspace_enumeration.rs`, `pointer_position.rs`, `kwin_event_wake.rs`, `window_pick.rs` (facet answers over a fake script on a private bus) and `script_contract.rs`, `script_settle.rs` (Rust drivers of the Node harnesses in `js/`, need `node`) |
| `smoke_kwin.rs`, `smoke_kwin_restart.rs` | Tier 4 live tests against `kwin_wayland --virtual`; the restart test replaces the compositor and stays its own binary |
| `js/` | Node harnesses that run the script this build ships against a fake KWin. Rust tests start them under `node` |
| `support/` | Fixtures shared by the KWin test binaries |

## Subdirectories
| Directory | Purpose |
|---|---|
| `kwin_contracts/` | Contract tests of the KWin script IPC over a real D-Bus where the daemon serves the interface and a test plays the script. `contract.rs` is the root of the `contract` target |
| `smoke_kwin/` | Modules of the live `smoke_kwin` target, run against a headless `kwin_wayland --virtual` |

## For AI Agents

### Working In This Directory
- Test through private D-Bus sessions and the Node harness, never by reading README or source text.
- Live tests run only in the isolated `kwin-wayland` profile.
- `js/`: Harnesses test the rendered `package::main_js()`, byte for byte, not `body.js` alone. Node is required.
- `smoke_kwin/`: `smoke_kwin.rs` declares these modules. Run them only inside the `kwin-wayland` live session, never on the user's desktop.
- `support/`: Shared by `#[path]` or `mod` from several test binaries; not test targets themselves.

### Testing Requirements
See the focal commands in `../AGENTS.md`.

## Dependencies

### Internal
`tessera-backend`, `tessera-backend-test-support`, `tessera-backend-kwin`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
