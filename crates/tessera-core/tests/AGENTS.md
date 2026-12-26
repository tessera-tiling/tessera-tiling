# crates/tessera-core/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Integration tests of `tessera-core`. The crate sets `autotests = false`; `Cargo.toml` declares three targets, and every other top-level `tests/*.rs` file is a module of one of them (through `#[path]`).

## Key Files
| File | Description |
|---|---|
| `core_behavior.rs` | Target `core_behavior`: modules `conciliation`, `model`, `native_commands`, `pointer`, `r3_features`, `rules`, `saved_session`, `shell_component`, `shortcut_keys`, `sync`, `action_catalog`, `command_gate`, `footprint`, `settle_verdict`, `window_verdicts`, `workspace_registry`, `zoom_scratchpad_rules`. |
| `core_geometry.rs` | Target `core_geometry`: modules `geometry`, `geometry_policy`, `layout`, `layouts`, `native_layout`, `overflow`, `resize`, `work_area`, `first_frame`. |
| `profiles.rs` | Target `profiles`: context profile conditions, selection (precedence, settle times, focused-application hold) and `time` boundaries. |
| `<topic>.rs` | Module root of a topic directory (declares its files with `#[path]` and the shared `support/` files it needs). |
| `pointer.rs`, `shell_component.rs`, `shortcut_keys.rs`, `window_verdicts.rs`, `workspace_registry.rs`, `geometry_policy.rs`, `work_area.rs`, `r3_features.rs`, `zoom_scratchpad_rules.rs`, `saved_session.rs` | Stand-alone test modules without a directory. |
| `action_catalog.rs`, `command_gate.rs`, `footprint.rs`, `settle_verdict.rs` | Stand-alone modules: the action table (unique ids and chords, each id resolves to its command), the command gate port, command footprints, and what a settle verdict teaches. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `conciliation/` | Conciliator tests: orders, retries, deadlines, late answers and generations, run against a simulated window manager (`support/sim_wm.rs`) |
| `geometry/` | Tests of geometry primitives, coordinate spaces, output scale, HUD origin and window frame margins |
| `layout/` | Per-layout semantics: master/stack partition, ratios, split boundaries, layout identity, switching and stress cycles |
| `layouts/` | Layout family behaviour: constraints, ceilings, main/secondary pane splits, column layouts and floating/BSP/maximized |
| `model/` | Session model and runtime semantics: window lifecycle, focus, stacking, minimization, floating exceptions, limits, intent confirmation and layout memory |
| `native_commands/` | Command dispatch, action resolution, reconciliation, error surface, MCP policy and multi-monitor placement |
| `native_layout/` | Geometry invariants every layout must satisfy: area conservation, bounds, non-overlap, rounding, padding and margin symmetry, determinism and degenerate inputs. One file per invariant |
| `overflow/` | Windows that do not fit: minimum-size floors in every layout, overflow policy, natural size and per-output arbitration |
| `sync/` | Configuration folder sync: key classification, snapshot manifest, three-way merge |
| `resize/` | Pointer-drag resizes: BSP split position, line weights, main-pane ratio recommendation and size limits |
| `rules/` | Window rules: identity matching, float and unmanaged verdicts, workspace assignment, precedence and tie-breaks |
| `support/` | Test-only fixtures and helpers shared between test modules through `#[path = "support/<file>.rs"]`. Not test targets |

## For AI Agents

### Working In This Directory
- Charter rules apply: no display server, child process, network or temporary files; test only Tessera behaviour, never source text, `Cargo.toml` or documentation.
- A new test file must be declared in its module root (`<topic>.rs`), and a new top-level module in `core_behavior.rs` or `core_geometry.rs`; otherwise it is not compiled.
- Property tests use `proptest`.
- `support/`: A module includes only the helpers it needs, with `#[path = "support/<file>.rs"] mod <name>;` in its root file. Keep helpers pure and deterministic.
- `sync/`: Modules are declared in `sync.rs` with `#[path]`. `cargo nextest run --locked -p tessera-core --test core_behavior` (module `sync`).

### Testing Requirements
`cargo nextest run --locked -p tessera-core`, or `cargo nextest run --locked -p tessera-core --test core_behavior` / `--test core_geometry` / `--test profiles`.

## Dependencies

### Internal
`tessera-core` only.

### External
`proptest`, `serde_json` (dev-dependencies).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
