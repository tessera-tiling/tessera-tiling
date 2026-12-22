# crates/tessera-core/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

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

## Subdirectories
| Directory | Purpose |
|---|---|
| `actions/` | Action ids, shortcut action type, action table, chord grammar (see `actions/AGENTS.md`) |
| `commands/` | Reducer arms (see `commands/AGENTS.md`) |
| `conciliation/` | Conciliator, ledger, gate, verdicts (see `conciliation/AGENTS.md`) |
| `layout/` | One file per tiling layout plus shared splitting (see `layout/AGENTS.md`) |
| `model/` | Identity, placement, resize and topology model pieces (see `model/AGENTS.md`) |
| `geometry/` | Scale, coordinate space, edges, fractional frames, monitors |
| `observed/` | Intents and observation |
| `rules/` | Window evaluator (placement verdict, eligibility), float decision, window kinds, patterns, workspace rules |

## For AI Agents

### Working In This Directory
- Charter rules apply: no `tessera-*` dependencies, no platform `cfg`, no environment, clock or filesystem access; time enters as a parameter.
- `#![forbid(unsafe_code)]` is set in `lib.rs`.
- Errors are `thiserror` enums; never return `AppError` or `Result<_, String>`.
- Placement of new code by kind: see the table "Where new code goes" in `../AGENTS.md`.

### Testing Requirements
`cargo nextest run --locked -p tessera-core` (targets `core_behavior` and `core_geometry`, see `../tests/AGENTS.md`). Several modules also carry inline `#[cfg(test)]` tests.

## Dependencies

### External
`thiserror`, `glob-match`, `regex`, `serde`, `sha2`, `strum`, `unicode-segmentation`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
