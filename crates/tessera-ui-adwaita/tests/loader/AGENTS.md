# crates/tessera-ui-adwaita/tests/loader

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Run-time loading of `libadwaita-1.so.0`: absent library, untrusted file, soname resolution of an elevated process.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Target root; includes `../support/loader.rs`. |
| `absent_library.rs` | Absent library gives a typed reason. |
| `library_probe.rs` | Probe of the loaded library. |
| `trust.rs` | Library file-trust checks. |
| `elevated_soname.rs` | Own target `elevated_soname`: re-executes itself as a child selected by `--exact`, so it must keep its test name. |

## For AI Agents

### Working In This Directory
Test target `loader`: `main.rs` `mod`s each file and includes `../support/loader.rs`. Add a new test as a file plus a `mod` line in `main.rs`. `elevated_soname.rs` is its own `[[test]]` target; do not turn it into a `mod`.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-adwaita --test loader` lists them; Live-session tests are `#[ignore]`d and need a private X server and session bus: `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-adwaita --test loader --run-ignored only --test-threads 1`.

## Dependencies

### Internal
`tessera-ui-linux-test-support` (`adwaita`), `tessera-ui`, `tessera-ui-gtk`.

### External
`tempfile`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
