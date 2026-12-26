# crates/tessera-core/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Source of `tessera-core`, the protocol-neutral tiling domain. `lib.rs` lists the modules and re-exports; the crate charter in `../AGENTS.md` lists the owned types, the `Must not` rules and the session-half invariants.

## Key Files
| File | Description |
|---|---|
| `lib.rs` | Module list, crate lints, public re-exports. |
| `commands.rs` | `Command`, `Effect`, `apply_command` reducer, `runs_in_extension`. |
| `model.rs` | `Session`, `Policy` and model types; submodules in `model/`. |
| `observed.rs` | Observed half of the session: `ObservedWindow`, `Output`, `Workspace`, `ObsSeq`; `observed/float.rs` (why a window floats), `observed/intent.rs` (intents), `observed/knowledge.rs` (`Observed`, `Unobserved`, `ParentRelation`) and `observed/observe.rs` (`ObservedChange`, `Session::observe`). |
| `layout.rs` | Layout module root; algorithms in `layout/`. |
| `conciliation.rs` | Correcting conciliation of orders with observed windows; submodules in `conciliation/`. |
| `actions.rs` | Parameterless actions, `ShortcutAction`, `ConfigurableAction`; submodules in `actions/`. |
| `rules.rs` | Window rules and rule sets; submodules in `rules/` (`evaluator.rs`, `float.rs`, `kind.rs`, `pattern.rs`, `workspace.rs`). |
| `geometry.rs`, `geometry_policy.rs` | `Rect`, `Insets`, directions; submodules in `geometry/` (`scale.rs`, `space.rs`, `edges.rs`, `frames.rs`, `monitors.rs`); physical-pixel to logical-desktop conversion. |
| `overflow.rs`, `natural_size.rs`, `window_limit.rs` | Overflow policy, natural size memory, window-limit calculation. |
| `error.rs` | `CoreError`. |
| `backoff.rs`, `timing.rs`, `ops.rs` | Pure backoff and the bound on remembered diagnostic failures, shared durations, operational timeouts. |
| `mcp.rs` | MCP admission policy as pure values. |
| `handle.rs`, `resync.rs`, `workspace.rs`, `text.rs`, `capabilities.rs` | `SessionEpoch`, `SessionValidity`, `WorkspaceRef`/`WorkspaceScope`, `sanitize_text`, `FullscreenSupport`. |
| `window.rs` | Window state rules over raw platform facts: application hiding, decoration restoration. |
| `shell.rs` | The desktop shell: the panel-plugin window check and the controller install locations. |
| `inspection.rs` | Window grouping by application for `debug apps`. |
| `saved_session.rs` | Saved window sessions: `SavedSession` and its entries, `SessionName`, capture from the session, the window matcher in `saved_session/matcher.rs`, the restore planner in `saved_session/planner.rs`, the `Launcher` port in `saved_session/launcher.rs`, `RestoreOutcome`/`RestoreReport`. |
| `footprint.rs` | `footprint`: whether a command drops the custom layout and why the layout is recomputed, in one `match` with no wildcard arm. |
| `gate.rs` | `CommandGate`, the port that decides before any effect whether a command may run; `AllowAll` is the default. |
| `own_processes.rs` | The pids of helper processes that Tessera starts, and the check for a process that runs its own executable; their windows are not tiled. |
| `process_folders.rs` | Temporary folders that a process keeps while it runs, each with a lock file that shows it is in use. |
| `profiles.rs` | Context profiles: `ProfileName` and the `Condition` grammar; submodules in `profiles/`. |
| `profiles/select.rs` | Context facts, the `NetworkSource` port, condition evaluation (unknown is false) and the pure `select` with precedence and settle times. |
| `profiles/clock.rs` | The `WallClock` port and `next_change_after` for `time` conditions. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `actions/` | Action ids, shortcut action type, action table, chord grammar (see `actions/AGENTS.md`) |
| `commands/` | Reducer arms (see `commands/AGENTS.md`) |
| `conciliation/` | Conciliator, ledger, gate, verdicts (see `conciliation/AGENTS.md`) |
| `layout/` | One file per tiling layout plus shared splitting (see `layout/AGENTS.md`) |
| `model/` | Identity, placement, resize and topology model pieces (see `model/AGENTS.md`) |
| `geometry/` | Scale, coordinate space, edges, fractional frames, monitors (see `geometry/AGENTS.md`) |
| `observed/` | Intents and observation (see `observed/AGENTS.md`) |
| `rules/` | Window evaluator (placement verdict, eligibility), float decision, window kinds, patterns, workspace rules (see `rules/AGENTS.md`) |
| `profiles/` | Submodules of `profiles.rs`: which context profile applies, and when to check again |
| `saved_session/` | Matcher, planner, launcher port and restore run (see `saved_session/AGENTS.md`) |
| `sync/` | Sync folder port, snapshot manifest and merge (see `sync/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- Charter rules apply: no `tessera-*` dependencies, no platform `cfg` and no environment, clock or filesystem access outside `process_folders.rs` and `own_processes.rs`; time enters as a parameter.
- `#![forbid(unsafe_code)]` is set in `lib.rs`.
- Errors are `thiserror` enums; never return `AppError` or `Result<_, String>`.
- Placement of new code by kind: see the table "Where new code goes" in `../AGENTS.md`.
- `profiles/`: Time and network state come through ports or parameters. Tests: `cargo nextest run --locked -p tessera-core --test profiles` (`../tests/profiles.rs`).

### Testing Requirements
`cargo nextest run --locked -p tessera-core` (targets `core_behavior`, `core_geometry` and `profiles`, see `../tests/AGENTS.md`). Several modules also carry inline `#[cfg(test)]` tests.

## Dependencies

### External
`thiserror`, `glob-match`, `regex`, `serde`, `sha2`, `strum`, `unicode-segmentation`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
