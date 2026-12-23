# crates/tessera-ui-adwaita/src/peers

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
The libadwaita peers: how `AdwFactory` (`../peers.rs`) realizes each node of the neutral tree.

## Key Files
| File | Description |
|---|---|
| `window.rs` | Window-level nodes: windows, questions, cards, groups, lists, diagrams, previews, banners and toasts. |
| `row.rs` | Row nodes: list rows, radio rows, switches, choices, numbers and entries. |
| `content.rs` | Inline content: chips, info and feedback lines, notes, colour swatches, buttons and menu buttons. |
| `control.rs` | `AdwControl`, the control peer: what a realized row or widget keeps, its links, parts and held values. |
| `layout.rs` | Row layout: combo entries, hidden chrome, filled cards and holders, prefixes, number fit and stacked combo rows. |
| `style.rs` | CSS overrides from the core table and the one-line chosen text of a dropdown. |
| `toast.rs` | `AdwToastPeer`: notices queued on the window `AdwToastOverlay`. |
| `tests.rs` | Unit tests of the peers and the CSS overrides. |

## For AI Agents
- Sizes, colours and texts come from `tessera-ui`; add no literal and no branch for one page or control id.
- `cargo nextest run --locked -p tessera-ui-adwaita --lib peers::`; display tests are `#[ignore]`d and need a private X server and session bus.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
