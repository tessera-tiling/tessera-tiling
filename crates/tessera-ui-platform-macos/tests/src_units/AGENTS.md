# crates/tessera-ui-platform-macos/tests/src_units

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
The `src_units` test target: behaviour of the crate modules through the public API.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Target root; declares the modules. |
| `service.rs` | `tessera service` against a fake `launchctl`: plist writes, argv of each verb, refusal of foreign plists, status. |

## For AI Agents
- Never touch the real LaunchAgents folder of the user.
- `cargo nextest run --locked -p tessera-ui-platform-macos --test src_units`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
