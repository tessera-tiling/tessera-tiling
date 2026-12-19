# crates/tessera-app/data

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Files the package ships next to the binary: desktop entries, AppStream metadata, the systemd user unit, the Windows manifest, the manpage and shell completions.

## Key Files
| File | Description |
|---|---|
| `app.tesseratiling.Tessera.desktop` | Desktop entry. |
| `app.tesseratiling.Tessera-autostart.desktop` | Autostart desktop entry. |
| `app.tesseratiling.Tessera.metainfo.xml` | AppStream metadata; `build.rs` asserts its first release version equals `CARGO_PKG_VERSION`. |
| `tessera.service` | systemd user unit; `tessera service install` rewrites its `ExecStart` line to the running executable. |
| `tessera.manifest` | Windows application manifest; `build.rs` requires the `windows-reactor-self-contained` marker and substitutes `@CARGO_PKG_VERSION@`. |
| `tessera.1` | Manpage generated from the CLI grammar plus the English wording in `build/cli_assets.rs` (option help and the COMMANDS, FILES and ENVIRONMENT sections). |

## Subdirectories
| Directory | Purpose |
|---|---|
| `completions/` | Generated Bash, Zsh and Fish completions (see `completions/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- `tessera.1` and `completions/` are generated from `src/cli.rs`; do not edit them by hand. Regenerate with `cargo run -p tessera-app --example generate_cli_assets`.
- Changing the release version in `app.tesseratiling.Tessera.metainfo.xml` and in Cargo must stay in step or `build.rs` fails.
- Keep the shape of the `ExecStart` line in `tessera.service`: the service command rewrites it.

### Testing Requirements
`cargo build -p tessera-app` (runs the `build.rs` checks); `cargo nextest run --locked -p tessera-app --test windows_and_platform` covers the service and autostart handling.

## Dependencies

### Internal
Read by `build.rs` and by `src/cli/service_cli.rs` (`shipped()`), and located through `src/paths.rs`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
