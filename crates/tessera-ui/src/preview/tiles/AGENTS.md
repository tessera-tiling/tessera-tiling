# crates/tessera-ui/src/preview/tiles

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Thumbnail plans of a layout for two surfaces: the notice/area card and the tray menu entry.

## Key Files
| File | Description |
|---|---|
| `card.rs` | `HudThumbnailPlan`, `HudTilePlan`, `HudBadgePlan`: backdrop, tiles and the "+N" badge |
| `menu.rs` | `MenuThumbnailPlan`, `MenuTilePlan`, `MenuBadgePlan` |

## For AI Agents

### Working In This Directory
The crate charter (`crates/tessera-ui/AGENTS.md`) applies: pure data and rules, no toolkit widget or OS handle, no platform `cfg`, no environment reads, no hardcoded user-facing strings (text is a `tessera-i18n` message id).
- Plans are values; a library only paints them.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_b) and test(/^preview_thumbnail::/)) or (binary(=ui_c) and test(/^menu_thumbnail_size::/)) or (binary(=ui_c) and test(/^hud_card::/))'`.

## Dependencies

### Internal
`super` (`tiles.rs`), `crate::toolkit::drawn`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
