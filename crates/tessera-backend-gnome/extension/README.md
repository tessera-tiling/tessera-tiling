# Tessera GNOME Shell Wayland Integration

This directory contains the opt-in GNOME Shell extension for Tessera Wayland integration.

The entry point `extension.js` wires the ES modules next to it, which GNOME Shell loads from the same directory: `policy.js` (the limits Rust generates), `transport.js` (the socket, peer admission and rate limits), `hotkeys.js`, `indicator.js`, `inspection.js` (the read operations) and `mutations.js` (move, resize, focus, workspace and window state, each answered at once with the Shell's own read, which the daemon then settles). `tessera gnome-extension install` writes all of them with `metadata.json`, and the drift check compares every one.

## Invariants and Guarantees

1. **Opt-in Only**: Tessera never installs or modifies GNOME Shell extensions automatically. The user explicitly controls installation, activation, and removal.
2. **Versioned Protocol**: Wire protocol version (`tessera_backend_gnome::protocol::PROTOCOL_VERSION`, mirrored by `PROTOCOL_VERSION` in `extension.js` and `protocol-version` in `metadata.json`; currently 9) with strict handshake verification and epoch binding. The daemon can also negotiate version 8 with the previous extension. Tiling continues with connector identity until the extension is updated and the user logs in again.
3. **Closed Operation Set**: Only explicitly mapped commands (`move_resize_window`, `focus_window`, `set_window_state`, `activate_workspace`, `register_hotkeys`, `unregister_hotkeys`) are supported. Global shortcuts are grabbed in the Shell process with `Meta.Display.grab_accelerator`; a chord the Shell already binds is reported back as a collision and never taken, and no GSettings key is written. Arbitrary JavaScript evaluation, shell execution, and filesystem operations are forbidden.
   **Pointer read.** `request_pointer` returns where the pointer is (`global.get_pointer()`), in the Shell's global coordinates: the space of the monitor geometry, so the daemon needs no translation. The extension announces `pointer_read` for it. If the Shell cannot give two integers, the extension refuses with `Pointer unavailable` and never sends a made-up point. An observer may not ask for it. Adding a read does not change the protocol version: an older extension does not announce `pointer_read`, so the daemon never offers the pointer facet.
4. **Peer Authentication**: Communications occur exclusively over a local Unix domain stream socket (`$XDG_RUNTIME_DIR/tessera-gnome.sock`) restricted to the current user's UID (`SO_PEERCRED`). On top of that the extension admits **exactly one controller at a time**: the handshake of the first peer is acknowledged with a random per-session token (128 bits read from `/dev/urandom`) that every later request must carry in a `token` field. A second peer that handshakes meanwhile is refused with `Controller already attached` and closed; a request with a missing or wrong token is refused with `Invalid session token` and executes nothing; when the controller's connection ends the slot is free again and the daemon redials under a new epoch and a new token.
   Before the slot is considered, the extension checks **which executable the peer runs**, like the KWin script's owner-process check: it takes the peer's pid from the socket credentials (`SO_PEERCRED`) and reads `/proc/<pid>/exe`. Only `/usr/bin/tessera`, `/usr/local/bin/tessera` and the absolute paths in `peers.json` are admitted. `peers.json` is a JSON array that sits next to `metadata.json`; `tessera gnome-extension install` writes it with `~/.local/bin/tessera` and `~/.cargo/bin/tessera` of the installing user, and the extension reads it once when it is enabled. A missing or unreadable file, or an entry that is not an absolute path, adds no executable. The extension reads no environment variable and no home directory; the gnome-wayland test container writes its host-built binaries to this file. Any other executable, a deleted one, an unreadable link or a missing pid is refused with `Peer is not the Tessera executable` and closed, and the slot stays free. The daemon reports either refusal of itself (`Controller already attached` or `Peer is not the Tessera executable`) as the integration being unavailable because the extension refused this process.
   **Read-only observer.** A peer whose handshake says `role: observer` is not the controller: it takes no slot and no token (its ack has no `session_token`), so it can read the Shell next to the attached daemon, and the daemon's slot is never refused because of it. The same executable check applies first and the connection counts towards the 8-connection bound. An observer may only send `request_snapshot_page`, `request_workspaces` and `request_inspection` (the same reads, titles included when it asks for them); any other operation (every window or workspace change, `register_hotkeys`, `unregister_hotkeys`, an unknown one) is refused with `Observer is read-only` and executes nothing, and an unknown `role` is refused with `Unknown role` and closed. Its ack lists only the read operations. The tests use it to read the Shell next to a running daemon.
5. **Clean Uninstallation**: Disabling or removing the extension leaves zero residual configuration files or changes in GNOME Shell or dconf.
6. **Bounded Output**: Frames to the daemon are written asynchronously through a per-connection queue capped at 1 MiB. A peer that stops reading is dropped; GNOME Shell's main loop never waits on it.
7. **Bounded Peers**: At most 8 concurrent connections are accepted (the oldest connection that has not handshaken makes room for a new one); a peer that does not handshake within 8 s, or a controller silent for 600 s, is dropped.
8. **Minimal Disclosure**: The extension sends window titles only when the daemon's request carries `include_titles: true` (snapshot and inspection); otherwise the `title` field is `null`. `wm_class`, ids, geometry and, in an inspection, pids are still sent to the controller.
9. **Panel indicator**: The extension draws Tessera's own panel indicator (the layout thumbnail at 30x19 and the menu with its shortcut hints, which an AppIndicator host draws at 16x14 and without hints). It renders the menu the daemon sends and holds no text or menu logic of its own: `indicator_publish` carries the already localized entries (kind `action`, `check`, `radio`, `separator`, `header` or `submenu`; label, state, shortcut text, raw 30x19 RGBA thumbnail), `indicator_remove` takes it away, and the extension reports the entry the user picked as the `indicator_activated` event (`publish_seq`, `id`); it executes nothing itself. At most 64 entries, 2 levels, 256 characters per text, one 30x19 RGBA image (2280 bytes) per icon or thumbnail, drawn with `St.ImageContent` and never decoded from an image file; a publication over a limit is refused and draws nothing. Only the controller can publish (an observer is refused), the icon ends with the controller's connection and with `disable()`, and `indicator_publish` is announced in `supported_operations` only when the Shell's panel modules loaded. It is an additive operation: the protocol version stays 4, so an older extension keeps serving window control and the daemon keeps the StatusNotifierItem tray (never both icons).
10. **Card without focus**: The card that names a layout has an application id of its own (`app.tesseratiling.Tessera.Card`). The extension turns a window with that id into a splash screen above the others before the Shell shows it, so it never gets the keyboard focus. The card is not listed in the window snapshot; only the inspection shows it.

## Residual same-user risk

The socket is private to the user (mode `0600` in `$XDG_RUNTIME_DIR`) and the peer's uid is checked, but any process that runs as the same user is as trusted as the daemon (it could also read the user's files or inject input through other means). The one-controller rule and the session token narrow what such a process can do; they do not remove it:

- A same-user process that connects and handshakes **while no daemon is attached** (before the daemon starts, or between a daemon exit and its redial) becomes the controller: it receives the token, can read the window inventory (ids, geometry, `wm_class`, and titles when it asks for them) and move, resize, focus, maximize, minimize or pin windows and grab global shortcuts that do not collide with the Shell's own. The daemon is then refused with `Controller already attached` and redials until the slot is free; the probe reports the integration as unavailable with that reason, so the takeover is visible, not silent.
- The executable check compares the path `/proc/<pid>/exe` points to, not the file's contents or signature. `~/.local/bin` and `~/.cargo/bin` are writable by the user, so a same-user process can place any binary there under the name `tessera`, or run a same-user `tessera` and take over its process (`ptrace`); whoever can write `peers.json` in the extension directory can widen the list. The check stops a foreign program from connecting as itself; it does not stop a process that already controls the user's account. The token proves the connection belongs to the handshake, not more: a process that can read the daemon's memory or open its file descriptors (same uid, `ptrace` allowed) can still take it.
- A hung (stopped, not exited) daemon keeps the slot until its connection ends or 600 s of silence drop it.
- The Rust client accepts any `0600` socket of its own uid at `tessera-gnome.sock` as the extension (it checks the uid and mode, not the executable); a same-user process that bound that path before the extension did could impersonate the extension.

---

## Manual Installation

1. Create the GNOME Shell extension directory:
   ```bash
   mkdir -p ~/.local/share/gnome-shell/extensions/tessera-integration@tesseratiling.app
   ```

2. Copy the extension files into place (the entry point imports the other `.js` modules from the same directory):
   ```bash
   cp metadata.json *.js ~/.local/share/gnome-shell/extensions/tessera-integration@tesseratiling.app/
   ```
   A manual copy has no `peers.json`, so only `/usr/bin/tessera` and `/usr/local/bin/tessera` are admitted; `tessera gnome-extension install` writes the file.

3. Enable the extension via `gnome-extensions`:
   ```bash
   gnome-extensions enable tessera-integration@tesseratiling.app
   ```

4. Verify status:
   ```bash
   gnome-extensions info tessera-integration@tesseratiling.app
   ```

---

## Manual Uninstallation

1. Disable the extension:
   ```bash
   gnome-extensions disable tessera-integration@tesseratiling.app
   ```

2. Remove the extension directory:
   ```bash
   rm -rf ~/.local/share/gnome-shell/extensions/tessera-integration@tesseratiling.app
   ```
3. Remove the extension from dconf disabled-extensions:
   ```bash
   python3 -c "
   import subprocess
   cmd = ['gsettings', 'get', 'org.gnome.shell', 'disabled-extensions']
   current = eval(subprocess.check_output(cmd).decode().strip())
   uuid = 'tessera-integration@tesseratiling.app'
   if uuid in current:
       current.remove(uuid)
       subprocess.run(['gsettings', 'set', 'org.gnome.shell', 'disabled-extensions', str(current)], check=True)
   "
   ```

4. Clean up socket (if still present):
   ```bash
   rm -f "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/tessera-gnome.sock"
   ```

---

## Lock screen

`metadata.json` declares no `session-modes`, so the extension runs in the default `user` mode only. The GNOME Shell extension documentation (gjs.guide, consulted 2026-11-09) says that an extension with only `user` is enabled when the session is unlocked and disabled when it locks ([Anatomy, session modes](https://gjs.guide/extensions/overview/anatomy.html#session-modes); the `user` and `unlock-dialog` modes themselves are described in [Session Modes](https://gjs.guide/extensions/topics/session-modes.html)). Expected, not yet observed in a real session: while the screen is locked Tessera has no window management (the integration reports itself unavailable and no operation is applied), and tiling resumes by itself after the unlock, when the daemon reconnects to the re-enabled extension (the same path as a disabled and re-enabled extension, which is the part proven in the container). Tessera does not declare `unlock-dialog`: running on the lock screen is reserved for extensions that need it and has no use for a tiling manager.

---

## Shell crash or restart

When only the extension is disabled and enabled again, the daemon suspends and reconnects by itself (observed in the gnome-wayland container: `gnome_reconnect`, `gnome_tessera_reconnect_live`). The same is expected, not observed, for an extension update and for a screen lock (no container test covers either). Losing the whole Shell is different on Wayland: the Shell is the Wayland compositor, so a `tessera` process loses its display connection. Observed in the gnome-wayland container (`gnome_shell_death_live`, `tessera --preferences` with its window open, Shell killed): GTK/GDK ended that process with status 1 and the message `Lost connection to Wayland compositor.`; other `tessera` modes were not tested. Start `tessera` again once the session is back; a new `tessera` then served the new Shell in that test. Expected, not observed: on a real GNOME Wayland session a Shell crash normally takes the user session down with it, so there would be nothing left to restart.

**This is the accepted limit.** When GNOME Shell dies, `tessera` exits with it; there is no supervisor and no in-process recovery of the Wayland connection. The session (or the user) starts `tessera` again with the new Shell.

## License

The extension is licensed under GPL-2.0-or-later (it runs inside GNOME Shell, a GPL program); see LICENSE. The core of Tessera is licensed under GPL-3.0-or-later, and the folder `crates/tessera-pro/` under the Elastic License 2.0.
