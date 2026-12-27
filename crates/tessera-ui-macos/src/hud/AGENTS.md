# crates/tessera-ui-macos/src/hud

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
The implementation of the borderless, non-activating `NSPanel` HUD that `src/hud.rs` exposes. The panel lets clicks through unless the notice has buttons.

## Key Files
| File | Description |
|---|---|
| `imp.rs` | The panel and what it keeps between two notices. |
| `badge.rs` | The badge on the top edge of a card or of the shortcuts panel, in a see-through, click-through child panel. |
| `imp/draw.rs` | Realizing the card tree, painting its picture and miniature, and laying out and masking its text. |
| `paint.rs` | CoreGraphics / AppKit implementation of `VectorPainter` for `drawRect:` contexts. |
| `panel.rs` | The key panel of the guide; it does not activate the application |

## For AI Agents

### Working In This Directory
Obey the crate charter (`crates/tessera-ui-macos/AGENTS.md`): AppKit work runs on the main thread, no private macOS APIs, no visual literals outside `tessera-ui` tokens, no `std::env`. The HUD tree is realized with `AppKitFactory` (`src/peers/hud.rs`); this directory holds the panel and painter, not HUD content decisions.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-macos --test hud_accent_color`; native cases in `tests/hud/` run through `native_views`.

## Dependencies

### Internal
`tessera-ui`, `tessera-ui-platform-macos`

### External
`objc2`, `objc2-app-kit`, `objc2-foundation`, `objc2-core-graphics`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
