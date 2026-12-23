---
name: tessera-layout-authoring
description: Write, install and debug a custom JavaScript layout for Tessera's sandboxed QuickJS layout worker, and see its effect through the Tessera MCP read tools.
license: LicenseRef-Tessera-EULA
---

# Tessera layout authoring

A custom layout is a `.js` file that decides where each tiled window goes. Tessera runs it in a separate sandboxed worker process. Read `references/worker-contract.md` for the exact contract before writing code.

## Workflow

1. Write `~/.config/tessera/layouts/<name>.js` on Linux (or `$XDG_CONFIG_HOME/tessera/layouts/<name>.js`), `~/Library/Application Support/Tessera/layouts/<name>.js` on macOS, `%APPDATA%\Tessera\layouts\<name>.js` on Windows. Only regular `.js` files directly in that directory are discovered.
2. The daemon discovers the file at startup and when the layouts are refreshed. Ask the user to restart it (or send `SIGHUP`) after you add one; you cannot change the configuration through the MCP tools.
3. Read `custom_layouts` in `get_capabilities` to confirm the key (the filename without `.js`) is on offer.
4. Select it with `select_custom_layout`. `select_layout` and `cycle_layout` only know the built-in layout keys.
5. Inspect the result with `list_windows` and compare each `frame` with what the script should have produced. Use `get_tiling_state` to confirm the active layout key.

Tool: `list_windows`, `get_tiling_state`, `get_capabilities`, `select_custom_layout`, `get_reconciliation`

## Sandbox limits (they are not negotiable)

The worker has no filesystem, process, network or module loader. It runs with a 32 MiB heap, a 1 MiB stack and a wall-clock deadline per request; the script source may be at most 1 MiB. `console.log` is a no-op. A script that exceeds its deadline or fills the heap is discarded and reloaded on the next request. Tessera gives each evaluation 250 ms and reports a miss; it does not silently swap in a native layout.

## Debugging

- The worker reports a typed error with one of these codes: `invalid_request`, `protocol_version`, `js_exception`, `invalid_geometry`, `deadline_exceeded`, `unsupported_operation`, `internal`, `sandbox_unavailable`. Ask the user for the message Tessera showed; do not guess which one it was.
- `sandbox_unavailable` means the worker could not confine itself with the operating system's sandbox (Landlock and seccomp-BPF on Linux, the Seatbelt profile on macOS). It then refuses every request without running the script (fail-closed, and it never falls back to an unconfined run), so the script is not at fault and editing it will not help. Tell the user the OS sandbox is unavailable.
- `invalid_geometry` means `getFrameAssignments` returned something that is not an object keyed by known window ids, or a frame that is not finite, positive and in scope. Return only ids you were given.
- `js_exception` means the script threw or could not load: `layout()` must be a global function returning an object.
- Use whole pixels. Compute with integers and let the last window absorb the rounding remainder, as the bundled two-column fixture does.
- Keep `getFrameAssignments` free of anything that depends on time or randomness; it is called again on every retile.
