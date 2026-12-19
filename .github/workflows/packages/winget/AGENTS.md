# .github/workflows/packages/winget

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
winget manifest templates (version, installer, `en-US` default locale). The `@VERSION@` placeholder and checksums are replaced by the release workflow; the `.msi` is not Authenticode-signed.

## Key Files
| File | Description |
|---|---|
| `TesseraTiling.Tessera.yaml` | Version manifest |
| `TesseraTiling.Tessera.installer.yaml` | Installer manifest (WiX `.msi`) |
| `TesseraTiling.Tessera.locale.en-US.yaml` | Default-locale manifest |

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
