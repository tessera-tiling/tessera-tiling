# crates/tessera-core/src/model

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Submodules of `model.rs` (`Session`, `Policy`, layout slots): application identity and rule selectors, placement inputs, pointer resizes and the monitor-topology profile store.

## Key Files
| File | Description |
|---|---|
| `identity.rs` | `ApplicationIdentity`, `IdentityField`, `RuleSelector`. |
| `ids.rs` | `OutputId`, `OutputKey`, `OutputOrderKey`, `DisplayId`, `WorkspaceId`. |
| `policy.rs` | `Policy`, `TilingScope`, `ArrangementMode`. |
| `slots.rs` | `LayoutSlot`, `LayoutChoice`, `SlotLayout`, `OutputLayout`, `LayoutMemory`, `Area`, `PreviousLayouts`. |
| `presets.rs` | `LayoutPreset`, `PresetStore`. |
| `focus.rs` | `FocusHistory`, `MAX_MRU_LEN` and the `Session` focus and MRU methods. |
| `membership.rs` | `Session` output order, visibility, tiling participation, area ranks and window moves. |
| `limits.rs` | `Session` learned and declared size limits. |
| `layouts.rs` | `Session` layout memory per workspace and output, and the configured layout cycle. |
| `placement.rs` | Tiled frames of an output and the layout inputs. |
| `resize.rs` | Pointer resizes: the BSP split, line weight or main-pane ratio that matches a drag; `resize/search.rs` holds the searches. |
| `topology.rs` | `TopologyKey`, `TopologyProfile`, `TopologyProfileStore`: layout profile keyed by connected monitor topology; built-in connector names (`is_builtin_name`). |
| `renumber.rs` | `Session::renumber_workspaces`: what the session remembers follows a workspace whose number changes. |
| `scope.rs` | `ResolvedScope`, `TargetOutputPolicy` and `Session::resolve_scope`: which slot a layout command writes and how far the write reaches. |
| `arrangement.rs` | Identity of a set of monitors that survives a change of connector or output id |

## For AI Agents

### Working In This Directory
- Session writes follow the halves rule in `../../AGENTS.md`: observed, intent, model, policy, computed.
- `identity` and `topology` are `pub mod`; `placement` and `resize` are private.

### Testing Requirements
`cargo nextest run --locked -p tessera-core --test core_behavior` (`model`, `rules`) and `--test core_geometry` (`resize`).

## Dependencies

### Internal
`crate::layout`, `crate::geometry`, `crate::observed`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
