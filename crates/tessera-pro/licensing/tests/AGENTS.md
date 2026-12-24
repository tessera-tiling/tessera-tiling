# crates/tessera-pro/licensing/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Integration tests of licence verification and holder-name sanitising. `Cargo.toml` sets no `autotests = false`, so each top-level file is its own test target.

## Key Files
| File | Description |
|---|---|
| `verify.rs` | `verify` outcomes, `LicenseError` variants, id policy, rotation, random input (uses `common`). |
| `trusted.rs` | The production `TRUSTED` list holds exactly `k2` (`IdPolicy::Any`), no `test1` key; the owner `k2` canary verifies up to `NoProEntitlement`; the shared vectors are refused. Never ignored. |
| `display.rs` | Holder-name sanitising through `verify` (uses `common`). |
| `vector.rs` | The three shared vectors from seed `[7; 32]`, kid `test1`; the issuer verifies the same texts. |
| `lease.rs` | Lease shared vector (seed `[7; 32]`, kid `test1`; the issuer signs the same text), every `LeaseError`, expiry and skew boundaries, domain separation. |
| `effective_time.rs` | Effective-time floor and rollback. |
| `smoke_staging_key.rs` | Tier 4, ignored: verifies the staging key against `s1`, both read from the files named by `TESSERA_STAGING_KEY_FILE` and `TESSERA_STAGING_PUBLIC_FILE`. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `common/` | Test signer and shared vectors. Never a production key |

## For AI Agents

### Working In This Directory
- Sign test keys only with the `test1` seed or another fixed test seed from `common`; never a production key.
- `common/`: Include with `mod common;` from a test file.

### Testing Requirements
`cargo nextest run --locked -p tessera-license`; one target with `--test <name>`. Staging: `--test smoke_staging_key --run-ignored only` with both variables set.

### Common Patterns
`mod common;` plus `use common::*;`.

## Dependencies

### Internal
`tessera-license`.

### External
`base64`, `serde_json`, `sha2`, `ed25519-dalek` (dev-dependency).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
