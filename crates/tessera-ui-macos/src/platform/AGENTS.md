# crates/tessera-ui-macos/src/platform

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Provider-owned native services that no other module owns: host facts for diagnostics and the notice thumbnail. The run loop, main menu and injected faults are in `tessera-ui-platform-macos`.

## Key Files
| File | Description |
|---|---|
| `host_facts.rs` | What diagnostics report about the host process: OS version, architecture, Accessibility grant, bundle and signing. |
| `thumbnail.rs` | The layout tile drawn in the HUD beside the notice text, with this provider's colour table over the primitives of `tessera-ui-platform-macos`. |

## For AI Agents

### Working In This Directory
Obey the crate charter (`crates/tessera-ui-macos/AGENTS.md`): AppKit work runs on the main thread, no private macOS APIs, no visual literals outside `tessera-ui` tokens, no `std::env`. Mechanism for OS services (tray, notifications, autostart, run loop) does not belong here; it belongs in `tessera-ui-platform-macos`.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-macos` (cross-platform and golden tests). Native cases: `cargo test -p tessera-ui-macos --test native_views -- <case> --exact`; runs that need Accessibility trust use the `app.tesseratiling.Smoke` bundle under `/tmp/tessera-mac-ax.lock` (see the crate charter).

## Dependencies

### Internal
`tessera-ui-platform-macos`, `tessera-ui`, `tessera-ui-tables`

### External
`objc2`, `objc2-app-kit`, `objc2-foundation`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
