# crates/tessera-backend/src/facets

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Protocol-neutral session inventory and atomic operation facets: plain data plus traits. No display-protocol, keyboard-map or window-manager type crosses this boundary.

## Key Files
| File | Description |
|---|---|
| `../facets.rs` | `RequestStatus`, `next_hotkey_id`, re-exports |
| `inventory.rs` | `OutputId`, `ScreenSpace`, `OutputInfo`, the session snapshot, `PRIMARY_OUTPUT_FALLBACK_INDEX`, `ApplicationName`, `executable_name` |
| `geometry.rs` | `GeometryRequest`, `GeometrySubmit`, `WindowMinimize`, `GeometryOutcome`, `WindowStateOutcome` |
| `focus.rs` | `WindowFocusRead`, `WindowFocusRequest`, `FocusOutcome`, `WarpOutcome`, `confirm_focus` |
| `fullscreen.rs` | `WindowFullscreen`: real OS fullscreen gate |
| `outputs.rs` | `OutputEnumeration`, `OutputGeometry`, `PointerPosition` |
| `normalize.rs` | Validates raw output geometry and clips the work area to its output before layout sees it |
| `workspace.rs` | `WorkspaceEnumeration`, `WorkspaceActivation`, `WindowWorkspaceMove`, sticky outcomes |
| `shortcuts.rs` | `Modifiers`, `KeyChord`, `KeyBinding`, conflict detection and owners |
| `shortcuts/plan.rs` | `plan_grabs`, `plan_shortcut_registration`, `ProtocolKeymap` |
| `shortcuts/query.rs` | `ShortcutQueryState` and the shortcut inventory query deadline |
| `shortcuts/registration.rs` | `GlobalHotkeyRegister`, `HotkeyRegistrar`, `register_hotkeys`, the hotkey outcomes |
| `picker.rs` | `PickerFacet`, `PickMachine`, `PickInput`, `PickStep` |
| `decorations.rs` | `DecorationFacet`, `Decorations`, `DecorationRefusal` |
| `above.rs`, `background.rs` | `WindowAbove`, `WindowBackground` |
| `size_limits.rs` | `WindowSizeLimits`, `WindowSizeLimitsRead` |
| `refusal_memory.rs` | `RefusalMemory`: refused frame requests not to be re-sent |

## Subdirectories
| Directory | Purpose |
|---|---|
| `shortcuts/` | Grab planning, the inventory query and hotkey registration (see `shortcuts/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- One atomic trait per capability; a backend that cannot answer reports unsupported, never a fabricated value (for example no fake point from `PointerPosition`).
- No `x11rb`, `zbus`, `HWND`, `AXUIElement` or `gtk` types in any signature.
- A new facet needs its `BackendOperation`, an entry in `../session/facets.rs`, and a contract case in `tessera-backend-test-support`.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend --test contract decorations_contract picker_contract pointer_contract` and `cargo nextest run --locked -p tessera-backend --test port_behavior native_facets facet_forwarding`

### Common Patterns
Trait plus outcome enum per facet; pure helper functions (`confirm_focus`, `next_hotkey_id`) alongside.

## Dependencies

### Internal
`tessera-core`; `../capabilities`.

### External
`thiserror` (`decorations.rs`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
