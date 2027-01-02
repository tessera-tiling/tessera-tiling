# tessera-logfile

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-17 · **Updated:** 2026-12-23

## Responsibility

`tessera-logfile` keeps the log of a Tessera process whose standard error nobody reads (a macOS app opened from the Finder, a login item, the layout worker). `LogTee` writes each `tracing` line to standard error and to a size-rotated, owner-only file the caller names. It is pure `std`: no path policy, no environment, no `tracing` dependency.

## Subdirectories

| Directory | Purpose |
|---|---|
| `src/` | `lib.rs`: `RotatingLog`, `LogTee` and their unit tests |

## Main files

| File | Responsibility |
|---|---|
| `Cargo.toml` | Manifest of the crate; it declares no dependency |

## Owns

- `src/lib.rs`: `LogTee` (public), `RotatingLog` (private), the rotation size and the number of kept files.
- **Invariants:** `#![forbid(unsafe_code)]`; `clippy::disallowed_methods` is denied outside tests. The file opens on the first line, so a process that logs nothing leaves no file.
- **Allowed dependencies:** none. No `tessera-*` crate.
- **Platform `cfg`:** `src/lib.rs` holds one `#[cfg(unix)]`: the owner-only file mode `0o600`, which belongs to the log writer; other systems keep the default permissions of the user's directory.

## Must not

- Depend on any `tessera-*` crate, choose where the log lives, or read the environment: the caller passes the path.
- Write when standard error is a terminal: the developer's shell already shows it.

## Used by

`tessera-app` (the daemon and GUI log) and the `tessera-layout-worker` sidecar of the official build.

## Testing

`cargo nextest run --locked -p tessera-logfile`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
