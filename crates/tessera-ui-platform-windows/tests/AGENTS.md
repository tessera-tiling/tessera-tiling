# crates/tessera-ui-platform-windows/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Host-neutral integration tests of the Windows OS service crate: they need no visible window. All run on any host except `src_units/runtime_native.rs`, which is compiled only on Windows.

## Key Files
| File | Description |
|---|---|
| `registry_run_contract.rs` | Registry `Run` autostart policy against the in-memory backend. |
| `winui_probe.rs` | `shell::probe::decide` alone, never the reactor. |
| `app_icon.rs` | The embedded `ICO` carries the Tessera icon sizes (`tessera_ui::tray::ICON_SIZES`). |
| `src_units/` | One test binary with the behaviour of the crate modules, through its public API |

## For AI Agents

### Working In This Directory
- Each file is its own test target. Tests check the crate's behaviour, not source text or packaging files. Live-window tests belong in the provider crate `tessera-ui-windows`.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-platform-windows`; one target: `cargo nextest run --locked -p tessera-ui-platform-windows --test registry_run_contract`.

## Dependencies

### Internal
`tessera-ui`, `tessera-ui-platform-windows`, `tessera-ui-test-support` (conformance).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
