# .github

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
GitHub configuration of the repository: CI and release workflows, composite actions, container image recipes, packaging recipes, pre-commit helper scripts, issue and pull request templates, and Dependabot and actionlint configuration. Nothing here is a Rust crate of the workspace.

## Key Files
| File | Description |
|---|---|
| `actionlint.yaml` | Declares `xcode-27` and `xcode-27-xlarge` as self-hosted runner labels until actionlint's built-in list knows them |
| `dependabot.yml` | Weekly Dependabot updates for `cargo`, `github-actions` and `docker` (the base images), with a 7-day cooldown and `chore(deps)` commit prefix |
| `PULL_REQUEST_TEMPLATE.md` | Pull request template |
| `FUNDING.yml` | Funding platforms |
| `ISSUE_TEMPLATE/bug_report.md` | Bug report template |
| `ISSUE_TEMPLATE/feature_request.md` | Feature request template |
| `ISSUE_TEMPLATE/config.yml` | Sets `blank_issues_enabled: false` |

## Subdirectories
| Directory | Purpose |
|---|---|
| `actions/` | Local composite actions used by workflows (see `actions/AGENTS.md`) |
| `ISSUE_TEMPLATE/` | Bug report and feature request forms, blank issues disabled |
| `scripts/` | Pre-commit wrappers, architecture lints, third-party license generator (see `scripts/AGENTS.md`) |
| `workflows/` | GitHub Actions workflows, CI container images and packaging recipes (see `workflows/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- Workflows name third-party actions by the moving tag of the latest major version (for example `actions/checkout@v7`), never by a commit SHA, so each run takes the latest release. An action without such a tag uses its default branch. Dependabot raises the major version.
- Workflows call the local actions as `./.github/actions/<name>` and mark them with `# zizmor: ignore[self-repository]`.
- Do not add tests for workflows, scripts or packaging; the repository's test rules exclude them.

### Testing Requirements
`.github/actionlint.yaml` configures actionlint, and the `lint` job in `workflows/release.yml` ("deny, typos, actionlint") runs it. Run `actionlint` from the repository root after editing a workflow.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
