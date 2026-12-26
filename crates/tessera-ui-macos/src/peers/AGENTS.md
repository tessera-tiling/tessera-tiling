# crates/tessera-ui-macos/src/peers

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
`AppKitFactory`: the realizer that makes one native peer (`AppKitPeer`) per node of a `tessera-ui` tree, and keeps what the tree cannot hold (focus, scroll, an open sheet) while it updates, moves and removes peers.

## Key Files
| File(s) | Description |
|---|---|
| `factory.rs` | `AppKitFactory` state and how it builds and records a peer. |
| `dispatch.rs` | `ToolkitFactory` impl: each node kind goes to the family that realizes it. |
| `peer.rs` | `AppKitPeer` and the lifecycle the realizer drives. |
| `roles.rs` | Kind-specific peer traits: window, list, dialog, toast, recorder, search. |
| `native.rs` | `Native`, `Slot`, `Scene`: what a peer holds and where children go. |
| `apply.rs` | Brings a native object to the state a node declares. |
| `apply/` | `text.rs`, `names.rs`, `controls.rs`, `look.rs`: the parts of `apply`. |
| `place.rs` | Places a peer among its siblings. |
| `place/fit.rs`, `place/slots.rs` | How a placed child fits its stack, and where it stands in each slot. |
| `query.rs` | Reads of the live window and view tree. |
| `helpers.rs` | Small shared reads of the table and of a node. |
| `target.rs` | Target-action object reporting input to the event sink. |
| `window.rs` | Windows, dialogs, sheets and owner surfaces. |
| `sidebar.rs` | Source-list sidebar (`NSTableView`). |
| `hud.rs` | The HUD notice card. |
| `tray.rs` | Status item, notifier and menu items. |
| `text.rs` | Labels, headings, informational text. |
| `controls.rs` | Buttons, links, text entries. |
| `choice.rs` | Pop-up choices and radio buttons. |
| `switch.rs` | Switch and its caption. |
| `number.rs` | Slider with box, box alone, or the box between minus and plus (`Stepper`). |
| `segmented.rs` | `NSSegmentedControl` for `Look::Segmented`. |
| `chip.rs, face.rs` | Chip button and the push-button face. |
| `card.rs, containers.rs, board.rs, band.rs, pill.rs` | Cards, folds, stacks, flow board, banner band, toast pill. |
| `board/turning.rs`, `containers/configure.rs`, `recorder/display.rs` | `TurningStack`; stack configuration; what the recorder shows. |
| `add_row.rs, picture.rs, recorder.rs, search.rs` | Add row, pictures, shortcut recorder, search field. |
| `board/chord.rs` | Keeps the first key combination of the reorder hint on one line |
| `containers/switch_hint.rs` | Compares the solved Layouts row with the padding of the AppKit stacks |

## For AI Agents

### Working In This Directory
Obey the crate charter (`crates/tessera-ui-macos/AGENTS.md`): AppKit work runs on the main thread, no private macOS APIs, no visual literals outside `tessera-ui` tokens, no `std::env`. A peer realizes what the node declares; it never decides position, text, defaults or state. Adding a node kind means adding its case in `dispatch.rs` and a peer module here, plus a row in `profile.rs`.

### Testing Requirements
`cargo test -p tessera-ui-macos --test native_views -- <case> --exact` with the conformance cases in `tests/factory/` and `tests/parts/probe.rs`.

### Common Patterns
One module per node family, each opening with a `//!` line naming the nodes it realizes. Peers record their native objects in `Scene` and are updated in place.

## Dependencies

### Internal
`tessera-ui`, `tessera-ui-tables`, `tessera-ui-platform-macos`, `tessera-core`

### External
`objc2`, `objc2-app-kit`, `objc2-foundation`, `block2`, `objc2-quartz-core`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
