# crates/tessera-ui-windows/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Source of the WinUI 3 UI provider: the provider factory, the pure peers and profile, the runtime adapters that wire Preferences actions beside the `tessera-ui-platform-windows` services, and the Windows-only WinUI window code.

## Key Files
| File | Description |
|---|---|
| `lib.rs` | Module list and re-exports; `forbid(unsafe_code)` off Windows. |
| `provider.rs` | `WINUI_PROVIDER_ID` (`"winui"`) and `WinUiProviderFactory`: chosen when the WinUI 3 runtime can run, refused with a typed reason otherwise; pure, tested on every host. |
| `profile.rs` | `WinUiProfile` (control class per node kind), `WinUiTranslation`, `uia_heading_level`, `PrefsMetrics` (known deviation: pixel values that this crate holds itself). |
| `hud.rs` | `WinUiSessionHud` and the `HudSurface` of a peer. |
| `peers.rs` | `WinUiPeer`, `WinUiToolkitFactory`; `peers/dialog.rs` (`WinUiSheetPeer`, `WinUiDialogPeer`), `peers/services.rs` (tray and notification backends), `peers/tree.rs` + `peers/tree/` (Windows only: the `Painter`). |
| `runtime.rs` | `Win32RuntimeAdapter`; `runtime/preferences.rs` (`dispatch_preferences_change`, opening Preferences, owner requests), `runtime/winui.rs` (`WinUiRuntimeAdapter`); delegates OS services to `tessera-ui-platform-windows`. |
| `platform.rs` | Windows only: the WinUI 3 host (`open`, `reload`, `ask`, `STYLE`). |
| `preferences.rs` | `WinUiThemePalette` and the `preferences/` parts (`#[doc(hidden)] pub`). |
| `panel.rs` | The WinUI guide window on the shared shell |
| `panel/observation.rs` | Measured values of the guide, read on the window thread for the tests |

## Subdirectories
| Directory | Purpose |
|---|---|
| `platform/` | Windows-only FFI: theme bridge and native window frame (see `platform/AGENTS.md`) |
| `preferences/` | Page shell, paint, SVG helpers and the window (see `preferences/AGENTS.md`) |
| `peers/` | Dialog and service peers and the tree painter (see `peers/AGENTS.md`) |
| `runtime/` | Preferences dispatch and the WinUI runtime adapter (see `runtime/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- Windows OS services do not belong here; add them to `tessera-ui-platform-windows`.
- Keep `peers.rs`, `profile.rs`, `hud.rs`, `provider.rs` and the host-neutral `preferences/` files free of Win32 types so they test on every host; `peers/tree/` and `preferences/window/{component,confirm,remote}` are Windows only.
- Errors are `thiserror` enums; no hand-written `Display`; no `Result<_, String>`.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-windows`; cross lint `cross clippy --target x86_64-pc-windows-msvc -p tessera-ui-windows`.

## Dependencies

### Internal
`tessera-core`, `tessera-i18n`, `tessera-settings`, `tessera-ui`, `tessera-ui-platform-windows`, `tessera-ui-tables`.

### External
`tracing`, `windows`, `windows-reactor` (Windows).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
