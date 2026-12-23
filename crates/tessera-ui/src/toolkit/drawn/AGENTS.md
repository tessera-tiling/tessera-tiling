# crates/tessera-ui/src/toolkit/drawn

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
The values of drawn content (`DrawnValues` in `../drawn.rs`), per design.

## Key Files
| File | Description |
|---|---|
| `default.rs` | The values every design starts from |
| `gnome.rs` | Values of the GNOME design |
| `kde.rs` | Values of the KDE Plasma design |
| `xfce.rs` | Values of the Xfce design |
| `macos.rs` | Values of the macOS design |
| `windows.rs` | Values of the Windows design |
| `widgets.rs` | Value types of the shared widgets: previews, cards, toasts, keycaps, rows, fields and tags |
| `page_values.rs` | Values of the Areas, Layouts and Rules pages |
| `scheme.rs` | Per-scheme colors and the sidebar selection |
| `palette.rs` | Diagram and canvas constants, color blending and the diagram palettes |

## For AI Agents
- A new drawn value goes here once; providers do not define their own.
- Tests: `cargo nextest run --locked -p tessera-ui -E '(binary(=ui_b) and test(/^drawn_tokens::/)) or (binary(=ui_a) and test(/^drawn_source::/))'`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
