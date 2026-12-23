# crates/tessera-ui/src/preferences/pages/rule_editor

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Parts of the rule editor dialog (`../rule_editor.rs`).

## Key Files
| File | Description |
|---|---|
| `matching.rs` | The match fields: when the rule applies and to which application |
| `reach.rs` | What the rule does and which windows it reaches |

## For AI Agents
- Pure data and rules; no toolkit widget, OS handle or platform `cfg`.
- Tests: `cargo nextest run --locked -p tessera-ui -E 'binary(=ui_d) and test(/^pages_rules::/)'`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
