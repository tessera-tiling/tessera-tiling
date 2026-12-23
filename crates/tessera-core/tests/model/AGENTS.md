# crates/tessera-core/tests/model

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Session model and runtime semantics: window lifecycle, focus, stacking, minimization, floating exceptions, limits, intent confirmation and layout memory.

## Key Files
| File | Description |
|---|---|
| `floating.rs`, `focus.rs`, `stacking.rs`, `minimized.rs`, `minimize_restore.rs`, `removal.rs`, `window_lifecycle.rs` | Window lifecycle and state. |
| `intent.rs`, `observed_rebuild.rs`, `session_epoch_contract.rs`, `native_id_semantics.rs` | Intent confirmation, observation rebuild, `SessionEpoch`, identifiers. |
| `limits.rs`, `window_limit_step.rs` | Window limit and overflow. |
| `layout_memory.rs`, `scope_state.rs`, `workspace.rs`, `workspace_return.rs`, `rules.rs` | Layout memory, scopes, workspaces and workspace rules. |
| `commands_runtime.rs`, `window_set_commands.rs`, `builtin_display_padding.rs` | Commands at runtime and per-window `set` commands. |
| `monitor_frames.rs`, `resolve_scope.rs` | Monitors are shown at their whole frame; slot, reach and target output of layout commands. |

## For AI Agents

### Testing Requirements
`cargo nextest run --locked -p tessera-core --test core_behavior` (this directory is module `model` of that target, declared in `tests/model.rs`; modules use `#[path]`).

### Working In This Directory
A new test goes into the module of its topic and is declared in `tests/model.rs`. Tests are deterministic and pure: no display, child process, network or temporary files; they assert on `Session`, `Placement`, `Effect` or `CoreError` values.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
