# Pull request

<!-- Team pull request: no direct pushes to main. Conventional Commits in the title. -->

## Summary

<!-- Describe what changed and why. -->

- Task:
- Crates/modules touched:

## CI evidence

Paste the run link and confirm the full matrix passed on every distribution.

| Check | Debian/Ubuntu | Fedora | Arch |
|---|---|---|---|
| `cargo fmt --all --check` |  |  |  |
| `cargo check --workspace --all-targets` |  |  |  |
| `cargo clippy --workspace --all-targets -- -D warnings` |  |  |  |
| `cargo test --workspace --all-targets` |  |  |  |
| `cargo build --workspace --all-targets` |  |  |  |

Workflow run: <!-- https://github.com/<owner>/<repo>/actions/runs/<id> -->

## Live XFCE/X11 smoke evidence

Required for any PR that changes geometry, workspace, shortcut, output, or UI
behaviour. Run the live XFCE/X11 smoke by hand. CI never substitutes for it.

| Field | Value |
|---|---|
| Distribution and version | |
| XFCE / Xfwm4 version | |
| Session type | |
| Monitor topology | |
| Scenarios run (S1–S11) | |
| Result (`PASS`/`FAIL`/`BLOCKED` per scenario) | |
| Run record path/attachment | |

- [ ] Live smoke was run, or the PR states explicitly that it could not be run.
- [ ] Xfwm4 remained the only window manager and the session survived quitting
      Tessera.

## Safety and architecture checklist

- [ ] `tessera-core` gained no GTK/X11/YAML/transport dependency.
- [ ] Only `tessera-backend-x11` uses `x11rb`; no public crate depends on QuickJS (`rquickjs`).
- [ ] No unsupported operation reports success; failures are explicit and localized.
- [ ] No platform `cfg` and no read of the process environment was added outside
      `crates/tessera-app/src/platform*` and the adapter crates
      (the reviewer checks this in the diff; no test reads source code as text).
- [ ] Every new platform port has a capability answer, an explicit unsupported result, a
      fake and a contract test.
- [ ] Every new error is a `thiserror` type and no new function returns `Result<_, String>`
      (the reviewer checks this in the diff; no test reads source code as text).
- [ ] A new drawn control (owner-draw, `drawRect:`, `DrawingArea`, a QML root that is not a toolkit control) carries a `Native-Check` record in the commit body (`AGENTS.md`, *Before you write your own*).
- [ ] Geometry requests are reconciled with effective frames; no reflow loops.
- [ ] No second window manager, no independent per-output XFCE desktops, no Wayland
      claim.
- [ ] Every new user-facing string is routed through `tessera-i18n` in every
      shipped catalog, with a locale test.

## Release notes

- [ ] Conventional Commit type/scope reflect the user-visible change.
- [ ] `CHANGELOG.md` is not edited by hand (semantic-release generates it on release).
- [ ] Breaking changes are marked `!` in the commit and explained below.

<!-- Breaking change details, migration notes, follow-up tasks. -->
