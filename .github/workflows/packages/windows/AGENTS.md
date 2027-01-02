# .github/workflows/packages/windows

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Windows packaging: builds `tessera.exe` (console CLI), `tessera-gui.exe` (GUI subsystem) and, in the official build, the layout worker, then writes `tessera-<version>-windows-<arch>.{zip,msi}`, shipping the pinned Windows App Runtime (WinUI 3) next to the executable.

## Key Files
| File | Description |
|---|---|
| `package.sh` | Build and package in one idempotent step (Git Bash; `WITH_MSI=0` skips the `.msi`; the packaging half also runs on macOS and Linux against prebuilt executables via `BIN_DIR`) |
| `runtime.lock` | Pinned Windows App Runtime package, version, `sha256` of the nupkg and license, and the files copied beside the executable |
| `tessera.wxs` | WiX v4 source for the `.msi`; lists the same runtime files as `runtime.lock` |
| `verify-pe-resources.ps1` | Checks the PE version resources of an executable against an expected version (`-SelfTest` available) |
| `installer-dialog.bmp`, `installer-banner.bmp` | The Tessera logo on the first page (493x312) and on the top strip (493x58) of the `.msi` |
| `test_package.py` | Python test that the `.zip` holds every locked file and is reproducible, that a pin mismatch is refused, that the core build (no `crates/tessera-pro/packaging.env`) ships the GPL licence and no worker while the official build ships its licence, notices and the worker, and that `.wxs` matches `runtime.lock` |
| `install-wix.sh` | Release step: installs the pinned WiX tool and its UI extension |

## For AI Agents

### Working In This Directory
- A change to the runtime file list must be made in both `runtime.lock` and `tessera.wxs`.
- The pinned hashes are verified on download; update them together with the version.

### Testing Requirements
`python3 .github/workflows/packages/windows/test_package.py`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
