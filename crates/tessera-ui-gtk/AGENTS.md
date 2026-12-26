# tessera-ui-gtk

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Responsibility

This crate is the plain GTK 4 provider of `tessera-ui`: `GtkProvider` registers the provider id, probes for a display and opens the application over the plain look. Everything drawn with GTK (preferences window, HUD, peers, runtime, `GtkLook`, `PlainLook`) lives in `tessera-ui-gtk-toolkit`; this crate decides only which provider serves.

This crate must obey `tessera-ui`: it must decide nothing and hold no rule of its own (root `AGENTS.md`, "The neutral crates decide, the adapters obey"). A rule that it still holds is a known deviation, never a model for new code.

## Key Files
| File | Description |
|---|---|
| `src/lib.rs` | Crate root; declares `provider` and re-exports `GtkProvider`. |
| `src/provider.rs` | `GtkProvider` (`UiProviderFactory`): id, platforms, priority, probe, runtime version and the application it opens. |

## Owns

- `Cargo.toml`: manifest; every dependency is scoped to Linux.
- `src/lib.rs`: crate root; declares `provider` and re-exports `GtkProvider`.
- `src/provider.rs`: `GtkProvider` (`UiProviderFactory`): provider id, probe and the application it opens. The runtime, profile, peers, preferences, HUD and platform roles of this provider live in `tessera-ui-gtk-toolkit`, which the module-organization gate reads together with this crate.
- `tests/provider_probe.rs`: the probe and the runtime version never initialize GTK.
- `tests/provider_core_values.rs`: the provider repeats no value the core decides; the shared core-value harness of `tessera-ui-test-support` against live `GtkFactory` peers with the `GnomeHig` table.
- `tests/window_contract.rs`: the window contract; the plain-look Preferences window obeys the core `WindowController` as the reference host does, and a window that restates a core value fails it.

Both conformance targets live here because each provider owns its own conformance (`dependency_rules` requires a `provider_core_values` target in every provider crate); they use the shared GTK test support `tessera_ui_linux_test_support::gtk`.

## Subdirectories

| Directory | Purpose |
|---|---|
| `src/` | Source of the plain GTK 4 provider |
| `tests/` | Probe and conformance tests (see `tests/AGENTS.md`) |

## Must not

- Compile off Linux (`#![cfg(target_os = "linux")]`) or use `unsafe` (`#![forbid(unsafe_code)]`).
- Depend on `tessera-ui-adwaita` or any other provider (even in `dev-dependencies`): `cargo nextest run --locked -p tessera-backend --test dependency_rules` refuses it.
- Hold widgets, looks, peers or window behaviour: they go in `tessera-ui-gtk-toolkit`.

## Where new code goes

- Provider id, probe, priority and the application the provider opens: here.
- GTK widgets, looks, peers, the HUD and the runtime: `tessera-ui-gtk-toolkit`.
- Libadwaita: `tessera-ui-adwaita`.
- `src/`: Widgets, looks, peers and window behaviour belong in `tessera-ui-gtk-toolkit`, not here. No `unsafe`. Obey the crate charter (`AGENTS.md`).

## Allowed dependencies

- Target Linux (`cfg(target_os = "linux")`): `gtk4`, `tessera-ui`, `tessera-ui-platform-freedesktop`, `tessera-ui-gtk-toolkit`.
- Dev (Linux): `tessera-ui-linux-test-support`, `tessera-ui-test-support`, `tessera-ui-tables`, `tessera-i18n` (what the conformance targets and the shared GTK test support name).

## Testing & Focal Command

- Focal command: `cargo nextest run --locked -p tessera-ui-gtk --test provider_probe`
- Conformance (live, private X server and session bus): `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-gtk --test provider_core_values --test window_contract --run-ignored only`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
