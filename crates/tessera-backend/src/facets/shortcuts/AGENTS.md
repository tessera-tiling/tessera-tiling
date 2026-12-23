# crates/tessera-backend/src/facets/shortcuts

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Parts of the shortcut facet; the chord and binding types are in `../shortcuts.rs`.

## Key Files
| File | Description |
|---|---|
| `plan.rs` | `plan_grabs`, `plan_shortcut_registration` and `ProtocolKeymap`: which bindings are registered and which collide |
| `query.rs` | `ShortcutQueryState`: the shortcut inventory query, its deadline and result |
| `registration.rs` | Register and unregister ports, `HotkeyRegistrar` and the hotkey outcomes |

## For AI Agents

### Working In This Directory
- A key name is resolved by the adapter through `ProtocolKeymap`; no keyboard-map type crosses this boundary.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend --test port_units shortcuts`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
