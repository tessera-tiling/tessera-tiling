# crates/tessera-ui/src/hud

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
The heads-up display model: localized HUD text, the card visual contract, placement and fit math, the notice type and the fade/hold timeline. It reports what the backend reconciled and never issues geometry.

## Key Files
| File | Description |
|---|---|
| `../hud.rs` | Module root: `HUD_TIMEOUT`, `HUD_IDS`, `HudSurface` trait, `Hud` |
| `card.rs` | `HudCard`, `HUD_CARD`, `HudColor`, the fade curve |
| `message.rs` | `HudMessage` and `hud_text` |
| `notice.rs` | `HudNotice`, `HudPlacement`, `NativeWindow` |
| `bad_news.rs` | Notices of bad news whose words are no `HudMessage`, each with its level |
| `place.rs` | `centered_origin`, `fit_card`, `hud_screen`, `HudFit`, `HudScreen` |
| `timeline.rs` | `HudTimeline`, `HudPhase`, `HudStep`, `HudDriver`, `HudWindowLayer` |
| `tests.rs` | Declares the unit test modules `card`, `message` and `notice` |

## Subdirectories
| Directory | Purpose |
|---|---|
| `tests/` | Unit tests for `card`, `message` and `notice` (see `tests/AGENTS.md`) |

## For AI Agents

### Working In This Directory
The crate charter (`crates/tessera-ui/AGENTS.md`) applies: pure data and rules, no toolkit widget or OS handle, no platform `cfg`, no environment reads, no hardcoded user-facing strings (text is a `tessera-i18n` message id).
- Colours are roles (`ColorSpec::role(Color::Overlay)`), never hex literals.
- Placement and fit are pure functions of rectangles and points passed in.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui --all-features`; integration tests: `cargo nextest run --locked -p tessera-ui -E '(binary(=ui_c) and test(/^hud_card::/)) or (binary(=ui_b) and test(/^hud_place_wm::/)) or (binary(=ui_a) and test(/^hud_placement_contract::/)) or (binary(=ui_a) and test(/^hud_surface_feed::/)) or (binary(=ui_d) and test(/^hud_text_room::/)) or (binary(=ui_b) and test(/^hud_text_styles::/))'`.

## Dependencies

### Internal
`crate::toolkit` (`Tree`, `DrawnValues`, `Color`), `crate::preview`, `tessera-core` geometry, `tessera-i18n`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
