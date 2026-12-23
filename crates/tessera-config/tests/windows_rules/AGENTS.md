# crates/tessera-config/tests/windows_rules

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Test target `windows_rules`: window rules decoded from the configuration into core rules.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Target root; declares the modules. |
| `floating_rules.rs` | How floating rules select and float windows. |
| `floating_undo.rs` | Undo keeps original syntax without reverting later edits. |
| `rule_selectors.rs`, `identity_fields.rs`, `window_rule_identity.rs` | Selectors and identity fields read from configuration. |
| `rule_enabled.rs` | The per-rule `enabled` switch of `floating` and `workspace-assignments`. |
| `rule_set_compilation.rs`, `structured_window_rules.rs` | Compiled rule sets follow the configuration. |
| `title_escapes.rs` | Titles with backslashes, colons, pipes and other YAML-significant characters. |

## For AI Agents

### Testing Requirements
`cargo nextest run --locked -p tessera-config --test config_behavior windows_rules::`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
