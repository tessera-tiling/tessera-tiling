# crates/tessera-ui-iced/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-24

## Purpose
The sources of the iced provider. The crate description is in `../AGENTS.md`.

## Key Files
| File | Description |
|---|---|
| `lib.rs` | Module declarations of the crate. |
| `mirror.rs` | `MirrorStore`, `IcedPeer`: one entry per live node, keyed by node id. |
| `factory.rs` | `IcedFactory`: every node becomes a peer that writes to the mirror. |
| `view.rs` | `draw`: places each node at the frame `layout::solve` returns. |
| `input.rs` | `IcedInput`, `to_neutral`: control output to the neutral event. |
| `profile.rs` | `IcedProfile`: the accessibility role of each kind of node. |
| `provider.rs` | `IcedProvider`: answers only when `TESSERA_UI=iced` names it. |
| `runtime.rs` | `IcedRuntime`: the application duties and the daemon boot. |
| `shell.rs` | The `iced::daemon` loop: HUD and pane windows, timers and wakes. |
| `layer.rs` | The layer-shell host of the HUD card on wlr compositors. |
| `process.rs` | The separate Preferences window process of a layer-shell session. |
| `platform.rs` | Per-OS dress of the HUD window: no focus, and click-through unless the notice has buttons. |
| `hud.rs` | `placement_for`, `IcedHud`: where each session puts the HUD. |
| `hud_draw.rs` | Geometry and widgets of the HUD card. |
| `services.rs` | `IcedTray`, `IcedNotifier`: forward to the platform backends. |
| `preferences.rs` | The Preferences window host: realizes the core pages into the mirror. |
| `window_state.rs` | `WindowState`: what the core window controller commands. |
| `dialogs.rs` | The modal question and sheet over the Preferences window. |
| `folder.rs` | The directory chooser bound to its owner window. |
| `picture.rs` | Paints the core picture plans (mouse, layout, spacing, areas) on an iced canvas. |
| `surface_draw.rs` | The painter of every surface except the HUD. |
| `a11y.rs` | The AccessKit tree of a pane window. |
| `a11y/adapter.rs` | Serves the tree of each pane, HUD card and guide over AT-SPI, UI Automation or NSAccessibility, on the event-loop thread. |
| `panel.rs` | The surface of the guide |
| `hud_draw/accessibility.rs` | Accessible content of the card and activation of its buttons |

## Subdirectories
| Directory | Purpose |
|---|---|
| `a11y/` | Accessibility of the pane windows; the pure tree builder is `a11y.rs` |
| `preferences/` | Measuring and off-screen rendering (see `preferences/AGENTS.md`) |
| `shell/` | Daemon shared state and row drag (see `shell/AGENTS.md`) |
| `surface_draw/` | Draw plan and row drag state (see `surface_draw/AGENTS.md`) |

## For AI Agents
- Surfaces but the HUD card are planned from the mirror. Sizes, colours and order come from `tessera-ui`.
- `cargo nextest run --locked -p tessera-ui-iced`.
- `a11y/`: The macOS adapter needs `unsafe` with a valid `NSView`, on the main thread.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
