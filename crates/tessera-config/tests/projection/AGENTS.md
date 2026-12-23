# crates/tessera-config/tests/projection

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Module `projection` of the `config_behavior` target: the stored configuration projected onto the pure core and converted to and from `tessera-settings` values.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Module root; declares the modules. |
| `core_integration.rs` | YAML-to-pure-core configuration path. |
| `settings_conversion.rs` | Neutral `tessera-settings` values and the stored configuration agree. |
| `config_projection.rs` | Projection of the configuration. |
| `resize_step_bound.rs` | The highest accepted `window-resize-step` is a step the core policy takes. |
| `window_frame_margins_projection.rs` | Window-frame margin settings projected into the core. |

## For AI Agents

### Testing Requirements
`cargo nextest run --locked -p tessera-config --test config_behavior projection::`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
