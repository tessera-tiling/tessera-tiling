# crates/tessera-ui-linux-test-support/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Linux-only test support shared by the GTK-family providers and the app (`publish = false`).

## Key Files
| File | Description |
|---|---|
| `lib.rs` | Declares the modules. The crate is empty off Linux, and `adwaita` needs the `adwaita` feature. |
| `adwaita.rs` | Helpers for tests that use the libadwaita look (`adwaita_look`). |
| `freedesktop.rs` | `FakeServiceManager`, a `ServiceManager` double that records every command and does not touch the host. |
| `gtk.rs` | Root of the shared GTK test support; each test binary imports the part it needs. |
| `hud.rs` | `Harness` and the macro that declares the live HUD capture tests. |
| `reload_scenarios.rs` | What `tessera service reload` does to the preferences window, with the look as a parameter; `reload_scenarios/dialogs.rs` covers the rule editor and dialog lifetimes. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `adwaita/` | libadwaita guard, probe and suite expectations (see `adwaita/AGENTS.md`) |
| `gtk/` | Walkers, fakes, audits and assertions for GTK widgets (see `gtk/AGENTS.md`) |
| `hud/` | Live HUD capture scenarios (see `hud/AGENTS.md`) |
| `reload_scenarios/` | `dialogs.rs`, described above |

## For AI Agents
These are helpers, not a test target. Run the tests of the crate that imports them with `cargo nextest run --locked -p <crate>`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
