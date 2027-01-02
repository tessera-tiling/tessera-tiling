# tessera-ui-iced

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Responsibility

Experimental, opt-in iced provider of the neutral tree on Linux (GNOME, KDE Plasma, Xfce),
macOS and Windows. One `MirrorStore` holds the resolved node of every live peer; each
surface but the HUD card is planned from that store at the frames `layout::solve` returns through `IcedTable`. Tray and notifications delegate to the platform backends; the HUD is
an iced window or a wlr layer surface. Never changes the realizer, the diff or the
neutral event path, and never forks iced (upstream 0.14, `iced_layershell` 0.19).

- `src/mirror.rs`: `MirrorStore` (one entry per live node, keyed by node id) and
  `IcedPeer` (its node id plus the shared store; `update`/`move_to`/`remove`).
- `src/factory.rs`: `IcedFactory` realizing every node kind through the mirror.
- the exhaustive `TranslationTable` is realized by `tessera_ui_tables::iced::IcedTable`
  (`tessera-ui-tables`), shared with the other toolkits; this crate passes it.
- `src/view.rs`: `draw` solves the frames of a tree and realizes it into the mirror.
- `src/window_state.rs`: `WindowState`, what the preferences window shows as the core's
  `WindowController` commands it (`tests/window_contract.rs` runs the window kit on it).
- `src/input.rs`: iced messages to neutral events.
- `src/a11y.rs`: the AccessKit tree of a pane window (pure, from the painted items) and the
  input an assistive-technology action stands for. `src/a11y/adapter.rs` serves it through
  `accesskit_unix` (Linux), `accesskit_windows` or `accesskit_macos`: a pane window opens
  hidden, `window::run` attaches the adapter, then the window is shown; actions return
  through the shell queue as `Message::Control`, so the modal rule holds.
- `src/provider.rs`: `IcedProvider` (answers only when forced), `src/services.rs`
  (tray, notifier), `src/hud.rs` (`HudSurface::placement`).
- `src/runtime.rs`: `IcedRuntime`, every application duty; the tray and the notifier are the
  platform's (StatusNotifierItem, status item, notification-area icon), never drawn by iced.
- `src/shell.rs`: the `iced::daemon` that hosts the HUD card as a window (X11, macOS,
  Windows); `src/platform.rs` dresses that window per OS; `src/hud_draw.rs` draws the card.
- `src/layer.rs` (Linux): the `iced_layershell` daemon that hosts the card as an overlay
  surface (click-through unless the notice has buttons) where the compositor has wlr-layer-shell (placement `Surface`).
- `tests/smoke_hud_live.rs` and `tests/smoke_tray_live.rs` (`harness = false`, `test = false`;
  run each with `--test <name>`): the live HUD and tray checks; UNRUN without a session.

This crate must obey `tessera-ui`: it must decide nothing and hold no rule of its own (root `AGENTS.md`, "The neutral crates decide, the adapters obey"). A rule that it still holds is a known deviation, never a model for new code.

## Key Files

| File | Description |
|---|---|
| `Cargo.toml` | Per-OS dependencies and the five `harness = false` live test targets. |

## Subdirectories

| Directory | Purpose |
|---|---|
| `src/` | Crate sources (see `src/AGENTS.md`) |
| `tests/` | Conformance, layout and live session checks (see `tests/AGENTS.md`) |

## Must not

- Decide structure, sizes, spaces, colors or order: those come from the node
  `tessera-ui` resolves. This crate only mirrors nodes and maps widgets to them.
- Depend on a backend crate (`tessera-backend*`) or `tessera-config` in production
  dependencies, or use `unsafe` beyond the documented blocks: the HUD window dress, badge shape and reduced-motion query in `src/platform.rs`, the timer boxes in `src/shell/shared.rs`, and the macOS
  `accesskit_macos::SubclassingAdapter::new` in `src/a11y/adapter.rs` (a valid `NSView`: the
  live window's content view, inside `window::run` on the main thread), and the native folder
  chooser in `src/folder.rs`.
- Require a display or a bus for `cargo nextest run --locked -p tessera-ui-iced` (mirror unit tests run
  anywhere; HUD/session tests run only in a display or bus session and UNRUN is never
  a pass).

## Testing

`cargo nextest run --locked -p tessera-ui-iced mirror` runs anywhere. `cargo nextest run --locked -p tessera-ui-iced --test layout_invariants` draws every
swept Preferences page through `IcedFactory` and checks the mirror's frames against the layout
invariants of `tessera_ui_test_support::conformance`; it runs anywhere. Full-suite and HUD runs follow the
plan: unit tests anywhere, display/bus tests only in a display or bus session.

## Dependencies

Workspace: `tessera-ui`, `tessera-core`, `tessera-i18n`, `tessera-ui-tables` and the
`tessera-ui-platform-*` crate of the system. External: `iced` 0.14 (`wgpu` + `tiny-skia`), `iced_layershell` 0.19, `accesskit` 0.25 with
`accesskit_unix` 0.24 (tokio), `accesskit_windows` 0.35, `accesskit_macos` 0.27.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
