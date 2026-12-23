# Tessera KWin Wayland Integration

This directory holds `body.js`, the logic of the opt-in KWin script for Tessera Wayland integration. The script itself is rendered by `src/package.rs`: its wire constants and `metadata.json` come from `src/protocol.rs`, so `body.js` is not installable on its own.

## Invariants and Guarantees

1. **Opt-in Only**: Tessera never installs or enables KWin scripts automatically. The user explicitly controls installation, activation, and removal.
2. **Versioned Protocol**: Strict handshake verification and epoch binding.
3. **Closed Operation Set**: Only explicitly mapped commands (`move_resize_window`, `focus_window`, `set_window_state`, `activate_workspace`, `move_window_to_workspace`, `set_window_decoration`) are supported. Arbitrary JavaScript evaluation, shell execution, and filesystem operations are forbidden. `set_window_decoration` writes the documented `noBorder` property of a window and reads it back. It gives back only a border the script removed itself, and a window that draws its own title bar keeps its border, which the daemon reports as a refusal.
4. **Peer Authentication**: Communications occur exclusively over the current user's session D-Bus (`app.tesseratiling.Tessera.KWin`, object `/app/tesseratiling/Tessera/KWin`, interface `app.tesseratiling.Tessera.KWin1`). The script opens no listening socket and long-polls the daemon (`Hello`, `Poll`, `Push`). The bus stamps each message with the sender's unique name, which identifies the connection but never the executable: any process of the same user can own a well-known name. The daemon therefore opens a session only for the connection that owns `org.kde.KWin`, and only after its origin gate admits it. The production gate is `OwnerProcessOrigin`: the owner's `/proc/<pid>/exe` must be `/usr/bin/kwin_wayland`, root-owned and not group/other-writable, run by the daemon's own user; any other owner is refused with "caller not proven to be KWin" or a reason naming the executable, and the backend reports `KWinPeerUnverified`. This is a best-effort check, not executable attestation, because the pid comes from the bus and can be reused before `/proc` is read (TOCTOU), so the trust boundary stays the same user. If the daemon cannot read its own uid the gate falls back to `UnverifiableOrigin`, which admits nobody (fail-closed). The gate is a Rust API only, never a setting. Both gates are tested with a fake bus and `/proc`; the app wiring is tested with a stranger and with a non-KWin owner; `OwnerProcessOrigin` was also observed admitting a real headless `kwin_wayland` 6.8.2 (cap_sys_nice file capability) in a container; a full desktop session has not been tested.
5. **Threat Model and Service Authentication Limitation**: KWin scripts only have outbound `callDBus`, which reports no sender identity to the caller, and hold no shared secrets. The script connects to the session-bus service `app.tesseratiling.Tessera.KWin` without cryptographic challenge/response or session tokens. If the service name is unoccupied (such as before daemon startup or during downtime), another same-user process could squat the name and receive window inventory or trigger commands from the closed operation set. The daemon mitigates name squatting by holding the well-known bus name continuously and reporting squatting at startup. This limitation is accepted and documented as a threat model limitation of the KWin integration.
6. **Clean Uninstallation**: Disabling or removing the script leaves zero residual configuration files or changes in KWin or kwinrc.

---

## Manual Installation

1. Write the package (`metadata.json` and `contents/code/main.js`, rendered from `src/protocol.rs`) into the KWin script directory:
   ```bash
   cargo run -p tessera-backend-kwin --bin tessera-kwin-package -- ~/.local/share/kwin/scripts/tessera-kwin-wayland
   ```

2. Unload any previous copy with `dbus-send --session --print-reply --dest=org.kde.KWin /Scripting org.kde.kwin.Scripting.unloadScript string:tessera-kwin-wayland`. Enable the script using `kwriteconfig6`:
   ```bash
   kwriteconfig6 --file kwinrc --group Plugins --key tessera-kwin-waylandEnabled true
   ```

3. Reload KWin scripts:
   ```bash
   dbus-send --session --dest=org.kde.KWin --type=method_call /KWin org.kde.KWin.reconfigure
   ```

---

## Manual Uninstallation

1. Unload and disable the script:
   ```bash
   dbus-send --session --print-reply --dest=org.kde.KWin /Scripting org.kde.kwin.Scripting.unloadScript string:tessera-kwin-wayland
   kwriteconfig6 --file kwinrc --group Plugins --key tessera-kwin-waylandEnabled --delete
   dbus-send --session --dest=org.kde.KWin --type=method_call /KWin org.kde.KWin.reconfigure
   ```

2. Remove the script directory:
   ```bash
   rm -rf ~/.local/share/kwin/scripts/tessera-kwin-wayland
   ```

## License

The script is licensed under GPL-2.0-or-later (it runs inside KWin, a GPL program); see LICENSE. The core of Tessera is licensed under GPL-3.0-or-later, and the folder `crates/tessera-pro/` under the Elastic License 2.0.
