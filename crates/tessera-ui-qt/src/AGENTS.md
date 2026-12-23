# crates/tessera-ui-qt/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Rust sources of the Qt provider: the runtime duty traits, the cxx-qt bridges to QML, the peer factory, window state and the HUD. Gated to Linux with Qt (`cfg(all(target_os = "linux", tessera_qt_available))`).

## Key Files
| File | Description |
|---|---|
| `lib.rs` | Crate gate, module list, QML module initialization (the plugin entry is `tessera-ui-plugin-qt`) |
| `provider.rs` | `QtProvider`: registry entry for `TESSERA_UI=qt` / `ui-style: qt` |
| `runtime.rs` | `QtRuntime`: application and actions; `runtime/preferences.rs` (the window), `runtime/services.rs` (timers, HUD, tray, clipboard) |
| `profile.rs` | `QtRole`, `QtProfile`: the QML component and accessible role of each node kind |
| `hud.rs` | `QtHud`, `QtVectorPainter`: frameless HUD card; `hud/layer.rs` (Tool window on X11, layer-shell overlay on Wayland), `hud/card.rs` (frames, style, content) |
| `announce.rs` | Screen-reader announcements for Qt/Kirigami |
| `palette.rs` | Colour role as text for JSON read by QML and the HUD card |
| `platform.rs` | `QtEnvironmentAppearance`; module list of `platform/` |
| `peers.rs` | `QtPeer`, `QtPeerRecord`, `QtTray`, `QtNotifier` |
| `preferences.rs` | `QtHost`, the Qt side of the window contract; module list of `preferences/` |

## Subdirectories
| Directory | Purpose |
|---|---|
| `hud/` | HUD card and window parts (see `hud/AGENTS.md`) |
| `peers/` | Peer factory and key recorder (see `peers/AGENTS.md`) |
| `platform/` | Code that touches Qt: bridges, shim wrapper, single instance, wake pipe (see `platform/AGENTS.md`) |
| `runtime/` | Parts of `QtRuntime` (see `runtime/AGENTS.md`) |
| `preferences/` | Window state, navigation and pictures (see `preferences/AGENTS.md`) |

## For AI Agents

### Working In This Directory
`#![deny(unsafe_code)]` applies; only `platform/shim.rs` opts into `unsafe`. Screen policy, text and tokens belong to `tessera-ui` and `tessera-i18n`; here only realize them. Errors are `thiserror` enums mapped into `tessera_ui` error types; never name `AppError`, never return `Result<_, String>`. `runtime.rs` still holds an unlocalized failure string (crate charter, Known deviations).

### Testing Requirements
Libtest suites without Qt: `cargo nextest run --locked -p tessera-ui-qt`. Qt-starting binaries: `env QT_QPA_PLATFORM=offscreen cargo test -p tessera-ui-qt --test qt_ui` `--test runtime --test provider_core_values`.

## Dependencies

### Internal
`tessera-core`, `tessera-i18n`, `tessera-settings`, `tessera-ui`, `tessera-ui-platform-freedesktop`.

### External
`cxx`, `cxx-qt`, `cxx-qt-lib`, `percent-encoding`, `serde_json`, `thiserror`, `zbus`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
