# crates/tessera-ui-adwaita/src/platform

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
The only part of the crate that reaches native code: the run-time loader of `libadwaita-1.so.0`, the ABI contract it must satisfy, and the system colour scheme under XFCE.

## Key Files
| File | Description |
|---|---|
| `color_scheme.rs` | `ColorSchemeSource`, `SystemSource`, `local_from`: light/dark from the portal or, failing that, the GTK theme, read before `adw_init` replaces it. |
| `appearance.rs` | `AdwSystemAppearance`: the accent of `AdwStyleManager` (libadwaita 1.6 and later) over the GTK theme accent and settings. |
| `loader.rs` | `LibraryLoader`, `SystemLoader`, `LoadError`, `VersionError`: finds libadwaita functions by name at run time. |
| `tests.rs` | Probe tests: missing library, contract, minimum version, path override. |
| `requirements.rs` | `ADW_CONTRACT` (required GTypes, properties, signals, C symbols), `MINIMUM_VERSION`, `MissingName`; checked before `adw_init`. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `loader/` | `dlopen` wrapper, search plan and file trust (see `loader/AGENTS.md`) |

## For AI Agents

### Working In This Directory
Do not link libadwaita at compile time and never panic when it is absent or older than 1.5. A new libadwaita name used anywhere in the crate must be added to `ADW_CONTRACT` so the probe refuses a library that lacks it. The process privilege is received from `tessera-app`; do not probe it here.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-adwaita --lib platform::`; portal case: `cargo nextest run --locked -p tessera-ui-adwaita --test theme --run-ignored only portal_color_scheme::` (live session).

## Dependencies

### Internal
`tessera-ui` (`ColorScheme`, `classify_color_scheme`, `PORTAL_TIMEOUT_MS`).

### External
`gtk4`, `glib`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
