# crates/tessera-pro/worker/tests/sandbox

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Test target `sandbox`: the OS sandbox around the sidecar and the environment it receives. Modules are gated by the platform that can run them.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Declares the modules and holds the shared `evaluate` request JSON; each item carries the gate of the modules that use it. |
| `process_sandbox.rs` | Linux process hardening: Landlock filesystem and network denial, deny-listed syscalls; runs the body in a child process. |
| `binary_hardening.rs` | The real binary: no script is evaluated unless the sandbox is established; confinement proven via `/proc/<pid>/status` (Linux, `sidecar`). |
| `macos.rs` | macOS Seatbelt sandbox against the real binary and a confined child. |
| `environment.rs` | Declares `environment/`: the sidecar never inherits the daemon's environment. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `environment/` | Submodules of `environment.rs` proving the sidecar never inherits the daemon's environment |
| `process_sandbox/` | Submodules of `process_sandbox.rs`: the body that runs in the isolated child process and the raw syscall probes |

## For AI Agents

### Working In This Directory
- Platform `cfg` here is a test gate. A probe never relaxes a sandbox rule to pass; fix the rule in `src/hardening/`.
- `environment/`: Tests set environment on the child they spawn only; never mutate this process's environment.
- `process_sandbox/`: Keep the pre-hardening baseline so a probe cannot pass vacuously. Add a probe here when a syscall is added to `src/hardening/seccomp.rs`.

### Testing Requirements
`cargo nextest run --locked -p tessera-worker --test sandbox`. Linux and macOS cases only run on their OS.

### Common Patterns
A parent test re-executes this test binary as a child, applies `hardening::apply` there and checks from inside.

## Dependencies

### Internal
`tessera_worker` (`hardening`, `worker_command`), `tessera-protocol`.

### External
`libc`, `tempfile`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
