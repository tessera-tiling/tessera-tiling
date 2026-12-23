# crates/tessera-ui-platform-windows/src/render

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Windows-only submodules of `render.rs`: GDI drawing and text measurement.

## Key Files
| File | Description |
|---|---|
| `gdi.rs` | `Owned` and `Dc` guards that delete GDI objects on drop, selection guards and `draw_text`. |
| `text.rs` | `text_width` and measurement of text as the system draws it. It draws nothing. |

## For AI Agents
- Every `unsafe` block needs a `SAFETY` comment.
- `draw_text` draws nothing for empty text: an empty slice crashes `DrawTextW`. Keep that guard.
- `cross check --target x86_64-pc-windows-msvc -p tessera-ui-platform-windows`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
