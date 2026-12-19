# crates/tessera-core/src/actions

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Submodules of `actions.rs`, the single source of truth for application actions: ids, the shortcut action enum, the action definition table and the chord grammar.

## Key Files
| File | Description |
|---|---|
| `ids.rs` | Canonical action id constants, one per fixed action. |
| `shortcut.rs` | `ShortcutAction`, `CustomCommand`, `MainPaneCommand`, `ConfigurableAction`, `ParseCustomCommandError`. |
| `table.rs` | `ActionDefinition`, `LayoutSelectionDefinition`, `DefaultChord`, `action_definitions`, `default_chords`. |
| `keys.rs` | Neutral key names, their spellings and the modifier aliases. |
| `chord.rs` | The one chord grammar: modifier groups, `modifier+key` and `<Primary>` accelerator parsing. |

## For AI Agents

### Working In This Directory
- A new action touches the id constant, the table entry and the enum together; the charter notes these lists repeat entries.
- `ParseCustomCommandError` is a `thiserror` type; do not hand-write `Display`.

### Testing Requirements
`cargo nextest run --locked -p tessera-core --test core_behavior` (`native_commands/action_ids.rs`, `native_commands/actions.rs`, `shortcut_keys.rs`).

## Dependencies

### Internal
`crate::layout::LayoutId`.

### External
`strum`, `thiserror`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
