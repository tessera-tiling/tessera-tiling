# crates/tessera-app/src/wiring/preferences/floating

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Floating-rule and workspace-assignment changes from the preferences window.

## Key Files
| File | Description |
|---|---|
| `assignments.rs` | Workspace-assignment changes. |
| `open_windows.rs` | Applies a rule to open windows and defers them (`apply_rule_to_open_windows`, `defer_open_windows`, `release_all_deferred`). |
| `rule_edits.rs` | Adding, replacing, removing, retitling and enabling one floating rule. |
| `tests.rs` | Unit tests; `tests/` holds further modules. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `tests/` | Further unit tests (see `tests/AGENTS.md`) |

## For AI Agents

### Working In This Directory
Rule semantics (`should_float_with_title_and_size`, rule sets) belong to `tessera-core`.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --lib wiring::preferences::floating`; `cargo nextest run --locked -p tessera-app --test commands commands_and_focus::` (`window_lifecycle_and_floating_rules`).

## Dependencies

### Internal
`tessera_core`, `tessera_i18n`, `tessera_ui`, `super` (the session).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
