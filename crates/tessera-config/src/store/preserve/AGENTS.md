# crates/tessera-config/src/store/preserve

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
A save edits the file on disk instead of replacing it, so comments, order and spelling of untouched entries stay. These modules perform the in-place edit of the parsed document.

## Key Files
| File | Description |
|---|---|
| `edit.rs` | Edits the entries of a parsed document in place. |
| `carry.rs` | Carries a canonical rendering over the text on disk. |
| `aliases.rs` | Writes out aliases an edit would otherwise change the meaning of. |
| `find.rs` | Finds and removes the mapping entry that holds a key (`Unaddressable` error). |
| `lists.rs` | Moves the entries of a list as text, each with its comments. |
| `null_root.rs` | Handles documents whose root is a bare null. |
| `unknown.rs` | Turns the unknown fields of a repaired profile into comments. |

## For AI Agents

### Working In This Directory
- Never discard comments or unknown keys; a save that cannot be edited in place fails and leaves the file as it is.
- Errors are `thiserror` types (`Unaddressable`).

### Testing Requirements
`cargo nextest run --locked -p tessera-config --test config_behavior persistence` (`comment_preservation.rs`, `preserve_save_safety.rs`, `yaml_roundtrip_and_unknown_keys.rs`).

## Dependencies

### Internal
Parent `store` module and `crate::codec`.

### External
`yaml-edit`, `thiserror`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
