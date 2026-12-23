# crates/tessera-backend-x11/src/xfwm4

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
The X11 and xfwm4 protocol of the adapter: EWMH and ICCCM properties, RandR outputs, the XKB keyboard, decorations, the debug inspection reads and the drag filter. The adapter roles (`adapter.rs`, `session/`, `contracts/`, `client/`, `hotkeys/`) use these modules; policy stays in `tessera-backend` and `tessera-core`.

## Key Files
| File | Description |
|---|---|
| `../xfwm4.rs` | Module list and the RandR version helpers (`randr_version`, `has_logical_monitors`) |
| `decorations.rs`, `decorations/` | Hiding and restoring decorations through `_MOTIF_WM_HINTS` (`restore.rs`, `property.rs`) |
| `randr.rs` | Pure RandR/EDID parsing and the output cache |
| `keyboard.rs` | XKB keymap translation (`ChordError`, `MalformedKeymap`) |
| `mouse_filter.rs` | Pointer event decoding |
| `debug.rs` | Headless window and environment inspection dump |
| `ewmh.rs` | Parent module of `ewmh/` |

## Subdirectories
| Directory | Purpose |
|---|---|
| `decorations/` | Parts of `decorations.rs` (see `decorations/AGENTS.md`) |
| `ewmh/` | EWMH/ICCCM atoms, decoders, struts, frame extents, client messages (see `ewmh/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- A mutation is `Applied` only after the X server state is read back; a sent or flushed request is not enough.
- Never select `SubstructureRedirectMask`, claim `WM_Sn` or reparent windows.
- Drag deltas, hover/warp/focus guard durations and the settle verdict live in `tessera-backend` / `tessera-core`; this directory decodes X11 facts and passes ids and instants.
- Keep `x11rb` types out of public signatures that `tessera-backend` sees.

### Testing Requirements
- Scripted-server unit tests: `cargo nextest run --locked -p tessera-backend-x11 --lib`.
- Live contract tests only inside the isolated X display harness (see `../../AGENTS.md`), never on the user's display.

### Common Patterns
- Pure decoders separated from I/O so they test without a server (`ewmh/decode.rs`, `randr.rs`, `keyboard.rs`).

## Dependencies

### Internal
`tessera-backend`, `tessera-core`.

### External
`x11rb` (only here), `rustix`, `thiserror`, `tracing`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
