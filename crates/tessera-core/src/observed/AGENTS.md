# crates/tessera-core/src/observed

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-24

## Purpose
Submodules of `observed.rs`, the observed half of the session and the intents that wait for it.

## Key Files
| File | Description |
|---|---|
| `observe.rs` | `ObservedSnapshot`, `ObservedChange`, `ObservedDelta` and `Session::observe`, the only writer of the observed half; it also confirms intents. |
| `intent.rs` | `Intent`, `WindowIntent`, `SessionIntent`: what Tessera asked for and still waits to see. |
| `knowledge.rs` | `Observed` and `Unobserved` (a reported fact or not) and `ParentRelation`. |
| `float.rs` | Why a window floats: user choice, rule verdict and overflow float, kept apart. |
| `first_frame.rs` | The original geometry of a window and the rules to recover it |

## For AI Agents
- Commands write intent, never observed state.
- Tests: `cargo nextest run --locked -p tessera-core --test core_behavior` (`model`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
