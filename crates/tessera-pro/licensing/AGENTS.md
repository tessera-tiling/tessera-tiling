# tessera-license

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Responsibility

**Mission:** Offline verification of licence keys: Ed25519 signature against a trust list selected by key id, the per-key id policy, the `pro` entitlement and a safe holder name.

It does no I/O, reads no clock and no environment, and makes no network request. It is not responsible for storing the pasted key, for showing it, or for issuing keys.

## Main files

Paths are relative to `crates/tessera-pro/licensing/`.

| File | Responsibility |
|---|---|
| `src/lib.rs` | Crate root and public exports. |
| `Cargo.toml` | Manifest of the `tessera-license` crate; its licence is `Elastic-2.0`, not the workspace licence. |
| `src/key.rs` | `verify`, `License`, `LicenseError`, `TrustedKey`, `IdPolicy` and the embedded `TRUSTED` list. |
| `src/lease.rs` | `verify_lease`, `Lease`, `LeaseError`, `SeatProof`, `secret_commitment` and the embedded `TRUSTED_LEASE_KEYS` list. |
| `src/time.rs` | `effective_time`, `TimeSample`, `EffectiveTime`, `ClockError`. |
| `src/display.rs` | Sanitising of the holder name (control, bidirectional and invisible characters, joiners kept, 64-code-point cut). |
| `tests/` | Verification, id policy, seat lease, effective time, trust list, display, shared vector and staging tests. |

## Subdirectories

| Directory | Purpose |
|---|---|
| `src/` | Key verification and holder-name sanitising (see `src/AGENTS.md`) |
| `tests/` | Verification, trust list, display, vector and staging tests (see `tests/AGENTS.md`) |

## Owns

- Key text format `tessera.<payload>.<signature>` (base64url, signature over the exact payload segment text) and its size caps (2048-byte key, 1024-byte payload).
- Strict Ed25519 verification, payload version 2 (no `exp`, no `email`; `name` required, may be empty), the id policy and the `pro` entitlement.
- Seat lease text `tessera-lease.<payload>.<signature>` (signature over `tessera-lease-v1:` plus the payload segment, 1024-byte cap, at most 30 days, 300 s future skew, expired when `now >= exp`) bound to licence, installation, generation and the SHA-256 seat-secret commitment.
- The pure effective-time rule: the caller supplies wall, persisted floor, monotonic elapsed and issuer time; no clock is read here.
- The embedded `TRUSTED` list. It holds production keys only; test (`test1`) and staging (`s1`) keys never enter it.

## Must not

- Read a file, the clock or `std::env`, or name `std::fs`, `std::net`, `std::env`, `std::process`, `std::time` or `tokio` (`tessera-backend` test `dependency_rules`).
- Log or format a key or a holder name. `Debug` of `License` omits the holder.
- Depend on any other `tessera-*` crate, a UI toolkit or a platform API, or hold a platform `cfg`.
- Use a production private key; tests use the published `test1` seed `[7; 32]`.

## Error model

`LicenseError`, `LeaseError` and `ClockError` are `thiserror` enums. `Display` is the catalog message id (`error-license-*`, `error-lease-*`) and carries no data; the composition root maps it to localized text.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
