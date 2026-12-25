# crates/tessera-ui-macos/tests/hud

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The HUD card.

## Key Files
| File | Description |
|---|---|
| `card_badge.rs` | The badge of each card and of the shortcuts panel, with every window unseen. `TESSERA_HUD_CAPTURE_DIR` writes pictures. |
| `mac_hud.rs` | `MacHud`: the live HUD as the conformance suite reads it. |
| `hud_accent_color.rs` | The HUD takes the theme accent. Own target `hud_accent_color` (no native feature). |
| `hud_card_native.rs, hud_card_native_support.rs` | The notice as a card on the system HUD material. |
| `hud_icon_unbundled.rs` | Unbundled runs draw the shipped SVG app icon. |
| `hud_notice_lifecycle.rs` | The notice never takes focus; VoiceOver hears it. |
| `hud_notice_title.rs` | Case `hud_notice_title` of `native_views`: the title beside a level sign is never cut; no window shown. |

## For AI Agents

### Working In This Directory
Each file is a case module with `pub fn run`, pulled in by a top-level test target through `#[path]`; Cargo does not discover it on its own. A new case is added to the target's list. Tests check Tessera behavior only (not CI, scripts, docs text or host hardware). A test that builds an `AppKitRuntimeAdapter` calls `common::grant(&adapter)` before `configure_preferences`.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-macos --test hud_accent_color`; the other files are cases of `native_views` (`tests/native_views.rs`, `harness = false`, `test = false`).

## Dependencies

### Internal
`tessera-ui`, `tessera-ui-test-support`, `tessera-ui-macos`, `tessera-core`

### External
`objc2`, `objc2-app-kit`, `objc2-foundation`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
