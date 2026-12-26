// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (c) 2026 Tessera contributors. This file is licensed under the GNU General Public
// License, version 2 or (at your option) any later version; see LICENSE in this directory.
/**
 * Tessera GNOME Shell Wayland Integration Extension
 *
 * Architecture and security properties:
 * - Versioned protocol: Handshake verifies protocol_version == PROTOCOL_VERSION.
 * - Single controller: exactly one peer is the controller at a time. Its handshake is acknowledged with a random per-session token (read from /dev/urandom) and every later request must carry that token; a second peer that handshakes meanwhile is refused with "Controller already attached" and closed, a request with a missing or wrong token is refused, and the slot is free again when the controller's connection ends. A same-user process that handshakes while no controller is attached still becomes the controller (same-user trust remains the limit). A hello with role 'observer' is a read-only connection outside the slot and the token: it may only read snapshot, workspaces and inspection; anything else is refused ('Observer is read-only').
 * - Minimal disclosure: window titles are sent only when the request carries include_titles = true.
 * - Closed operation set: strictly dispatches known commands (move_resize, focus, state, workspaces).
 * - Zero dynamic evaluation: no eval, Function constructor, or arbitrary shell execution.
 * - Local Unix domain socket bound to the user runtime directory ($XDG_RUNTIME_DIR/tessera-gnome.sock).
 * - Peer authentication: verifies connecting peer UID matches process UID. Any process of the same user passes it (same-user trust); the limits below only keep such a peer from starving the daemon or loading the Shell.
 * - Bounded output: frames go out asynchronously through a per-connection queue capped at MAX_QUEUED_BYTES; a peer that stops reading is dropped, the Shell main loop never waits on it.
 * - Bounded peers: a peer that has not handshaken HANDSHAKE_DEADLINE_S after accept, or has sent nothing for IDLE_DEADLINE_S, is dropped; at MAX_CONNECTIONS the oldest peer that has not handshaken makes room for a new one (only the controller can be handshaken, so a squatter that never handshakes cannot keep the daemon out); a peer sending more than RATE_PER_SECOND requests (burst RATE_BURST) or more than BYTES_PER_SECOND bytes (burst BYTES_BURST) is dropped before its frame is parsed. A same-user controller that keeps talking within those limits keeps the slot until its connection ends or it is silent for IDLE_DEADLINE_S.
 * - Invariant: Zero modification to compositor configuration files. Clean teardown on disable().
 *
 * This is the entry point GNOME Shell loads; it owns the sessions (handshake, token, epoch, controller slot), routes each
 * request to the module that serves it and sends the events. The modules sit next to it and are installed with it:
 * policy.js (the policy Rust owns), transport.js (socket, peers, framing, limits), inspection.js (reads), mutations.js
 * (window and workspace changes), hotkeys.js (global shortcuts), indicator.js (panel indicator).
 */

import Gio from 'gi://Gio';
import Meta from 'gi://Meta';

import { HotkeyGrabs } from './hotkeys.js';
import { PanelIndicator } from './indicator.js';
import { Inspection, isManaged, isPinned, windowState } from './inspection.js';
import { Mutations } from './mutations.js';
import { POLICY } from './policy.js';
import { Transport } from './transport.js';

// A grab op is a bit set (Mutter 51: MOVING 1, KEYBOARD_MOVING 257, MOVING_UNCONSTRAINED 1025; every
// resize carries a direction bit from 4096 up or the keyboard-resize bit 512), so a move is tested
// by its bits and not by equality with three named values.
const RESIZE_DIRECTIONS = 0xf000;
const RESIZE_BITS = RESIZE_DIRECTIONS | 0x200;
function isPointerResize(op) {
    // Keyboard grabs have bit 0x100 even after a direction has been chosen.
    return Number.isInteger(op) && (op & RESIZE_DIRECTIONS) !== 0 && (op & 0x300) === 0;
}
function isMove(op) {
    return Number.isInteger(op) && (op & Meta.GrabOp.MOVING) !== 0 && (op & RESIZE_BITS) === 0;
}

const PROTOCOL_VERSION = POLICY.protocol_version;
const EXTENSION_UUID = POLICY.extension_uuid;
const REASON_CONTROLLER_BUSY = POLICY.reasons.controller_busy;
const REASON_INVALID_TOKEN = POLICY.reasons.invalid_token;
const REASON_OBSERVER_READ_ONLY = POLICY.reasons.observer_read_only;
const REASON_UNKNOWN_ROLE = POLICY.reasons.unknown_role;
const REASON_STALE_EPOCH = POLICY.reasons.stale_epoch;
const REASON_FOREIGN_PEER = POLICY.reasons.foreign_peer;
// What an observer connection may ask: the reads of the inventory, the workspaces and the window
// metadata. Every mutating operation and every hotkey operation is refused.
const OBSERVER_OPERATIONS = new Set(POLICY.operations.observer_commands);
const OBSERVER_SUPPORTED_OPERATIONS = POLICY.operations.observer;
const TOKEN_BYTES = 16;

export default class TesseraExtension {
    constructor(metadata) {
        this._connState = new Map(); // connection -> { epoch, seq, token, observer }, set at handshake
        this._controller = null; // the one handshaken connection, or null when the slot is free
        this._frameSignals = new Map();
        this._signals = []; // [object, handler id] of the display, workspace and monitor handlers
        this._transport = new Transport(metadata?.dir ?? null, {
            onCommand: (connection, command) => this._dispatchCommand(connection, command),
            onDrop: (connection) => this._forget(connection),
            isHandshaken: (connection) => this._connState.has(connection),
        });
        this._hotkeys = new HotkeyGrabs(this);
        this._indicator = new PanelIndicator(this);
        this._inspection = new Inspection(this);
        this._mutations = new Mutations(this);
        // The closed set of operations; the observer subset is POLICY.operations.observer_commands.
        this._commands = new Map([
            ['handshake', (connection, payload) => this._handleHandshake(connection, payload)],
            ['request_snapshot_page', (connection, payload) => this._inspection.handleSnapshotPage(connection, payload)],
            ['request_pointer', (connection, payload) => this._inspection.handlePointer(connection, payload)],
            ['request_workspaces', (connection, payload) => this._inspection.handleWorkspaces(connection, payload)],
            ['request_inspection', (connection, payload) => this._inspection.handleInspection(connection, payload)],
            ['move_resize_window', (connection, payload) => this._mutations.handleMoveResize(connection, payload)],
            ['focus_window', (connection, payload) => this._mutations.handleFocusWindow(connection, payload)],
            ['set_window_state', (connection, payload) => this._mutations.handleSetWindowState(connection, payload)],
            ['activate_workspace', (connection, payload) => this._mutations.handleActivateWorkspace(connection, payload)],
            ['move_window_to_workspace', (connection, payload) => this._mutations.handleMoveToWorkspace(connection, payload)],
            ['register_hotkeys', (connection, payload) => this._hotkeys.handleRegisterHotkeys(connection, payload)
                .catch(e => logError(e, 'Tessera register_hotkeys'))],
            ['unregister_hotkeys', (connection, payload) => this._hotkeys.handleUnregisterHotkeys(connection, payload)],
            ['indicator_publish', (connection, payload) => this._indicator.handlePublish(connection, payload)],
            ['indicator_remove', (connection, payload) => this._indicator.handleRemove(connection, payload)],
        ]);
    }

    enable() {
        this._transport.start();
        this._hotkeys.load();
        this._indicator.load();
        const on = (obj, name, fn) => this._signals.push([obj, obj.connect(name, fn)]);
        on(global.display, 'window-created', (display, win) => {
            this._watchWindow(win);
            this._emitWindow(win, 'window_appeared');
        });
        // Only moves are reported: a resize is no drag of the window's place.
        on(global.display, 'grab-op-begin', (display, win, op) => this._emitGrab('window_drag_began', win, op));
        on(global.display, 'grab-op-end', (display, win, op) => this._emitGrab('window_drag_ended', win, op));
        on(global.display, 'notify::focus-window', () => {
            const focus = global.display.get_focus_window();
            this._emit('active_window_changed', { window_id: focus && isManaged(focus) ? focus.get_id() : null });
        });
        on(global.workspace_manager, 'active-workspace-changed', () => {
            this._emit('workspace_changed', { workspace_id: global.workspace_manager.get_active_workspace_index() });
        });
        for (const signal of ['workspace-added', 'workspace-removed', 'workspaces-reordered']) {
            on(global.workspace_manager, signal, () => this._emit('workspaces_changed', {
                active_workspace: global.workspace_manager.get_active_workspace_index(),
            }));
        }
        const readSizes = () => this._inspection.readPhysicalSizes(() => this._emit('outputs_changed', {}));
        on(global.backend.get_monitor_manager(), 'monitors-changed', () => {
            this._emit('outputs_changed', {});
            readSizes();
        });
        readSizes();
        on(global.display, 'workareas-changed', () => this._emit('outputs_changed', {}));
        on(global.display, 'accelerator-activated', (display, action) => {
            const grab = this._hotkeys.grabFor(action);
            if (grab) this.emitTo(grab.connection, 'hotkey_triggered', { hotkey_id: grab.id });
        });
        for (const actor of global.get_window_actors()) {
            if (actor.meta_window) this._watchWindow(actor.meta_window);
        }
    }

    disable() {
        this._indicator.destroy();
        for (const [obj, id] of this._signals) obj.disconnect(id);
        this._signals = [];
        for (const win of [...this._frameSignals.keys()]) this._unwatchWindow(win);
        this._transport.stop();
    }

    // The session services the modules are given (`host`): the session of a connection, the stale-epoch answers,
    // the two ways to say no and the two ways to speak.

    // The connection's session once it handshaked, else undefined.
    session(connection) {
        return this._connState.get(connection);
    }

    // The session of a payload that carries its epoch; otherwise null (no handshake, no payload or another epoch).
    _sessionAt(connection, payload) {
        const state = this._connState.get(connection);
        return payload && state && payload.epoch === state.epoch ? state : null;
    }

    // Reads and hotkey/indicator commands: a stale epoch is answered `refused`.
    current(connection, payload) {
        const state = this._sessionAt(connection, payload);
        if (!state) this.refuse(connection, REASON_STALE_EPOCH);
        return state;
    }

    // Changes: a stale epoch is answered `denied`, as every refusal of a change is.
    checked(connection, payload) {
        const state = this._sessionAt(connection, payload);
        if (!state) this.deny(connection, payload?.operation_id || 0, REASON_STALE_EPOCH);
        return state;
    }

    send(connection, frame) {
        this._transport.send(connection, frame);
    }

    // Every command is answered in kind, or with `refused`: the daemon waits for exactly one of them.
    refuse(connection, reason) {
        this.send(connection, { type: 'refused', payload: { reason } });
    }

    deny(connection, operationId, reason) {
        this.send(connection, {
            type: 'operation_outcome',
            payload: { status: 'denied', detail: { operation_id: operationId, reason } }
        });
    }

    // Sends an event to one handshaked client only; seq orders events per connection.
    emitTo(connection, event, payload) {
        const state = this._connState.get(connection);
        if (state) this.send(connection, { event, payload: { seq: state.seq++, epoch: state.epoch, ...payload } });
    }

    // A connection ended: its session, its controller slot, its grabs and its panel icon go with it.
    _forget(connection) {
        this._connState.delete(connection);
        if (this._controller === connection) this._controller = null; // controller loss frees the slot
        if (this._hotkeys.available) this._hotkeys.release(connection);
        this._indicator.release(connection);
    }

    // A fresh unguessable token for one session: 128 random bits from the kernel, hex encoded.
    _newToken() {
        const stream = Gio.File.new_for_path('/dev/urandom').read(null);
        try {
            const bytes = stream.read_bytes(TOKEN_BYTES, null).get_data();
            if (!bytes || bytes.length !== TOKEN_BYTES) throw new Error('short read from /dev/urandom');
            return Array.from(bytes, b => b.toString(16).padStart(2, '0')).join('');
        } finally {
            stream.close(null);
        }
    }

    // Compares without stopping at the first differing character.
    _tokenMatches(expected, given) {
        if (typeof given !== 'string' || given.length !== expected.length) return false;
        let diff = 0;
        for (let i = 0; i < expected.length; i++) diff |= expected.charCodeAt(i) ^ given.charCodeAt(i);
        return diff === 0;
    }


    _dispatchCommand(connection, cmd) {
        if (!cmd || typeof cmd !== 'object' || !cmd.op) {
            return;
        }
        if (cmd.op !== 'handshake' && !this._authorized(connection, cmd)) return;

        const handler = this._commands.get(cmd.op);
        if (handler) handler(connection, cmd.payload);
        else this.refuse(connection, `Unsupported operation: ${cmd.op}`);
    }

    // Every request after the handshake proves the session it belongs to. An observer holds no
    // controller session (and no token), and may only read. Refuses and answers false when it does not.
    _authorized(connection, cmd) {
        const state = this._connState.get(connection);
        if (state?.observer) {
            if (OBSERVER_OPERATIONS.has(cmd.op)) return true;
            this.refuse(connection, REASON_OBSERVER_READ_ONLY);
            return false;
        }
        if (state && !this._tokenMatches(state.token, cmd.token)) {
            this.refuse(connection, REASON_INVALID_TOKEN);
            return false;
        }
        return true;
    }

    _handleHandshake(connection, payload) {
        if (!payload || payload.protocol_version !== PROTOCOL_VERSION) {
            this.send(connection, {
                type: 'refused',
                payload: {
                    reason: `Incompatible protocol version. Expected ${PROTOCOL_VERSION}`,
                    protocol_version: PROTOCOL_VERSION
                }
            });
            this._transport.closeAfterFlush(connection);
            return;
        }

        // The controller must be the Tessera executable (fail-closed: an unreadable or deleted
        // `exe`, or no pid, refuses). Same-user best effort, as the README explains.
        if (!this._transport.peerIsTessera(connection)) {
            this._refuseAndClose(connection, REASON_FOREIGN_PEER);
            return;
        }

        // The role is the hello's `role`: absent or `controller` takes the one controller slot; `observer`
        // is a read-only connection outside the slot and the token.
        const role = payload.role === undefined ? 'controller' : payload.role;
        if (role !== 'controller' && role !== 'observer') {
            this._refuseAndClose(connection, REASON_UNKNOWN_ROLE);
            return;
        }
        const observer = role === 'observer';

        // One controller: a second peer is refused, the controller itself may handshake again (new epoch, new token).
        if (!observer && this._controller && this._controller !== connection) {
            this._refuseAndClose(connection, REASON_CONTROLLER_BUSY);
            return;
        }

        const previous = this._connState.get(connection);
        if (!Number.isSafeInteger(payload.session_epoch)
            || payload.session_epoch <= 0
            || (previous && payload.session_epoch <= previous.epoch)) {
            this._refuseAndClose(connection, REASON_STALE_EPOCH);
            return;
        }
        // The core-selected epoch binds this connection's sequence stream and every later request.
        let token = null;
        if (!observer) {
            try {
                token = this._newToken();
            } catch (e) {
                logError(e, 'Tessera session token');
                this._refuseAndClose(connection, 'Session token unavailable');
                return;
            }
        }
        const state = { epoch: payload.session_epoch, seq: 1, token, observer };
        this._connState.set(connection, state);
        if (observer) {
            // A controller that re-handshakes as an observer gives its slot and grabs back.
            if (this._controller === connection) {
                this._controller = null;
                if (this._hotkeys.available) this._hotkeys.release(connection);
                this._indicator.release(connection);
            }
        } else {
            this._controller = connection;
        }
        this.send(connection, {
            type: 'handshake_ack',
            payload: {
                protocol_version: PROTOCOL_VERSION,
                extension_uuid: EXTENSION_UUID,
                session_epoch: state.epoch,
                ...(observer ? {} : { session_token: token }),
                supported_operations: [
                    ...POLICY.operations.announced,
                    // Announced only when this Shell can grab accelerators for us.
                    ...(this._hotkeys.available ? POLICY.operations.with_hotkeys : []),
                    // Announced only when the panel modules of the Shell loaded.
                    ...(this._indicator.available ? POLICY.operations.with_indicator : [])
                ].filter(op => !observer || OBSERVER_SUPPORTED_OPERATIONS.includes(op))
            }
        });
    }

    // A handshake that ends here: the refusal reaches the peer before the socket closes.
    _refuseAndClose(connection, reason) {
        this.refuse(connection, reason);
        this._transport.closeAfterFlush(connection);
    }

    // Sends an event to every handshaked client; seq orders events per connection.
    _emit(event, payload) {
        for (const connection of this._connState.keys()) this.emitTo(connection, event, payload);
    }

    // Window events go out only for windows Tessera manages, the set the snapshot lists.
    _emitWindow(win, event, extra) {
        if (isManaged(win)) this._emit(event, { window_id: win.get_id(), ...extra });
    }

    _emitGrab(event, win, op) {
        if (!win) return;
        if (isPointerResize(op)) {
            event = event === 'window_drag_began' ? 'window_resize_started' : 'window_resize_finished';
        } else if (!isMove(op)) {
            return;
        } else if (event === 'window_drag_ended') {
            const [x, y] = global.get_pointer();
            this._emitWindow(win, event, { x, y });
            return;
        }
        const r = win.get_frame_rect();
        this._emitWindow(win, event, { frame: { x: r.x, y: r.y, width: r.width, height: r.height } });
    }

    _watchWindow(win) {
        if (this._frameSignals.has(win)) return;
        isPinned(win); // remembered before the window can move to a monitor that hides it
        const frame = () => {
            const r = win.get_frame_rect();
            this._emitWindow(win, 'window_frame_changed', { frame: { x: r.x, y: r.y, width: r.width, height: r.height } });
        };
        // State facts are re-read at emission, so each event carries what the snapshot reads.
        const state = () => {
            this._emitWindow(win, 'window_state_changed', { state: windowState(win) });
        };
        this._frameSignals.set(win, [
            win.connect('position-changed', frame),
            win.connect('size-changed', frame),
            win.connect('notify::maximized-horizontally', state),
            win.connect('notify::maximized-vertically', state),
            win.connect('notify::minimized', state),
            win.connect('notify::fullscreen', state),
            win.connect('notify::on-all-workspaces', state),
            win.connect('notify::wm-class', () => {
                this._keepFocusFromCard(win);
                this._keepPanelUnlisted(win);
            }),
            win.connect('unmanaged', () => {
                this._emitWindow(win, 'window_disappeared');
                this._unwatchWindow(win);
            }),
        ]);
    }

    // Mutter gives a new normal window the focus. A splash screen gets none and stands in the centre of the monitor as
    // well, so the card of Tessera becomes one. Its id arrives after the window is created and before it is shown,
    // which is when Mutter decides. A splash screen is no window Tessera manages, so the card leaves the inventory.
    _keepFocusFromCard(win) {
        if (win.get_wm_class() !== POLICY.card_application_id) return;
        this._emitWindow(win, 'window_disappeared');
        this._unwatchWindow(win);
        win.set_type(Meta.WindowType.SPLASHSCREEN);
        win.make_above();
    }

    // The shortcuts panel comes and goes with its keys: the overview and Alt+Tab leave it out. It stays a normal
    // window, so it keeps the keyboard.
    _keepPanelUnlisted(win) {
        if (win.get_wm_class() === POLICY.panel_application_id) win.hide_from_window_list();
    }

    _unwatchWindow(win) {
        const ids = this._frameSignals.get(win);
        if (!ids) return;
        for (const id of ids) win.disconnect(id);
        this._frameSignals.delete(win);
    }
}
