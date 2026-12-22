# crates/tessera-pro/tessera-worker/src/hardening

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
OS sandbox mechanisms the sidecar enters before it reads any request. `../hardening.rs` holds the shared `HardeningReport`, `HardeningError` and the per-OS `apply()`; this directory holds the mechanisms.

## Key Files
| File | Description |
|---|---|
| `landlock.rs` | Linux Landlock filesystem, network and scope ruleset (`#![forbid(unsafe_code)]`). |
| `seccomp.rs` | Linux seccomp-BPF deny-list (`#![forbid(unsafe_code)]`). |
| `x32_guard.rs` | x86_64 x32 ABI guard prepended to the seccomp deny-list. |
| `macos.rs` | macOS Seatbelt profile entered with `sandbox_init` (`(deny default)`, permanent). |

## For AI Agents

### Working In This Directory
- Platform `cfg` is allowed in `../hardening.rs` and `seccomp.rs` (charter); the other files are selected by the `mod` declarations in `../hardening.rs`.
- The worker needs zero filesystem and network access; do not add an allowance to make a test pass.
- A deny-listed syscall added here needs a matching probe in `tests/sandbox/process_sandbox/probes.rs`.

### Testing Requirements
`cargo nextest run --locked -p tessera-worker --test sandbox` (Linux: `process_sandbox`, `binary_hardening`; macOS: `macos`).

### Common Patterns
Each mechanism reports through `HardeningReport` fields and `HardeningError` variants; none returns `String`.

## Dependencies

### Internal
Parent `hardening.rs` only.

### External
`landlock`, `seccompiler`, `libc` (Linux); the macOS `sandbox_init` call is declared in an `unsafe extern "C"` block in `macos.rs`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
