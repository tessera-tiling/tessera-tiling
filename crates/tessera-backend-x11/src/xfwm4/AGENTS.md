# crates/tessera-backend-x11/src/xfwm4

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
The X11 and xfwm4 protocol of the adapter: EWMH and ICCCM properties, RandR outputs, the XKB keyboard, decorations, the debug inspection reads and the drag filter. The adapter roles (`adapter.rs`, `session/`, `contracts/`, `client/`, `hotkeys/`) use these modules; policy stays in `tessera-backend` and `tessera-core`.

## Key Files
| File | Description |
|---|---|
| `../xfwm4.rs` | Module list and the RandR version helpers (`randr_version`, `has_logical_monitors`) |
| `decorations.rs` | Hiding and restoring decorations through `_MOTIF_WM_HINTS` (`restore.rs`, `property.rs`) |
| `decorations/` | Parts of the decoration code declared in `decorations.rs`, which hides and restores xfwm4 decorations through `_MOTIF_WM_HINTS` |
| `randr.rs` | Pure RandR/EDID parsing and the output cache |
| `keyboard.rs` | XKB keymap translation (`ChordError`, `MalformedKeymap`) |
| `mouse_filter.rs` | Pointer event decoding |
| `debug.rs` | Headless window and environment inspection dump |
| `ewmh.rs` | Parent module of `ewmh/` |
| `decorations/property.rs` | Reads and writes of the `_MOTIF_WM_HINTS` value that Tessera saves and restores. |
| `decorations/restore.rs` | Restores hidden decorations: one batch of writes, then the settle of each frame. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `ewmh/` | EWMH/ICCCM atoms, decoders, struts, frame extents, client messages (see `ewmh/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- A mutation is `Applied` only after the X server state is read back; a sent or flushed request is not enough.
- Never select `SubstructureRedirectMask`, claim `WM_Sn` or reparent windows.
- Drag deltas, hover/warp/focus guard durations and the settle verdict live in `tessera-backend` / `tessera-core`; this directory decodes X11 facts and passes ids and instants.
- Keep `x11rb` types out of public signatures that `tessera-backend` sees.
- `decorations/`: Keep the original hints on the window before you hide a frame. Tests: `cargo nextest run --locked -p tessera-backend-x11 --lib --test x11_behavior`; the live decoration tests run with `cargo nextest run --locked -p tessera-backend-x11 --test smoke_x11 --run-ignored only` inside the `x11` live session.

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
