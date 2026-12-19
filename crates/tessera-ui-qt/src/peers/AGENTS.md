# crates/tessera-ui-qt/src/peers

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The Qt realizer of the `tessera-ui` node model and the Qt side of the shortcut recorder.

## Key Files
| File | Description |
|---|---|
| `../peers.rs` | `QtPeer`, `QtPeerRecord`, `QtTray`, `QtNotifier`: the peers and services the factory makes |
| `factory.rs` | `QtFactory`: one peer per node, recording the QML component and accessibility role (from `../profile.rs`); `PageRowsError` |
| `json.rs` | `node_json`, `drawn_json` and the other JSON QML reads for a node; `json/picture.rs` holds the picture JSON (monitor topology, miniatures, picture plans) |
| `recorder.rs` | Qt key events converted to the neutral chord grammar of `tessera_ui::preferences::chord`, and Qt key-sequence spelling |

## For AI Agents

### Working In This Directory
Peers hold no Qt type and keep no frame: Qt places nodes with QML containers, so placement is proven on live QML items in `tests/qt_ui/window/peer_frames.rs`. The factory realizes the node, it does not decide structure or values.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-qt --test peer_factory --test probe` (no Qt application starts). Live half: `env QT_QPA_PLATFORM=offscreen cargo test -p tessera-ui-qt --test qt_ui`.

## Dependencies

### Internal
`tessera_ui::toolkit`, `tessera_ui::preferences::chord`.

### External
`thiserror`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
