# crates/tessera-pro/features/src/profiles/context

**Parent context:** `../../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
The network source of each OS for context-profile conditions. `../context.rs` selects one.

## Key Files
| File | Description |
|---|---|
| `network_manager.rs` | Linux: `NetworkManagerSource` over the system bus; it reads again on each change signal and never polls; no service reads `Unknown(ServiceAbsent)` |
| `system_configuration.rs` | macOS: `SystemConfigurationSource` watches the dynamic store on its own run loop thread; the SSID reads `Unknown(PermissionMissing)` |

## For AI Agents
- Do not add polling.
- `cargo nextest run --locked -p tessera-pro --test profiles_context_sources`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
