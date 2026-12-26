# .github/scripts

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Helper scripts for pre-commit hooks, architecture-boundary lints and third-party license generation. The scoped hook scripts are referenced from `.pre-commit-config.yaml` at the repository root.

## Key Files
| File | Description |
|---|---|
| `pre-commit-clippy-scoped.sh` | Runs `cargo clippy -- -D warnings` only for crates with staged changes (`crates/<name>/...` maps to `-p <name>`); a staged root `Cargo.toml` or `Cargo.lock` runs the full workspace |
| `pre-commit-test-scoped.sh` | Runs `cargo nextest run --profile tier3` for the staged crates, or the whole workspace when `Cargo.toml` or `Cargo.lock` is staged |
| `tessera_lints.py` | Architecture lints over `crates/`: R1 no `Result<_, String>` in production `src`, R2 platform `cfg` allowlist, R3 environment reads only through the `tessera-app` platform seam or a toolkit's own variables |
| `commit-subjects.sh` | Fails when the subject of a new commit is no Conventional Commit; `commit-subjects.sh origin/beta` before a merge into `beta` |
| `test_stages.py` | Checks the stages of `release.yml`: `publish` needs every other job, no job before it can be skipped, a newer push cancels every job but `publish`, only `publish` writes |
| `spdx-headers.py` | Adds the missing SPDX licence line to the tracked `.rs`, `.qml`, `.js`, `.py`, `.sh`, `.ps1`, `.cjs` and `.swift` files (GPL-2.0-or-later in the GNOME extension and KWin script, Elastic-2.0 in `crates/tessera-pro/`, GPL-3.0-or-later elsewhere; skips the vendored Windows bindings), or lists them with `--check`; also fails on a header of the wrong side of `crates/tessera-pro/` and on a changed text of the Elastic License there |
| `third-party-licenses.sh` | Regenerates `THIRD_PARTY_LICENSES.txt` with the pinned `cargo-about` (0.9.3), or verifies it with `--check` |
| `check-rustfmt.ps1` | Runs `cargo fmt --check` one workspace package at a time, which limits the file list given to `rustfmt` on Windows; used by CI and the mise format check |
| `core-only.sh` | Copies the tree without `crates/tessera-pro/` into a new directory, then builds, tests and runs `cargo deny` there; `--metadata-only` stops after the manifest and lock checks |
| `lint-own-main.py` | Lists the integration programs that `--all-targets` leaves out, or runs Clippy on them |
| `test-core-only.sh` | Self-test of `core-only.sh` on a tiny workspace |

## For AI Agents

### Working In This Directory
- `tessera_lints.py` encodes the repository rules from the root `AGENTS.md`. Its exception tables (`R1_BASELINE_EXEMPT`, `R2_RECORDED_EXCEPTIONS`, `R3_TOOLKIT_OWN_ENV`) must match the crate charters; an R2 exception needs its reason recorded in the crate's `AGENTS.md`.
- The scoped scripts read the package name from the `Cargo.toml` of the crate, also below `crates/tessera-pro/`.

### Testing Requirements
`python3 .github/scripts/tessera_lints.py` prints `checked R1/R2/R3: N violations`. `.github/scripts/third-party-licenses.sh --check` verifies the license file.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
