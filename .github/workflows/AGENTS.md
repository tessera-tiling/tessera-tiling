# .github/workflows

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
GitHub Actions workflows, plus the CI container image recipes (`containers/`) and the packaging recipes and scripts (`packages/`) that the workflows run. The repository-root `packages` is a symlink to `.github/workflows/packages`.

## Key Files
| File | Description |
|---|---|
| `ci.yml` | CI on push to `main`, pull requests and manual dispatch; jobs `images`, `linux`, `macos`, `windows` and `lint` ("deny, typos, actionlint"). Each system job is a matrix of parts that start together: lint, slices of the tests, Qt, the Windows package |
| `release.yml` | Release on push to a release branch, or by manual dispatch with a `dry_run` input |
| `packages-linux.yml` | "Native package installs": builds and installs the native Linux packages on the pinned images |
| `mutation.yml` | Scheduled (weekly) and manual `cargo mutants` on the pure crates under nextest; the `ratchet` job compares missed mutants with `.cargo/mutants-missed.txt` |
| `pr-title.yml` | Checks the PR title is a Conventional Commit (squash merges make it the analyzed commit) |
| `dependabot-automerge.yml` | Auto-merge of Dependabot pull requests that meet the conditions in the file |

## Subdirectories
| Directory | Purpose |
|---|---|
| `containers/` | CI image recipes and provisioning scripts (see `containers/AGENTS.md`) |
| `packages/` | Packaging recipes per distribution and the packaging scripts (see `packages/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- Pin actions by commit SHA with a version comment. Keep `permissions` minimal (top-level `contents: read`, or `{}` where jobs declare their own).
- Base images are digest-pinned in the `FROM` lines of `containers/base-*/Containerfile`; the `images` job reads them from there so Dependabot updates them.
- The release workflow is `release.yml` here. It runs on every push to `beta`, `rc` and `main`; a release is promoted by merging in this order. The file also accepts `alpha`, which has no branch. It builds the entire workspace at one commit and runs the scripts under `packages/release/`, `packages/linux/`, `packages/macos/` and `packages/windows/`. Those scripts assume the checkout root as the working directory. semantic-release, configured only by the repository-root `.releaserc.json`, computes the version and publishes the tag, the release, its notes and the assets; there is no release script.
- Do not edit `CHANGELOG.md`; on each release semantic-release (`@semantic-release/changelog` and `@semantic-release/git`) prepends the notes and commits it as `chore(release): <version> [skip ci]`, and the tag points at that commit.

### Testing Requirements
Run `actionlint` from the repository root (configured by `.github/actionlint.yaml`; CI runs it in the `lint` job).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
