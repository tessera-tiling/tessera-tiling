# crates/tessera-backend-macos/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Tests of the macOS adapter. Most run on any host against `MockAxClient`; `smoke_macos` touches real Accessibility and runs only in the signed smoke bundle.

## Key Files
| File | Description |
|---|---|
| `backend_conformance.rs`, `backend_id.rs` | Shared backend contract binding; the adapter's own slug |
| `macos_ax_events.rs`, `macos_ax_unreadable_apps.rs`, `macos_event_wake.rs`, `macos_hotkeys.rs`, `macos_rules_and_pick.rs` | Mock-client event, wake, hotkey and rules tests |
| `session_inventory.rs`, `macos_inventory_off_main.rs`, `trust_cache.rs`, `ax_window_kind.rs` | Inventory sharing, off-main reads, trust revocation, window kind classification |
| `smoke_macos.rs` | Live smokes needing Accessibility |
| `common/` | Observed-session helpers (see `common/AGENTS.md`) |
| `contract/` | One `contract` test target (see `contract/AGENTS.md`) |
| `smoke_macos_live/` | One `macos_live` runner binary, `harness = false`, `test = false` (see `smoke_macos_live/AGENTS.md`) |
| `macos_behavior.rs` | Target that gathers the hermetic behaviour suites through `#[path]` modules |
| `ax_errors.rs` | `AxError` codes, messages and mapping to shared failures |
| `session_facets.rs` | Which optional facets the session offers for a client and a trust grant |
| `src_units/` | The `src_units` target (see `src_units/AGENTS.md`) |

## Subdirectories
| Directory | Purpose |
|---|---|
| `common/` | Shared helpers (see `common/AGENTS.md`) |
| `contract/` | Contract tests behind `contract.rs` (see `contract/AGENTS.md`) |
| `smoke_macos_live/` | Live smokes of the `macos_live` runner (see `smoke_macos_live/AGENTS.md`) |
| `smoke_macos/` | Submodules of the `smoke_macos` Tier 4 test target |
| `src_units/` | Module behaviour through the public API (see `src_units/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- Never run a live target from a terminal or with another bundle id; use the signed `app.tesseratiling.Smoke` bundle under `lockf -k /tmp/tessera-mac-ax.lock`.
- Do not assert host macOS version or hardware strings.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-macos`. Live: `--test macos_live` in a logged-in session, packaged as the charter describes.
- Run Tier 4 in the signed smoke bundle with `mise run test:tier4`.

## Dependencies

### Internal
`tessera-backend`, `tessera-core`, `tessera-backend-macos`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
