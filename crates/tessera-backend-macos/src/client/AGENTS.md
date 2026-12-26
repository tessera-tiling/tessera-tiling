# crates/tessera-backend-macos/src/client

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Implementations and helpers behind the `AxClient` trait declared in `../client.rs`: the real system client, the Carbon hotkey registration, the symbolic keyboard layout and the AX notification vocabulary.

## Key Files
| File | Description |
|---|---|
| `hotkey.rs` | Carbon `RegisterEventHotKey` registration |
| `keyboard.rs` | Symbolic keyboard layout |
| `model.rs` | Values the client reports: attributes, window kinds, states and snapshots, display snapshots, notifications |
| `notification.rs` | AX notification kinds the observer registers for, decided without AppKit |
| `system.rs` | `SystemAxClient`: real AX and CoreGraphics calls (`cfg(target_os = "macos")`); `system/attributes.rs`, `snapshot.rs` and `ax.rs` hold the attribute reads, the snapshot and the `AxClient` impl |

## Subdirectories
| Directory | Purpose |
|---|---|
| `system/` | `AXObserver` event producer and click-pick overlay (see `system/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- `AxClient` implementations are `Send + Sync`; AX calls from background threads need run-loop handling.
- `unsafe` is permitted here only in `system`, `hotkey` and `keyboard`.
- Keep protocol facts (such as AX notification names) in `notification.rs`-style modules so they test on Linux; policy belongs in `tessera-backend`.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-macos --test macos_behavior`

### Common Patterns
Mock-first tests through `MockAxClient`; real calls only behind the live bundle.

## Dependencies

### Internal
`tessera-backend`, `tessera-core`.

### External
`objc2-application-services`, `objc2-core-foundation`, `objc2-core-graphics`, `objc2-app-kit`, `objc2-foundation`, `block2`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
