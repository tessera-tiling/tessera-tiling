# .github/workflows/packages/macos

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
macOS packaging: assembles and signs `Tessera.app`, writes the release `.zip` and `.dmg`, and verifies them. The `*.lproj` folders (`de`, `en`, `es`, `fr`, `it`, `ja`, `ko`, `pt-BR`, `ru`, `zh-Hans`) each hold an `InfoPlist.strings` and are skipped as locale data.

## Key Files
| File | Description |
|---|---|
| `package.sh` | Builds both slices, fuses them with `lipo`, bundles, packages and verifies; usage `package.sh [--install] [--bundle-only] [out-dir]` |
| `bundle-app.sh` | Assembles the release `Tessera.app` and signs it; `CODESIGN_IDENTITY` gives a Developer ID signature, `TESSERA_CODESIGN_IDENTITY` a local identity, neither gives ad-hoc with a grant-loss warning; `TESSERA_BUNDLE_ID` gives a non-shipped bundle its own id |
| `bundle-test-app.sh` | Wraps built binaries into a minimal ad-hoc-signed universal `Tessera.app` for Accessibility (TCC) tests |
| `bundle-common.sh` | Steps shared by the two bundle scripts; sourced, never run |
| `package-artifacts.sh` | Turns a built `.app` into `tessera-<version>-macos-universal.{zip,dmg}`; the `.zip` is reproducible with `SOURCE_DATE_EPOCH` |
| `verify-artifacts.sh` | Checks the `.zip` and `.dmg` hold a universal app with the release `Info.plist` and a valid signature |
| `check-adhoc-bundle.sh` | Checks that ad-hoc bundling stays warning-only |
| `generate-icns.sh` | Regenerates `AppIcon.icns` and `AppIcon.icns.sha256` from the SVGs; run on a Mac, commit both outputs |
| `Info.plist` | Release bundle plist; `CFBundleIdentifier` is `app.tesseratiling.Tessera` |
| `AppIcon.icns`, `AppIcon.icns.sha256` | Committed icon and its checksum |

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
None: the release-note sentences live in the repository-root `.releaserc.json`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
