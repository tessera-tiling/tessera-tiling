# .github/workflows/packages/release

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-24

## Purpose
Scripts that the release workflow runs as steps, and their tests.

## Key Files
| File | Description |
|---|---|
| `assert-binary-versions.sh` | Verifies release package licences and payloads on the read-only runner. Also checks the reported binary versions of the native Linux packages. |
| `base-images.sh` | Reads the `FROM` line of each `containers/base-*/Containerfile` into the step output |
| `check-release-text.mjs` | Renders `releaseBodyTemplate` after the dry run and stops the release before the tag when GitHub would refuse the text as too long |
| `check-test-doubles.sh` | Refuses an extracted package or an archive that holds the text of a test double of the gate; a new double adds its text there |
| `core-source.sh` | Builds the GPL core source archive from the committed tree and checks it |
| `fill-manifests.sh` | Fills the WinGet and Flathub manifests and verifies the licence metadata and WinGet installer digests. |
| `generate-aur.sh` | Writes and checks the official licence and hashes in the `tessera-tiling-bin` PKGBUILD and `.SRCINFO`. |
| `install-runtime-libs.sh` | Installs the libraries the packaged binary links against |
| `macos-text.py` | Puts the links and the signature of the macOS files on the page of a release that is already public |
| `notify-downstream.sh` | Sends a `tessera-release` dispatch to the named downstream repositories; skips without a token |
| `prepare-official-tree.sh` | Applies the official license to the tree and puts `cargo-short/` on the CI `PATH` |
| `remap-paths.sh` | Sets `RUSTFLAGS` that remove the workspace and Cargo home paths from binaries |
| `schema-asset.sh` | Copies the JSON schema of the configuration as a release asset |
| `sign-checksums.sh` | Signs `SHA256SUMS` with the release key; skips without a key |
| `verify-artifacts.sh` | Checks that each `BUILD-INFO.txt` has the release version and that every expected package file is present |
| `write-checksums.sh` | Writes the checksum manifest; renames `~` to `.` in asset names first |
| `test-one-tree.py` | Offline release contract tests; can also inspect a source archive |
| `test_write_checksums.py` | Tests the asset names that `write-checksums.sh` writes |
| `check-notices.sh` | Compares the notices in a package or archive with the checkout |

## Subdirectories
| Directory | Purpose |
|---|---|
| `cargo-short/` | The `cargo` wrapper of the official build (no AGENTS.md) |

## For AI Agents
- The `cargo-short/cargo` wrapper adds `--message-format=short` so that public logs print no source lines.
- Run the tests with `python3 .github/workflows/packages/release/test-one-tree.py` and `python3 .github/workflows/packages/release/test_write_checksums.py`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
