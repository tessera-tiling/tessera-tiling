# tessera-app-build-support

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Responsibility

Build-time helpers of `tessera-app` (`publish = false`): code its `build.rs` runs and its tests exercise. It exists so the build script and the tests share one source file instead of including each other's by `#[path]`.

## Main files

| File | Responsibility |
|---|---|
| `src/lib.rs` | Declares the modules |
| `src/cli_assets.rs` | `generated(command)` renders the Bash, Zsh and Fish completions and the man page as `(path relative to data/, bytes)`. `COMMAND_HELP` and `OPTION_HELP` hold the one English description of each command and general option, for the man page and the commands page of the wiki; `command_usages` reads the commands from the grammar |
| `src/winui_runtime.rs` | Stages the pinned self-contained Windows App Runtime beside the built `tessera.exe` and `tessera-gui.exe`; reads `runtime.lock` (`RUNTIME_LOCK_RELATIVE`, relative to the `tessera-app` manifest directory) |
| `src/windows_resources.rs` | `embed`: puts the icon, manifest and VERSIONINFO into the Windows executables of the calling package and stages the runtime |
| `Cargo.toml` | Package manifest; `publish = false` |

## Owns

- Allowed dependencies: `std`, `clap`, `clap_complete`, `clap_mangen` and `winresource`.

## Must not

- Depend on any `tessera-*` crate or be a normal dependency of a runtime crate: only the `[build-dependencies]` of `tessera-app` and `tessera-official`, and the `[dev-dependencies]` of `tessera-app`.
- Read paths other than those the caller passes in or the build environment names (`OUT_DIR`, `CARGO_TARGET_DIR`, `RUNTIME_NUPKG`, `RUNTIME_CACHE`).

## Subdirectories
| Directory | Purpose |
|---|---|
| `src/` | The build helpers (see `src/AGENTS.md`) |

## Testing

`cargo nextest run --locked -p tessera-app --test windows_and_platform` (the `winui_runtime_stage` module) and `cargo nextest run --locked -p tessera-app --test cli` (the `wiki_reference` module: every command and general option has a description).
