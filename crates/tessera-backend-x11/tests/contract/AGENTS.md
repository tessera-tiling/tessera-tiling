# crates/tessera-backend-x11/tests/contract

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Modules of the `contract` target: the backend conformance kit over the `Xfwm4Session`.

## Key Files
| File | Description |
|---|---|
| `backend_conformance.rs` | Runs the kit over the production session on the private display of the `x11` live session. |
| `fake_conformance.rs` | Runs the kit over the real session on a scripted X server, with no display. |

## For AI Agents

### Working In This Directory
`../contract.rs` declares these modules and also takes `../src_units/scripted_x.rs`.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-x11 --test contract`; add `--run-ignored only` inside the `x11` live session.

## Manual Notes
