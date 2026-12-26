# crates/tessera-ui/src/toolkit/component

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Parts of the node tree (`../component.rs`).

## Key Files
| File | Description |
|---|---|
| `tree.rs` | `Tree`: the declared tree, its validation and queries |
| `node.rs` | `TreeNode` and its builder methods |
| `focus.rs` | `TreeNode::focus_target`: which node takes the keyboard when the core asks for one |
| `kinds.rs` | What a node is: `NodeKind`, `Role`, `Level`, `Live`, text arguments and card position |
| `look.rs` | How a node looks: heading level, `Symbol`, tag tone, `Look` and group frame |
| `text.rs` | `TextRef`, `NodeState` and the state of a number field |
| `preview.rs` | Preview pieces a node carries: miniatures, preview frames, monitors and spacing |

## For AI Agents
- A node carries semantic names and data, never a native value or widget.
- Tests: `cargo nextest run --locked -p tessera-ui -E 'binary(=ui_d) and test(/^toolkit_model::/)'`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
