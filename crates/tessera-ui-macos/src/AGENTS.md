# crates/tessera-ui-macos/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
The provider's source: entry points in `lib.rs`, the provider (`provider.rs`) and its runtime (`runtime.rs`), the peer realizer (`peers/`), the Preferences window (`preferences/`), the HUD panel (`hud/`), and the small native services the provider owns (`announce.rs`, `clipboard.rs`, `platform/`).

## Key Files
| File | Description |
|---|---|
| `lib.rs` | Module declarations and the public re-exports (`AppKitProviderFactory`, `AppKitUiProvider`, `AppKitRuntimeAdapter`, `AppKitHudSurface`, `AxRole`). |
| `provider.rs` | `AppKitUiProvider`, `AppKitProviderFactory`, `APPKIT_PROVIDER_ID`: the provider id, the probe and the application it opens. |
| `runtime.rs` | `AppKitRuntimeAdapter`: the run loop, actions, clipboard, timers, and the Preferences, HUD and tray hosts. |
| `profile.rs` | `AppKitProfile`: which native component realizes each kind of node. |
| `translation.rs` | `SfSymbol`: the SF Symbol of each part the system draws. No other module names one. |
| `error.rs` | `PrefsError` (`thiserror`), wrapping `NativeError` of `tessera-ui-platform-macos`. |
| `announce.rs` | VoiceOver announcements and the `set_announcement_tap` listener port. |
| `clipboard.rs` | `NSPasteboard` writes. |
| `hud.rs` | The `NSPanel` HUD behind `AppKitHudSurface`. |
| `peers.rs` | Module root of the `AppKitFactory` realizer. |
| `platform.rs` | Application catalog, fatal alert, host facts, notice thumbnail. |
| `preferences.rs` | Module root of the Preferences window. |
| `platform/host_facts.rs` | What diagnostics report about the host process: OS version, architecture, Accessibility grant, bundle and signing. |
| `platform/thumbnail.rs` | The layout tile drawn in the HUD beside the notice text, with this provider's colour table over the primitives of `tessera-ui-platform-macos`. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `hud/` | HUD panel implementation and vector painter (see `hud/AGENTS.md`) |
| `peers/` | One native peer per `tessera-ui` node (see `peers/AGENTS.md`) |
| `platform/` | Provider-owned native services that no other module owns: host facts for diagnostics and the notice thumbnail. The run loop, main menu and injected faults are in `tessera-ui-platform-macos` |
| `preferences/` | Preferences window, pages, widgets, permission panel (see `preferences/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- Obey the crate charter (`crates/tessera-ui-macos/AGENTS.md`): AppKit work runs on the main thread, no private macOS APIs, no visual literals outside `tessera-ui` tokens, no `std::env`. The provider's surfaces come from the `ToolkitFactory` of `tessera-ui`. Failures become `tessera_ui::UiError`, `AutostartError` or queued `UiRuntimeFailure` values; never name `AppError`.
- `platform/`: Mechanism for OS services (tray, notifications, autostart, run loop) does not belong here; it belongs in `tessera-ui-platform-macos`.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-macos` (tests that need no window). Native cases: `cargo test -p tessera-ui-macos --test native_views -- <case> --exact`; runs that need Accessibility trust use the `app.tesseratiling.Smoke` bundle under `/tmp/tessera-mac-ax.lock` (see the crate charter).

### Common Patterns
Native objects are `!Send` and kept behind `MainThreadMarker`; `AppKitHudSurface` is `!Send` through `PhantomData`. Modules open with `//!` docs stating what they own.

## Dependencies

### Internal
`tessera-ui`, `tessera-ui-platform-macos`, `tessera-ui-tables`, `tessera-core`, `tessera-i18n`, `tessera-settings`

### External
`objc2`, `objc2-app-kit`, `objc2-core-foundation`, `objc2-core-graphics`, `objc2-foundation`, `objc2-quartz-core`, `block2`, `thiserror`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
