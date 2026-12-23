# crates/tessera-core/src/rules

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Submodules of `rules.rs`: which windows Tessera manages, which float, and where applications open.

## Key Files
| File | Description |
|---|---|
| `evaluator.rs` | The one place that turns observed window knowledge into placement, managed and eligibility verdicts. |
| `float.rs` | `should_float` and its variants in precedence order, `FloatReason` and `FloatPlacement`. |
| `kind.rs` | `WindowKind`, `WindowVerdict` and `UnmanagedReason`: what is managed before any floating rule. |
| `pattern.rs` | Application-id globs, title regular expressions and the literal patterns the editor writes. |
| `workspace.rs` | `WorkspaceRule` and `workspace_ref_for`: the workspace an application opens on. |

## For AI Agents
- Keep verdicts in the evaluator, so that inventory, focus guard, layout and adapters agree.
- Tests: `cargo nextest run --locked -p tessera-core --test core_behavior` (`rules`, `window_verdicts`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
