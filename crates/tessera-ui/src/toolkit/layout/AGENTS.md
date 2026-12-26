# crates/tessera-ui/src/toolkit/layout

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
The parts of the layout resolver (`../layout.rs`) and its unit tests.

## Key Files
| File | Description |
|---|---|
| `frame.rs`, `grid.rs`, `flow.rs` | Window frame and spec, grid columns and dialog sizes, page flow of cards |
| `types.rs`, `anchor.rs`, `spec.rs` | The layout vocabulary, anchored surfaces, `LayoutSpec` with insets and container hints |
| `hints.rs` | `ChildHint`: how a child stands among its siblings, every name resolved |
| `measure.rs`, `solver.rs`, `solver/` | Node measurement and `solve`; the `Solver` state and its handlers (`spacing.rs`, `titles.rs`, `content.rs`, `lines.rs`, `sizes.rs`, `place.rs`) |
| `tests.rs` | Resolver tests over test tables of native values (flow, spacing, control size, text, measure) and `solve_tree` |

## Subdirectories
| Directory | Purpose |
|---|---|
| `solver/` | Handlers of the `Solver` state (see `solver/AGENTS.md`) |
| `snapshots/` | Generated `insta` snapshots of `tests.rs` |

## For AI Agents

### Working In This Directory
The resolver is pure: it reads no widget and no platform. `tests.rs` is compiled only for tests; integration cases live in `tests/toolkit_layout/`.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui --lib toolkit::layout`.

## Dependencies

### Internal
`super`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
