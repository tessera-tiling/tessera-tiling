# crates/tessera-pro/licensing/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Offline licence verification. Pure: no I/O, no clock, no environment.

## Key Files
| File | Description |
|---|---|
| `lib.rs` | Re-exports `verify`, `License`, `LicenseError`, `TrustedKey`, `IdPolicy`, `TRUSTED`, and the lease and effective-time items of `lease.rs` and `time.rs`. |
| `key.rs` | Key parsing and Ed25519 verification, `LicenseError`, the embedded `TRUSTED` key list. |
| `lease.rs` | Seat lease verification (`verify_lease`, `Lease`, `LeaseError`, `SeatProof`, `secret_commitment`, the embedded `TRUSTED_LEASE_KEYS` list); the caller passes `now`. |
| `time.rs` | `effective_time`: pure monotonic clock floor over caller-supplied samples, `ClockError::Rollback`. |
| `display.rs` | Holder name sanitising (the name comes from a payment provider, so it is untrusted); `MAX_NAME_CHARS` is 64. |

## For AI Agents

### Working In This Directory
- No clock, file or `std::env` access.
- Never log or format a key or holder name; `Debug` of `License` omits the holder.
- `LicenseError` and `LeaseError` `Display` is a catalog message id (`error-license-*`, `error-lease-*`) without data.
- Never put a private key in code; never add the `test1` or a staging key to `TRUSTED` or `TRUSTED_LEASE_KEYS`.

### Testing Requirements
`cargo nextest run --locked -p tessera-license`.

### Common Patterns
`thiserror` enum for errors; modules are private and re-exported from `lib.rs`.

## Dependencies

### Internal
None.

### External
`base64`, `ed25519-dalek`, `serde`, `serde_json`, `sha2`, `thiserror`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
