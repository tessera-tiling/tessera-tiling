# .github/workflows/packages/macos

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
macOS packaging: assembles and signs `Tessera.app`, writes the release `.zip` and `.dmg`, and verifies them. The `*.lproj` folders (`de`, `en`, `es`, `fr`, `it`, `ja`, `ko`, `pt-BR`, `ru`, `zh-Hans`) each hold an `InfoPlist.strings` and are skipped as locale data.

## Key Files
| File | Description |
|---|---|
| `package.sh` | Builds both slices, fuses them with `lipo`, bundles, packages and verifies; usage `package.sh [--install] [--bundle-only] [out-dir]` |
| `bundle-app.sh` | Assembles the release `Tessera.app` and signs it; `CODESIGN_IDENTITY` gives a Developer ID signature, `TESSERA_CODESIGN_IDENTITY` a local identity, neither gives ad-hoc with a grant-loss warning; `TESSERA_BUNDLE_ID` gives a non-shipped bundle its own id |
| `bundle-test-app.sh` | Wraps built binaries into a minimal universal `Tessera.app`, signed with `CODESIGN_IDENTITY` or `TESSERA_CODESIGN_IDENTITY` or else ad hoc, for Accessibility (TCC) tests |
| `bundle-common.sh` | Steps shared by the two bundle scripts; sourced, never run |
| `package-artifacts.sh` | Turns a built `.app` into `tessera-<version>-macos-universal.{zip,dmg}`; the `.zip` is reproducible with `SOURCE_DATE_EPOCH` |
| `verify-artifacts.sh` | Checks the `.zip` and `.dmg` hold a universal app with the release `Info.plist` and a valid signature |
| `check-adhoc-bundle.sh` | Checks that ad-hoc bundling stays warning-only |
| `generate-icns.sh` | Regenerates `AppIcon.icns` and `AppIcon.icns.sha256` from the SVGs; run on a Mac, commit both outputs |
| `Info.plist` | Release bundle plist; `CFBundleIdentifier` is `app.tesseratiling.Tessera` |
| `AppIcon.icns`, `AppIcon.icns.sha256` | Committed icon and its checksum |
| `archive-dsym.sh` | Zips the dSYM folders of both targets into `dist/` |
| `assemble-and-sign.sh` | Release step: `package.sh --bundle-only`, then checks the binary version |
| `import-certificate.sh` | Imports the Developer ID certificate into a temporary keychain |
| `notarize-app.sh` | Notarizes and staples `Tessera.app` |
| `notarize-dmg.sh` | Notarizes and staples the `.dmg` |
| `notarize.sh` | Shared by the two: sends a file once, asks Apple until the result is final, prints Apple's log when it refuses, staples the ticket |
| `reconcile-probe.sh` | Runs the live reconcile latency probe once; without `--agreed` it only says what a run does |
| `smoke-test-runner.sh` | Cargo target runner that runs a test binary as the signed `app.tesseratiling.Smoke` bundle |
| `write-build-record.sh` | Writes the macOS build record with the signing and notarization state |

## Subdirectories
| Directory | Purpose |
|---|---|
| `de.lproj/`, `en.lproj/`, `es.lproj/`, `fr.lproj/`, `it.lproj/`, `ja.lproj/`, `ko.lproj/`, `pt-BR.lproj/`, `ru.lproj/`, `zh-Hans.lproj/` | Localized `InfoPlist.strings` (data) |

## For AI Agents

### Working In This Directory
- Never change the shipped `CFBundleIdentifier`: TCC binds the Accessibility grant to the identifier plus the signature.
- Runs that need Accessibility use `TESSERA_BUNDLE_ID=app.tesseratiling.Smoke` with `TESSERA_CODESIGN_IDENTITY="Tessera Local Signing"` and `bundle-app.sh` or `bundle-test-app.sh`, as the repository rules require; never another bundle id or an ad-hoc bundle for those runs, and never run a granted test bundle from a terminal.
- Do not use private macOS APIs in packaging steps.

### Testing Requirements
On a Mac, `check-adhoc-bundle.sh <bin-dir>` checks that ad-hoc bundling stays warning-only.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
