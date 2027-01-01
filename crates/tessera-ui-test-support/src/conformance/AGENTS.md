# crates/tessera-ui-test-support/src/conformance

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
The contracts every UI provider must meet, as functions a provider's own test calls with its instance: peer conformance, the window contract, announcement recording and the preference row table.

## Key Files
| File | Description |
|---|---|
| `peers.rs` | `PeerInventory`, `assert_peers_conform`, `peer_violations`, `assert_preferences_window_policy`; re-exports its children |
| `peers/probe.rs` | `Realized`, the drawn-values probe and tolerance-ratchet checks, `assert_names_follow_tree` |
| `peers/provided.rs` | `ProvidedNode`, the reference trees and `assert_provider_repeats_no_core_value` |
| `window.rs` | `WindowHarness`, `ReferenceHost`, `assert_window_conforms`, `assert_tiling_search_hits_header` |
| `announcements.rs` | `RecordedAnnouncements`: recorder for `ScreenReaderAnnouncer` conformance |
| `keyboard.rs` | `NativeKeyboard`, `AccessibleFacts`, `assert_keyboard_conforms`: native keys, focus entry and restoration, accessible name/role/state |
| `hud.rs` | `RealizedHud`, `assert_hud_conforms`, `assert_hud_plays_timeline`, `ManualTimers` |
| `swap_offer.rs` | `RealizedOfferCard`, `assert_offer_card_conforms`: playback, replay, replacement and retirement of the two pictures of an offer |
| `swap_offer_text.rs` | `RealizedOffer`, `assert_swap_offer_conforms`: the swap offer card in every shipped language at 430 and 1120, whole texts, described pictures, buttons inside the card |
| `chord.rs` | `NativeRecorder`, `assert_recorder_follows_core`: native key event to core chord |
| `cycle_rows.rs` | `RealizedCycleRow`, `assert_cycle_rows_conform`: the cycle rows of the Layouts page draw the core picture box and no number column |
| `accent.rs` | `RealizedAccent`, `assert_accent_refresh_conforms`: colour read back from realized previews after a system accent change |
| `sweep/transitions.rs` | `Transition`, `transitions`, `patched_violations`, `assert_patched_equals_fresh`: a page patched through six core state changes shows what a fresh realization shows |
| `invariants.rs` | `LayoutInvariant`, `LayoutViolation`, `layout_violations`, `assert_layout_invariants`: the placed frames and the box checks (overlap, containment, truncation, held size, shared extent) |
| `invariants/lists.rs` | The invariants over list rows, controls and cards: uniform list, column alignment, minimum target, status card |
| `rows.rs` | `RowAction`, `Drive`, `PreferenceRow`, `RowInput`, `RowOutcome`: the preferences row/action table and its checks |
| `navigation.rs` | `assert_navigation_rows_match`: realized navigation rows equal the core `navigation_rows` |
| `reorder_hint.rs` | `assert_reorder_hint_keycaps`: reads the reorder hint key caps from a realized tree |
| `sweep.rs` | `sweep`, `SweptPage`: every Preferences section at two widths and in two schemes |
| `sweep/dump.rs` | Node dump of a swept page, written only when `TESSERA_NODE_DUMP_DIR` is set |
| `disabled_reason.rs` | A control that is off says why, in the page and to a screen reader |
| `guide.rs` | Records what a provider paints for the guide, in paint order |
| `notice_events.rs` | Observes the platform event stream from a separate accessibility client |
| `problems.rs` | Checks of the reported problems |
| `reader.rs` | What a screen reader observes, independent of geometry |
| `session_recorder.rs` | Checks of the contributed shortcut rows |
| `undo.rs` | The part of Undo that is visible at the provider boundary |
| `wrapped_parts.rs` | `fill_wrapped_parts`, `places_line`, `drag_row_faults`: the line with the places of a layout and the link beside the drag modifier, read from a real window in every language |

## Subdirectories
| Directory | Purpose |
|---|---|
| `rows/` | Row table and the checks over it (see `rows/AGENTS.md`) |

## For AI Agents

### Working In This Directory
A check names the rule it enforces and does not weaken it to fit one provider. The provider supplies the instance and any host-side effect; nothing here names a toolkit.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-test-support` for the unit tests; provider crates run the checks (for Qt: `env QT_QPA_PLATFORM=offscreen cargo test -p tessera-ui-qt --test qt_ui` `-- qt_ui::components::rows_conform`).

## Dependencies

### Internal
`tessera-ui` (`toolkit`, `preferences`, window controller), `tessera-core`, `tessera-settings`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
