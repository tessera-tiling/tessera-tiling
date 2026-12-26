# crates/tessera-ui/src/toolkit

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
The neutral node model of every surface: a tree of nodes with stable ids, kinds, roles and catalog text references, the pure layout resolver, the closed set of semantic names, the single logical value of every drawn token, and the factory and peer contract a provider library implements. Pure data; no toolkit, no platform branch.

## Key Files
| File | Description |
|---|---|
| `component.rs` | `Tree`, `TreeNode`, `NodeKind`, `Role`, `Level`, `Look` |
| `id.rs` | `NodeId`, `Surface`: surface, semantic path and domain key, never a list position |
| `layout.rs` | `LayoutSpec`, `Frame`, `Rect`, the pure resolver from structure and native values to frames |
| `names.rs` | Closed semantic names: `Spacing`, `ControlSize`, `Text`, `Color` |
| `drawn.rs` | `DrawnValues` and the value of every drawn-content token |
| `design_values.rs`, `paint.rs`, `app_glyph.rs` | Product design values, vector painting contract and painters, application glyph names |
| `factory.rs`, `peers.rs`, `realize.rs`, `diff.rs`, `profile.rs` | `ToolkitFactory`, `ScreenReaderAnnouncer`, `Peer`/`WindowPeer`/`ListPeer`, `Realizer`, `diff` by node id, `Profile` |
| `event.rs`, `input.rs`, `recorder.rs`, `fold.rs`, `appearance.rs` | Neutral `UiEvent`, `control_change`, shortcut capture state machine, `FoldState`, appearance classification |
| `hud.rs`, `tray.rs` | The surfaces that are not a Preferences page, each declared once as a tree: `hud(&HudNotice)` and `HudParts` (the layout thumbnail, then the lines that say it); `tray_menu`, `notification`, `notification_of`. Pinned by `tests/snapshots/` (`surfaces_hud__*`, `surfaces_tray__*`) |
| `native_exceptions.rs`, `reference.rs` | The closed E1 to E5 list with `PEER_TOLERANCE_CEILING`; reference trees (one node of every `NodeKind`) |
| `factory/resolved.rs` | `ResolvedNode`: one node ready for a peer, with its position, options and ground |
| `factory/equality.rs` | `PartialEq` of `ResolvedNode`: when two resolved nodes are the same for a peer |
| `focus_ring.rs` | The ring that shows which control has the keyboard: when it shows, where it runs and how it is drawn |
| `tray/notice.rs` | The notification card: its texts, its buttons and the tree a notifier posts |
| `tray/status.rs` | The words for whether windows are being organized |

## Subdirectories
| Directory | Purpose |
|---|---|
| `component/` | `kinds.rs`, `text.rs`, `preview.rs`, `look.rs`, `node.rs` (`TreeNode`), `tree.rs` (`Tree`) (see `component/AGENTS.md`) |
| `drawn/` | Value types (`widgets.rs`, `page_values.rs`, `scheme.rs`, `palette.rs`) and one `DrawnValues` constant per design (`default.rs`, `macos.rs`, `gnome.rs`, `windows.rs`, `kde.rs`, `xfce.rs`) (see `drawn/AGENTS.md`) |
| `factory/` | `resolved.rs` (`ResolvedNode`, `Position`, `Ground`) and `equality.rs` (its `PartialEq`) |
| `layout/` | Resolver parts (`frame.rs`, `grid.rs`, `flow.rs`, `types.rs`, `anchor.rs`, `spec.rs`, `measure.rs`, `solver.rs` + `solver/`) and its unit tests (see `layout/AGENTS.md`) |
| `names/` | `spacing.rs`, `text.rs`, `color.rs`, `measure.rs` (see `names/AGENTS.md`) |
| `paint/` | `primitives.rs`, `previews.rs`, `diagrams.rs`, `display_list.rs` (see `paint/AGENTS.md`) |

## For AI Agents

### Working In This Directory
The crate charter (`crates/tessera-ui/AGENTS.md`) applies: pure data and rules, no toolkit widget or OS handle, no platform `cfg`, no environment reads, no hardcoded user-facing strings (text is a `tessera-i18n` message id).
- A new visual value is a semantic name or a `DrawnValues` field here first; every provider table then gets its native entry in the same change. A new colour role goes in `Color` and `Color::ALL`.
- Only the closed E1 to E5 list may stay in a library; `PEER_TOLERANCE_CEILING` only falls.
- `layout.rs` and `drawn.rs` are large; add a focused module rather than growing them.
- `factory/`: A new `ResolvedNode` field that a peer reads must also be compared in `equality.rs`. Tests: `cargo nextest run --locked -p tessera-ui -E 'binary(=ui_c) and test(/^toolkit_factory::/)'`.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_a) and test(/^toolkit_layout::/)) or (binary(=ui_c) and test(/^toolkit_factory::/)) or (binary(=ui_d) and test(/^toolkit_model::/)) or (binary(=ui_a) and test(/^toolkit_names::/)) or (binary(=ui_d) and test(/^toolkit_diff::/)) or (binary(=ui_a) and test(/^toolkit_input::/)) or (binary(=ui_d) and test(/^toolkit_profile::/)) or (binary(=ui_a) and test(/^native_exceptions::/)) or (binary(=ui_b) and test(/^drawn_tokens::/)) or (binary(=ui_c) and test(/^color_roles::/))'`.

## Dependencies

### Internal
`tessera-core`, `tessera-i18n`, `crate::preferences`, `crate::view_model`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
