# .github/workflows

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
GitHub Actions workflows, plus the CI container image recipes (`containers/`) and the packaging recipes and scripts (`packages/`) that the workflows run.

## Key Files
| File | Description |
|---|---|
| `ci.yml` | The tests, a stage of `release.yml` (`workflow_call`); jobs `linux`, `macos` and `windows`, each a matrix of parts that start together: lint, slices of the tests, Qt |
| `release.yml` | "Checks and release", the one workflow of a pull request to `beta`, a push to `beta`, `rc` or `main`, and a start by hand (`dry_run`). Stages: quick checks; tests beside the builds of the release files; installation; `publish` |
| `installation.yml` | Installs the packages that the same run has built, on Debian, Fedora, Arch Linux and Windows; a stage of `release.yml` (`workflow_call`) |

## Subdirectories
| Directory | Purpose |
|---|---|
| `containers/` | CI image recipes and provisioning scripts (see `containers/AGENTS.md`) |
| `packages/` | Packaging recipes per distribution and the packaging scripts (see `packages/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- Name actions by the moving tag of the latest major version, never by a commit SHA. Keep `permissions` minimal (top-level `contents: read`, or `{}` where jobs declare their own).
- Keep builds on their native runners with pinned stable Rust. Produce one test archive per compatible target and input set; the slices download it and do not compile. Do not build Linux on macOS. Cache and linker comparisons use one changed variable and isolated targets; keep the existing defaults until measured.
- Base images are digest-pinned in the `FROM` lines of `containers/base-*/Containerfile`; the `images` job reads them from there so Dependabot updates them.
- The release workflow is `release.yml` here. It runs on every push to `beta`, `rc` and `main`; a release is promoted by merging in this order. It builds the entire workspace at one commit and runs the scripts under `packages/release/`, `packages/linux/`, `packages/macos/` and `packages/windows/`. Those scripts assume the checkout root as the working directory. semantic-release, configured only by the repository-root `.releaserc.json`, computes the version and publishes the tag, the release, its notes and the assets; there is no release script.
- `publish` needs the job `green`, and `green` needs every other job. A new job of `release.yml` goes into the `needs` of `green`, has no `if` of its own (a skipped job skips every job after it) and gets a concurrency group; `python3 .github/scripts/test_stages.py` checks this. The attestation of a release names the file `release.yml`, so `publish` stays in it.
- Do not edit `CHANGELOG.md`; on each release semantic-release (`@semantic-release/changelog` and `@semantic-release/git`) prepends the notes and commits it as `chore(release): <version> [skip ci]`, and the tag points at that commit.

### Testing Requirements
Run `actionlint` from the repository root (configured by `.github/actionlint.yaml`; CI runs it in the `lint` job).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
