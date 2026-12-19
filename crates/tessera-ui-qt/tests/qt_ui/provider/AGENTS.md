# crates/tessera-ui-qt/tests/qt_ui/provider

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The Qt provider itself: its place in the provider registry, peer factory, the toast the bridge hands to QML, translators, wake trigger, chords and drawn-value probes.

## Key Files
| File | Description |
|---|---|
| `mod.rs` | Module list |
| `selection.rs` | The provider's place in the registry: preferred on Plasma and LXQt, probe available off a Qt desktop (the plugin header is checked by `tessera-ui-plugin-qt`) |
| `peer_factory.rs, drawn_probe.rs, dark_fill.rs` | Peer factory and drawn values on live items, dark fill |
| `toast.rs, qt_translators.rs, wake_trigger.rs, shortcut_chord.rs` | Toast, translators, wake pipe, shortcut chord |

## For AI Agents

### Working In This Directory
Register a new module in `mod.rs`. Modules run inside the single `qt_ui` process on the offscreen platform and use the shared helpers in `../../support/`.

### Testing Requirements
`env QT_QPA_PLATFORM=offscreen cargo test -p tessera-ui-qt --test qt_ui`

## Dependencies

### Internal
`../../support/`, `tessera-ui-qt` crate internals, `tessera-ui-test-support`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
