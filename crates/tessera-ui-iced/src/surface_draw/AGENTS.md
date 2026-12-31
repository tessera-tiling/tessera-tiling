# crates/tessera-ui-iced/src/surface_draw

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-24

## Purpose
Parts of the surface painter (`../surface_draw.rs`).

## Key Files
| File | Description |
|---|---|
| `plan.rs` | `plan`: turns the mirror nodes of a surface into items with widget, style and backdrop at the solved frames. |
| `button_look.rs` | How a button is painted: a permission level, the call to action, a bare text. |
| `look.rs` | The font and the theme roles of a painted surface. Known deviation: its fixed sizes belong in `tessera-ui`. |
| `row_drag.rs` | State of a dragged cycle row and the line that marks where it lands. |
| `icon.rs` | The shipped icon of a section, drawn on a canvas in the text colour of its row |
| `notice.rs` | The ink of a notice |
| `parts.rs` | Title bar, key cap, shaped text, slider and stepper |
| `semantics.rs` | Accessible semantics of a painted node |

## For AI Agents
- The accent is the theme accent (`Color::Accent`), never a value of this crate.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
