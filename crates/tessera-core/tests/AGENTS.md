# crates/tessera-core/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Integration tests of `tessera-core`. The crate sets `autotests = false`; `Cargo.toml` declares three targets, and every other top-level `tests/*.rs` file is a module of one of them (through `#[path]`).

## Key Files
| File | Description |
|---|---|
| `core_behavior.rs` | Target `core_behavior`: modules `conciliation`, `model`, `native_commands`, `pointer`, `r3_features`, `rules`, `saved_session`, `shell_component`, `shortcut_keys`, `sync`, `action_catalog`, `command_gate`, `footprint`, `settle_verdict`, `window_verdicts`, `workspace_registry`, `zoom_scratchpad_rules`. |
| `core_geometry.rs` | Target `core_geometry`: modules `geometry`, `geometry_policy`, `layout`, `layouts`, `native_layout`, `overflow`, `resize`, `work_area`. |
| `profiles.rs` | Target `profiles`: context profile conditions, selection (precedence, settle times, focused-application hold) and `time` boundaries. |
| `<topic>.rs` | Module root of a topic directory (declares its files with `#[path]` and the shared `support/` files it needs). |
| `pointer.rs`, `shell_component.rs`, `shortcut_keys.rs`, `window_verdicts.rs`, `workspace_registry.rs`, `geometry_policy.rs`, `work_area.rs`, `r3_features.rs`, `zoom_scratchpad_rules.rs`, `saved_session.rs` | Stand-alone test modules without a directory. |
| `action_catalog.rs`, `command_gate.rs`, `footprint.rs`, `settle_verdict.rs` | Stand-alone modules: the action table (unique ids and chords, each id resolves to its command), the command gate port, command footprints, and what a settle verdict teaches. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `conciliation/` | Conciliator behaviour against a simulated window manager (see `conciliation/AGENTS.md`) |
| `geometry/` | Geometry primitives, coordinate spaces, scale, frame margins (see `geometry/AGENTS.md`) |
| `layout/` | Per-layout semantics (see `layout/AGENTS.md`) |
| `layouts/` | Layout family behaviour (see `layouts/AGENTS.md`) |
| `model/` | Session model and runtime semantics (see `model/AGENTS.md`) |
| `native_commands/` | Command dispatch and multi-output behaviour (see `native_commands/AGENTS.md`) |
| `native_layout/` | Geometry invariants every layout must satisfy (see `native_layout/AGENTS.md`) |
| `overflow/` | Windows that do not fit (see `overflow/AGENTS.md`) |
| `sync/` | Configuration folder sync: key classification, snapshot manifest, three-way merge (see `sync/AGENTS.md`) |
| `resize/` | Pointer-drag resizes (see `resize/AGENTS.md`) |
| `rules/` | Window rules (see `rules/AGENTS.md`) |
| `support/` | Shared fixtures included with `#[path]` (see `support/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- Charter rules apply: no display server, child process, network or temporary files; test only Tessera behaviour, never source text, `Cargo.toml` or documentation.
- A new test file must be declared in its module root (`<topic>.rs`), and a new top-level module in `core_behavior.rs` or `core_geometry.rs`; otherwise it is not compiled.
- Property tests use `proptest`.

### Testing Requirements
`cargo nextest run --locked -p tessera-core`, or `cargo nextest run --locked -p tessera-core --test core_behavior` / `--test core_geometry` / `--test profiles`.

## Dependencies

### Internal
`tessera-core` only.

### External
`proptest`, `serde_json` (dev-dependencies).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
