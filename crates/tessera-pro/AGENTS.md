# Tessera Pro

**Parent context:** `../AGENTS.md`

This folder is not a package. It holds the seven packages of Tessera Pro side by side, and what belongs to all of them.

The source is under the Elastic License 2.0 (`LICENSE`, the official text: never change a character); the official packages ship `EULA.txt`. Each manifest says `license = "Elastic-2.0"`, and each source file starts with that SPDX line.

| Path | Package or purpose |
|---|---|
| `features/` | `tessera-pro`: the extension that adds the Pro functions to the core |
| `licensing/` | `tessera-license`: reads and checks licence keys. Not named `license`, because macOS and Windows cannot tell that from `LICENSE` |
| `mcp/` | `tessera-mcp`: the server for AI agents |
| `protocol/` | `tessera-protocol`: the messages between Tessera and the layout worker |
| `worker/` | `tessera-worker`: the separate program that runs layout scripts |
| `official/` | `tessera-official`: the programs of the official build |
| `preview/` | `tessera-pro-preview`: previews of the Pro pages for the parity gate |
| `README.md` | Copyright notice, and which licence covers the source, the core and the official programs |
| `LICENSE` | The licence of the source in this folder: Elastic License 2.0 |
| `EULA.txt` | The agreement for the official programs |
| `packaging.env` | Which packages, programs and licence the recipes use for the official build |

- A new package needs its own folder here, a line in `members` of the root `Cargo.toml`, and `publish = false`.
- All packages share the root lock. No core package may depend on a package of this folder.
