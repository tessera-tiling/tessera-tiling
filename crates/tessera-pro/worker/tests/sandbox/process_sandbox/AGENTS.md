# crates/tessera-pro/tessera-worker/tests/sandbox/process_sandbox

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Submodules of `../process_sandbox.rs`: the body that runs in the isolated child process and the raw syscall probes.

## Key Files
| File | Description |
|---|---|
| `child.rs` | Child-only body: baseline before hardening (probes must not fail with `EPERM`), `apply()`, then denials, raw syscalls and real attacks. |
| `probes.rs` | The deny-listed syscalls probed raw as `(name, number, args)` (`Probe`), with the numbers libc does not export. |

## For AI Agents

### Working In This Directory
Keep the pre-hardening baseline so a probe cannot pass vacuously. Add a probe here when a syscall is added to `src/hardening/seccomp.rs`.

### Testing Requirements
`cargo nextest run --locked -p tessera-worker --test sandbox process_sandbox` (Linux).

### Common Patterns
Raw `libc::syscall` probes with per-architecture numbers.

## Dependencies

### Internal
`tessera_worker::hardening`.

### External
`libc`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
