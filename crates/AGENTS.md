# crates

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose

Every crate of the Cargo workspace. Each crate directory has its own `AGENTS.md` charter (responsibility, main files, what it owns, what it must not do, where new code goes, how to test it). The crate table in `../AGENTS.md` is the one-line summary of each charter.

## Subdirectories

| Directory | Purpose |
|---|---|
| `tessera-core/` | Protocol-neutral tiling domain (see `tessera-core/AGENTS.md`) |
| `tessera-backend/` | Backend port, capability facets and the deadline driver (see `tessera-backend/AGENTS.md`) |
| `tessera-backend-bridge/` | Shared driver of the GNOME and KWin extension backends (see `tessera-backend-bridge/AGENTS.md`) |
| `tessera-backend-x11/` | xfwm4 / X11 adapter (see `tessera-backend-x11/AGENTS.md`) |
| `tessera-backend-gnome/` | GNOME Shell extension adapter (see `tessera-backend-gnome/AGENTS.md`) |
| `tessera-backend-kwin/` | KWin script adapter (see `tessera-backend-kwin/AGENTS.md`) |
| `tessera-backend-macos/` | macOS Accessibility adapter (see `tessera-backend-macos/AGENTS.md`) |
| `tessera-backend-windows/` | Windows 11 User32/DWM adapter (see `tessera-backend-windows/AGENTS.md`) |
| `tessera-backend-test-support/` | Dev-only backend contract suites and fakes (see `tessera-backend-test-support/AGENTS.md`) |
| `tessera-frame/` | Length-prefixed IPC frame codec (see `tessera-frame/AGENTS.md`) |
| `tessera-logfile/` | Size-rotated, owner-only log file teed with stderr (see `tessera-logfile/AGENTS.md`) |
| `tessera-config/` | YAML configuration persistence (see `tessera-config/AGENTS.md`) |
| `tessera-settings/` | Pure settings domain model (see `tessera-settings/AGENTS.md`) |
| `tessera-i18n/` | Fluent catalogs and locale negotiation (see `tessera-i18n/AGENTS.md`) |
| `tessera-ui/` | OS- and toolkit-neutral UI model (see `tessera-ui/AGENTS.md`) |
| `tessera-ui-tables/` | Per-system design value tables (see `tessera-ui-tables/AGENTS.md`) |
| `tessera-ui-test-support/` | Dev-only UI provider conformance suites (see `tessera-ui-test-support/AGENTS.md`) |
| `tessera-ui-platform-freedesktop/` | Linux tray, notifications and autostart (see `tessera-ui-platform-freedesktop/AGENTS.md`) |
| `tessera-ui-gtk/` | GTK 4 UI provider (see `tessera-ui-gtk/AGENTS.md`) |
| `tessera-ui-gtk-toolkit/` | GTK 4 toolkit shared by the GTK and libadwaita providers (see `tessera-ui-gtk-toolkit/AGENTS.md`) |
| `tessera-ui-adwaita/` | Runtime Libadwaita look (see `tessera-ui-adwaita/AGENTS.md`) |
| `tessera-ui-plugin-gtk/` | GTK/Libadwaita `cdylib` plugin (see `tessera-ui-plugin-gtk/AGENTS.md`) |
| `tessera-ui-iced/` | Experimental iced provider (see `tessera-ui-iced/AGENTS.md`) |
| `tessera-ui-plugin-iced/` | iced `cdylib` plugin (see `tessera-ui-plugin-iced/AGENTS.md`) |
| `tessera-ui-qt/` | Qt 6 / QML / Kirigami UI provider (see `tessera-ui-qt/AGENTS.md`) |
| `tessera-ui-plugin-qt/` | Qt `cdylib` plugin (see `tessera-ui-plugin-qt/AGENTS.md`) |
| `tessera-ui-macos/` | AppKit UI provider (see `tessera-ui-macos/AGENTS.md`) |
| `tessera-ui-platform-macos/` | macOS OS services shared by providers (see `tessera-ui-platform-macos/AGENTS.md`) |
| `tessera-ui-windows/` | WinUI 3 UI provider (see `tessera-ui-windows/AGENTS.md`) |
| `tessera-ui-platform-windows/` | Windows OS services shared by providers (see `tessera-ui-platform-windows/AGENTS.md`) |
| `tessera-control/` | Daemon control contract: requests, answers, views, peer check (see `tessera-control/AGENTS.md`) |
| `tessera-app/` | Composition root and `tessera` binary (see `tessera-app/AGENTS.md`) |
| `tessera-app-build-support/` | Build-time helpers of `tessera-app` (see `tessera-app-build-support/AGENTS.md`) |
| `tessera-app-test-support/` | Dev-only application test helpers (see `tessera-app-test-support/AGENTS.md`) |
| `tessera-ui-linux-test-support/` | Linux GTK test support shared by the GTK-family providers and the app (see `tessera-ui-linux-test-support/AGENTS.md`) |
| `tessera-pro/` | The Tessera Pro packages, under the Elastic License 2.0 (see `tessera-pro/AGENTS.md`) |

## For AI Agents

### Working In This Directory

- Read the crate's `AGENTS.md` before editing it; its "Must not" list is binding.
- Crate dependency direction is enforced by `cargo nextest run --locked -p tessera-backend --test dependency_rules`. Fix a forbidden edge at its root.
- A new crate gets a charter here, a row in the `../AGENTS.md` crate table, and a row in the table above.

### Testing Requirements

- Per crate: `cargo nextest run --locked -p <crate>`. Window-opening tests run only under `xvfb-run -a dbus-run-session -- cargo nextest run --locked …`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
