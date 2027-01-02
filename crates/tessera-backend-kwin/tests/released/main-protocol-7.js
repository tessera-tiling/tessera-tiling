// Generated from protocol constants and tessera-core decoration policy; logic follows from body.js.
const PROTOCOL_VERSION = 7;
const MAX_WINDOWS_PER_PAGE = 256;
const OPERATIONS = ["request_snapshot_page","move_resize_window","set_window_state","focus_window","activate_workspace","move_window_to_workspace","set_window_decoration","register_hotkeys","unregister_hotkeys"];
const SCRIPT_PLUGIN_ID = "tessera-kwin-wayland";
const SERVICE = "app.tesseratiling.Tessera.KWin";
const OBJECT_PATH = "/app/tesseratiling/Tessera/KWin";
const INTERFACE = "app.tesseratiling.Tessera.KWin1";
const DENIED_FULLSCREEN = "window_fullscreen";
const DENIED_CLIENT_SIDE = "client side decorated";
const DENIED_WINDOW_FIXED = "window is fixed";
const DENIED_UNKNOWN_WINDOW = "unknown window";
const DENIED_UNKNOWN_WORKSPACE = "unknown workspace";
const LIVENESS_MS = 30000;
const HELLO_BACKOFF_MIN_MS = 5000;
const HELLO_BACKOFF_MAX_MS = 60000;
const DECORATION_RESTORE_BY_STATE = [[false,false],[false,true]];

// A boolean the compositor answered as a state fact: null when it was not read (never false).
function wireFact(value) {
    return typeof value === 'boolean' ? value : null;
}

// One window's state facts on the wire. Every fact is always sent, null only when it was not
// read; off-space is judged on the Rust side from the window's workspaces.
function wireState(facts) {
    return {
        iconic: facts.iconic,
        fullscreen: facts.fullscreen,
        modal: facts.modal,
        sticky: facts.sticky,
        fixed_size: facts.resizable === null ? null : !facts.resizable,
        maximized: facts.maximized
    };
}

// One axis of a minimum or maximum size. A maximum axis that is not positive or is at or above
// 16384 is "unlimited" and is sent as 0.
function wireLimitAxis(value, isMax) {
    return isMax && (!(value > 0) || value >= 16384) ? 0 : Math.max(0, Math.round(value));
}

// A size limit as `[width, height]`, or null when neither axis limits the window.
function wireSizeLimit(width, height, isMax) {
    const w = wireLimitAxis(width, isMax), h = wireLimitAxis(height, isMax);
    return w === 0 && h === 0 ? null : [w, h];
}

// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (c) 2026 Tessera contributors. This file is licensed under the GNU General Public
// License, version 2 or (at your option) any later version; see LICENSE in this directory.
/**
 * Tessera KWin Wayland integration script. The wire constants (protocol version, plugin id, bus
 * names, denial reasons, operation list) are rendered in front of this file from the daemon's
 * `protocol.rs` (`package.rs`); nothing here restates them.
 *
 * Transport: KWin scripts only have an outbound `callDBus`, so this script is a long-poll client
 * of the daemon's session-bus service `app.tesseratiling.Tessera.KWin` (object `/app/tesseratiling/Tessera/KWin`,
 * interface `app.tesseratiling.Tessera.KWin1`, methods `Hello`, `Poll`, `Push`, each one JSON string in and
 * out). Flow: `Hello` -> `Poll` (parked in the daemon) -> run the command -> `Push` its response ->
 * `Poll` again. Window and desktop events go out with `Push`.
 *
 * Properties:
 * - Closed operation set: every command is a known `op`; no eval, no Function, no shell, no paths.
 * - The daemon answers refusals in-band (`{"type":"refused"}`) because `callDBus` skips the callback
 *   on a D-Bus error; any refusal or unparsable reply restarts the session with `Hello`.
 * - Facts, not verdicts: every command is answered at once with what KWin reads back, and the state
 *   a state command watches is reported again (`operation_observed`) whenever it changes. The daemon
 *   owns every settle deadline and judges whether a request was applied; the script never waits.
 * - Timer: the `Hello` retry. Without a session
 *   `Hello` is retried on its own timer, with the shared core backoff policy, until a session is
 *   acknowledged; a refusal arms it too, and a window event also retries once the backoff has passed.
 *   With a session the same timer watches the Poll chain: a `Poll` or response unanswered for
 *   `WATCH_MS` (a dropped callback) ends the session and says `Hello` again.
 * - The service is not authenticated: `callDBus` reports no sender and the script holds no secret
 *   another process of the same user could not read from this file, so it talks to whoever owns
 *   `app.tesseratiling.Tessera.KWin`. The daemon never gives that name up and reports a squatted one at
 *   start-up; a same-user process owning it while the daemon is down is served the inventory
 *   (titles, app ids, frames, workspaces) and may drive the closed operation set above.
 * - Zero modification of compositor configuration. Written by inference; no real Wayland session yet:
 *   not smoke-tested on a real KWin; the `plasma-wayland` profile stays `blocked`.
 */

const WATCH_MS = LIVENESS_MS; // the daemon's liveness window: it parks a Poll for less, then drops a silent session

let epoch = 0;          // 0: no session
// Counts sessions as this script saw them start and end. A restarted daemon numbers its sessions
// from the start again, so `epoch` alone cannot tell a new session from an old one.
let session = 0;
let seq = 0;            // last event sequence sent in this session
let lastAttempt = 0;    // time of the last Hello
let lastChainCall = 0;  // time of the last Poll, or response Push, of the session
let backoff = HELLO_BACKOFF_MIN_MS;
let nextId = 1;
const ids = new Map();  // internalId string -> numeric wire id
const windows = new Map(); // numeric wire id -> window

function wireId(w) {
    const key = w.internalId.toString();
    if (!ids.has(key)) {
        ids.set(key, nextId);
        windows.set(nextId, w);
        nextId += 1;
    }
    return ids.get(key);
}

function rect(g) {
    if (!g || typeof g.x !== 'number' || typeof g.y !== 'number'
        || typeof g.width !== 'number' || typeof g.height !== 'number'
        || isNaN(g.x) || isNaN(g.y) || isNaN(g.width) || isNaN(g.height)) {
        return null;
    }
    const width = Math.round(g.width);
    const height = Math.round(g.height);
    if (width <= 0 || height <= 0) {
        return null;
    }
    return {
        x: Math.round(g.x),
        y: Math.round(g.y),
        width: width,
        height: height
    };
}

// `workspace.cursorPos` is in the logical global coordinates `Output.geometry` uses; a value that
// is not a finite number in the daemon's i32 range is no position (null), never a guess.
function point(p) {
    if (!p || !isFinite(p.x) || !isFinite(p.y)
        || Math.abs(p.x) > 2147483647 || Math.abs(p.y) > 2147483647) {
        return null;
    }
    return { x: Math.round(p.x), y: Math.round(p.y) };
}

function windowOutput(w) {
    if (!w || !w.output) {
        return null;
    }
    const index = (workspace.screens || []).indexOf(w.output);
    return index >= 0 ? index + 1 : null;
}

function clientAreaOf(output) {
    const desktop = workspace.currentDesktop;
    const area = workspace.clientArea(workspace.MaximizeArea, output, desktop);
    return rect(area);
}

function isPrimary(output) {
    const order = workspace.screenOrder;
    if (order && order.length > 0) {
        return order[0] === output;
    }
    const screens = workspace.screens;
    return screens && screens.length > 0 ? screens[0] === output : false;
}


function workspacesOf(w) {
    // 1-based desktop numbers; empty for a window on every desktop
    return w.desktops ? desktopNumbers(w) : [];
}

// A property KWin did not expose is unread (null, never false); a window on no desktop is sticky.
function stateOf(w) {
    const fullscreen = wireFact(w.fullScreen);
    // KWin disables interactive resizing in fullscreen, so resizeable cannot establish fixed size.
    return wireState({ iconic: wireFact(w.minimized), fullscreen: fullscreen,
        modal: wireFact(w.modal), sticky: w.desktops ? w.desktops.length === 0 : null,
        resizable: fullscreen === true ? null : wireFact(w.resizeable),
        maximized: typeof w.maximizeMode === 'number' ? w.maximizeMode === 3 : null });
}

// `Window.transientFor` / `Window.transient` as a WireParent: the parent's wire id (assigned
// here if the parent was not listed yet, so a child listed before its parent, or without it,
// still names it), a transient whose parent has no identity, no parent, or unknown.
function parentOf(w) {
    const parent = w.transientFor;
    if (parent && parent.internalId !== undefined && parent.internalId !== null) {
        return { id: wireId(parent) };
    }
    if (parent || w.transient === true) return 'transient_without_identity';
    if (w.transient === false || (w.transient === undefined && parent === null)) return 'none';
    return 'unknown';
}

function windowType(w) {
    if (!w) return 'system';
    if (w.dialog) return 'dialog';
    if (w.utility) return 'utility';
    if (w.toolbar) return 'toolbar';
    if (w.splash) return 'splash';
    if (w.notification) return 'notification';
    if (w.popupMenu) return 'popup_menu';
    if (w.dropdownMenu) return 'dropdown_menu';
    if (w.menu) return 'menu';
    if (w.tooltip) return 'tooltip';
    if (w.dock) return 'dock';
    if (w.desktop) return 'desktop';
    return w.normalWindow ? 'normal' : 'system';
}

// `minSize` / `maxSize` as `[width, height]`; null when KWin reports no usable limit.
function sizeLimit(size, isMax) {
    if (!size || !(size.width >= 0) || !(size.height >= 0)) return null;
    return wireSizeLimit(size.width, size.height, isMax);
}

function snapshotPage(pageIndex) {
    const all = workspace.windowList();
    const total = Math.max(1, Math.ceil(all.length / MAX_WINDOWS_PER_PAGE));
    const slice = all.slice(pageIndex * MAX_WINDOWS_PER_PAGE, (pageIndex + 1) * MAX_WINDOWS_PER_PAGE);
    const active = workspace.activeWindow;
    return {
        epoch: epoch,
        page_index: pageIndex,
        total_pages: total,
        windows: slice.map(function (w) {
            return { id: wireId(w), window_type: windowType(w), frame: rect(w.frameGeometry), client_rect: null,
                workspaces: workspacesOf(w), state: stateOf(w), title: w.caption || null,
                app_id: w.resourceClass ? w.resourceClass.toString() : null,
                parent: parentOf(w),
                pid: w.pid > 0 ? w.pid : null,
                min_size: sizeLimit(w.minSize, false), max_size: sizeLimit(w.maxSize, true),
                output: windowOutput(w) };
        }),
        outputs: pageIndex !== 0 ? [] : (workspace.screens || []).map(function (o, i) {
            return {
                id: i + 1,
                name: o.name,
                geometry: rect(o.geometry),
                work_area: clientAreaOf(o),
                scale: o.devicePixelRatio,
                primary: isPrimary(o)
            };
        }),
        active_workspace: currentWorkspace(),
        workspaces_count: workspace.desktops.length,
        focused_window: active ? wireId(active) : null,
        pointer: pageIndex === 0 ? point(workspace.cursorPos) : null
    };
}

function outcome(status, operationId, extra) {
    const detail = Object.assign({ operation_id: operationId }, extra);
    return { type: 'operation_outcome', payload: { status: status, detail: detail } };
}

function denied(p, reason) {
    return outcome('denied', p.operation_id, { reason: reason });
}

function applyOp(p, change) {
    const w = windows.get(p.window_id);
    if (!w) {
        return denied(p, DENIED_UNKNOWN_WINDOW);
    }
    return change(w);
}

// KWin v6.8.2 (checked on 6.7.5 too) does three things a plain `frameGeometry = ...` hides:
// - It does not clamp a script-set size to the client's minimum/maximum: `Window::moveResize`
//   (window.cpp:3496-3504) hands the rectangle to `moveResizeInternal` unconstrained and
//   `XdgSurfaceWindow::moveResizeInternal` (xdgshellwindow.cpp:140-153) configures the raw size;
//   `constrainFrameSize` only runs for interactive resizes (window.cpp:1631). So the size is
//   clamped here, to the bounds KWin reports plus the decoration the frame adds to the client.
// - An X11 window takes the requested frame at once and signals it before the client has reacted
//   (`X11Window::moveResizeInternal`, x11window.cpp:3413-3454); a client that re-asserts its own
//   minimum (GTK) corrects the frame a moment later. So a frame that equals the request right
//   after the write proves nothing.
// - A Wayland resize is configured asynchronously (`scheduleConfigure`, xdgshellwindow.cpp:152):
//   the frame lands when the client acks and commits, and `frameGeometryChanged` fires then.
// A move alone is applied synchronously in both (xdgshellwindow.cpp:154-161, x11window.cpp:3429),
// so it is answered at once. KWin forbids both for a full-screen window (`isMovable`,
// xdgshellwindow.cpp:424 and x11window.cpp:3313; `isResizable`, :455 and x11window.cpp:3356) and
// a resize of a window whose size is pinned (:466-468); those are typed refusals, never a write.
// Both are answered at once with the frame read back. The daemon judges it against the request
// and waits, under its own deadline, for the `window_frame_changed` events that follow: a Wayland
// client's late commit and an X11 client's correction both arrive that way.
function moveResize(p, reply) {
    const w = windows.get(p.window_id);
    const deny = function (reason) {
        reply(outcome('denied', p.operation_id, { reason: reason }));
    };
    if (!w) {
        deny(DENIED_UNKNOWN_WINDOW);
        return;
    }
    if (w.fullScreen) {
        deny(DENIED_FULLSCREEN);
        return;
    }
    const current = rect(w.frameGeometry);
    const requestedResize = p.frame.width !== current.width || p.frame.height !== current.height;
    if (requestedResize && !w.resizeable) {
        deny(DENIED_WINDOW_FIXED);
        return;
    }
    const client = w.clientGeometry;
    const min = w.minSize;
    const max = w.maxSize;
    const extraWidth = current.width - Math.round(client.width);
    const extraHeight = current.height - Math.round(client.height);
    const target = {
        x: p.frame.x,
        y: p.frame.y,
        width: requestedResize
            ? Math.min(Math.max(p.frame.width, min.width + extraWidth), max.width + extraWidth)
            : current.width,
        height: requestedResize
            ? Math.min(Math.max(p.frame.height, min.height + extraHeight), max.height + extraHeight)
            : current.height
    };
    if ((target.x !== current.x || target.y !== current.y) && !w.moveable) {
        deny(DENIED_WINDOW_FIXED);
        return;
    }
    w.frameGeometry = target;
    reply(outcome('applied', p.operation_id, { observed_frame: rect(w.frameGeometry) }));
}

// Real fullscreen is the compositor-owned mode (`w.fullScreen`, the xdg-toplevel fullscreen
// state on Wayland clients), not a maximized tile. KWin window rules can force or refuse it:
// the script never claims the mode without reading back `w.fullScreen`, so a rule-forced
// state answers `unchanged` and a refused one is reported as it reads, for the daemon to judge.
// Never inferred from the request itself.
function fullscreenOf(w) {
    return { kind: 'fullscreen', fullscreen: !!w.fullScreen };
}

// Pin/unpin act on `desktops`; the table is shared by the sticky path (read back) and the rest.
const STATE_ACTIONS = {
    maximize: function (w) { w.setMaximize(true, true); },
    unmaximize: function (w) { w.setMaximize(false, false); },
    minimize: function (w) { w.minimized = true; },
    pin_sticky: function (w) { w.desktops = []; },
    unpin_sticky: function (w) { w.desktops = [workspace.currentDesktop]; },
    enter_fullscreen: function (w) { w.fullScreen = true; },
    exit_fullscreen: function (w) { w.fullScreen = false; }
};

// What KWin reports of a window's maximized (both axes: MaximizeMode full = 3) and minimized state.
function windowState(w) {
    return { kind: 'window_state', maximized: w.maximizeMode === 3, minimized: !!w.minimized };
}

// The state each maximize/unmaximize/minimize request must read back as.
const STATE_GOALS = {
    maximize: function (s) { return s.maximized; },
    unmaximize: function (s) { return !s.maximized; },
    minimize: function (s) { return s.minimized; }
};

// The one state command whose changes are reported: the latest. A newer command replaces it, so at
// most one set of signal connections is held.
let watching = null;
function unwatch() {
    if (watching !== null) {
        watching.signals.forEach(function (s) {
            try {
                s.disconnect(watching.onChange);
            } catch (e) {
                // KWin deleted the window: its connections went with it, and the throw would leave
                // the daemon's command unanswered.
            }
        });
        watching = null;
    }
}

// Answers `applied` at once with the state `read()` sees and whether it already held before the
// request (`unchanged`), then reports every change on `signals` as an `operation_observed` event.
// Both are facts: the daemon judges them against the request under its own deadline.
function report(operationId, reply, read, signals, unchanged) {
    unwatch();
    const live = signals.filter(Boolean);
    const onChange = function () {
        emit('operation_observed', { operation_id: operationId, observed: read() });
    };
    live.forEach(function (s) { s.connect(onChange); });
    watching = { signals: live, onChange: onChange };
    reply(outcome('applied', operationId,
        { observed_frame: null, observed_state: read(), unchanged: !!unchanged }));
}

// `noBorder` is the read-write switch of a window's server-side decoration (KWin 6 scripting API,
// `KWin::Window`). A window that draws its own title bar has no server decoration, and KWin accepts the
// write anyway, so that window is refused before it; the state is read back and the daemon judges
// it. A full-screen window is refused before the write. Only a
// border this script removed is given back: `hiddenByTessera` holds those windows (wire ids) for as
// long as KWin keeps the window; a window that was bare before is left as it is.
const hiddenByTessera = new Set();

// KWin does not expose the decoration to scripts, but a server-side one makes the frame larger
// than the client area (shortcut: a decoration without a title bar or borders reads undecorated).
function isDecorated(w) {
    return w.frameGeometry.width > w.clientGeometry.width ||
        w.frameGeometry.height > w.clientGeometry.height;
}

function decorationOf(id, w) {
    if (!w.noBorder) {
        hiddenByTessera.delete(id); // decorated again, by Tessera or by the user: nothing to give back
    }
    return { kind: 'decoration', hidden: !!w.noBorder, ours: hiddenByTessera.has(id) };
}

function desktopNumbers(w) {
    return w.desktops.map(function (d) { return workspace.desktops.indexOf(d) + 1; });
}

function currentWorkspace() {
    return workspace.desktops.indexOf(workspace.currentDesktop) + 1;
}

// Shortcuts. `registerShortcut` cannot be undone, so a sequence is registered once and kept for
// the script's life; `grabs` says which of them the daemon wants now and under which id.
const grabs = new Map(); // key sequence -> id the daemon gave it
const registered = new Set();
function setHotkeys(list) {
    grabs.clear();
    const taken = [];
    list.forEach(function (h) {
        grabs.set(h.sequence, h.id);
        if (!registered.has(h.sequence)) {
            registered.add(h.sequence);
            registerShortcut('tessera:' + h.sequence, 'Tessera: ' + h.sequence, h.sequence, function () {
                if (grabs.has(h.sequence)) {
                    emit('hotkey_triggered', { hotkey_id: grabs.get(h.sequence) });
                }
            });
        }
        taken.push(h.id);
    });
    return taken;
}

function execute(command, reply) {
    const op = command.op;
    const p = command.payload;
    if (op === 'move_resize_window') {
        moveResize(p, reply);
        return;
    }
    if (op === 'register_hotkeys') {
        reply({
            type: 'hotkeys_registered',
            payload: { operation_id: p.operation_id, registered: setHotkeys(p.hotkeys) }
        });
        return;
    }
    if (op === 'unregister_hotkeys') {
        const released = grabs.size;
        grabs.clear();
        reply({ type: 'hotkeys_released', payload: { operation_id: p.operation_id, released: released } });
        return;
    }
    if (op === 'set_window_state' && (p.action === 'pin_sticky' || p.action === 'unpin_sticky')) {
        applyOpAsync(p, reply, function (w) {
            STATE_ACTIONS[p.action](w);
            report(p.operation_id, reply,
                function () { return { kind: 'sticky', on_all_workspaces: !!w.onAllDesktops }; },
                [w.onAllDesktopsChanged, w.desktopsChanged]);
        });
        return;
    }
    if (op === 'set_window_state' && (p.action === 'enter_fullscreen' || p.action === 'exit_fullscreen')) {
        applyOpAsync(p, reply, function (w) {
            const want = p.action === 'enter_fullscreen';
            const reached = function (s) { return s.fullscreen === want; };
            const was = reached(fullscreenOf(w));
            w.fullScreen = want;
            report(p.operation_id, reply,
                function () { return fullscreenOf(w); },
                [w.fullScreenChanged], was);
        });
        return;
    }
    if (op === 'set_window_state' && STATE_GOALS[p.action]) {
        applyOpAsync(p, reply, function (w) {
            const reached = STATE_GOALS[p.action];
            const was = reached(windowState(w));
            STATE_ACTIONS[p.action](w);
            report(p.operation_id, reply,
                function () { return windowState(w); },
                [w.maximizedChanged, w.minimizedChanged], was);
        });
        return;
    }
    if (op === 'set_window_decoration') {
        applyOpAsync(p, reply, function (w) {
            const read = function () { return decorationOf(p.window_id, w); };
            const reached = p.hidden
                ? function (s) { return s.hidden; }
                : function (s) {
                    return !DECORATION_RESTORE_BY_STATE[s.hidden ? 1 : 0][s.ours ? 1 : 0];
                };
            const was = reached(read());
            if (!was) {
                if (w.fullScreen) {
                    reply(denied(p, DENIED_FULLSCREEN));
                    return;
                }
                if (p.hidden && !isDecorated(w)) {
                    // No border to remove: the client draws its own title bar. KWin accepts the
                    // write for it anyway, so the window is refused before it.
                    reply(denied(p, DENIED_CLIENT_SIDE));
                    return;
                }
                w.noBorder = p.hidden;
                if (p.hidden) {
                    hiddenByTessera.add(p.window_id);
                }
            }
            report(p.operation_id, reply, read, [w.decorationChanged], was);
        });
        return;
    }
    if (op === 'focus_window') {
        applyOpAsync(p, reply, function (w) {
            const read = function () {
                const a = workspace.activeWindow;
                return { kind: 'focus', window_id: a ? wireId(a) : null };
            };
            const reached = function (s) { return s.window_id === wireId(w); };
            const was = reached(read());
            workspace.activeWindow = w;
            report(p.operation_id, reply, read, [workspace.windowActivated], was);
        });
        return;
    }
    if (op === 'activate_workspace') {
        const d = workspace.desktops[p.workspace_id - 1];
        if (!d) {
            reply(denied(p, DENIED_UNKNOWN_WORKSPACE));
            return;
        }
        workspace.currentDesktop = d;
        report(p.operation_id, reply,
            function () { return { kind: 'workspace', workspace_id: currentWorkspace() }; },
            [workspace.currentDesktopChanged]);
        return;
    }
    if (op === 'move_window_to_workspace') {
        applyOpAsync(p, reply, function (w) {
            const d = workspace.desktops[p.workspace_id - 1];
            if (!d) {
                reply(denied(p, DENIED_UNKNOWN_WORKSPACE));
                return;
            }
            w.desktops = [d];
            report(p.operation_id, reply,
                function () { return { kind: 'window_workspaces', workspace_ids: desktopNumbers(w) }; },
                [w.desktopsChanged]);
        });
        return;
    }
    reply(executeNow(command));
}

function applyOpAsync(p, reply, change) {
    const w = windows.get(p.window_id);
    if (w) {
        change(w);
    } else {
        reply(denied(p, DENIED_UNKNOWN_WINDOW));
    }
}

function executeNow(command) {
    const op = command.op;
    const p = command.payload;
    if (op === 'request_snapshot_page') {
        return { type: 'snapshot_page', payload: snapshotPage(p.page_index) };
    }
    if (op === 'set_window_state') {
        // Every known action took the reporting path in `execute`.
        return applyOp(p, function () {
            return outcome('unsupported', p.operation_id, { reason: 'unknown action' });
        });
    }
    return { type: 'refused', payload: { reason: 'unknown operation' } };
}

function endSession() {
    epoch = 0;
    session += 1;
}

function call(method, frame, onReply) {
    const sent = session;
    // A reply to a request of a superseded session must not end the session that replaced it
    // (a Poll parked in the daemon is answered "superseded" once a new Hello arrived).
    const lost = function () {
        if (sent === session) {
            endSession();
            armHelloRetry();
        }
    };
    callDBus(SERVICE, OBJECT_PATH, INTERFACE, method, JSON.stringify(frame), function (text) {
        let reply;
        try {
            reply = JSON.parse(text);
        } catch (e) {
            lost();
            return;
        }
        if (reply.type === 'refused') {
            lost();
            return;
        }
        onReply(reply);
    });
}

function poll(current) {
    watchChain();
    call('Poll', { epoch: epoch }, function (reply) {
        if (current !== session) {
            return;
        }
        if (reply.type === 'command') {
            execute(reply.payload, function (response) {
                if (current !== session) {
                    return; // the session ended while the command settled: nothing to answer
                }
                watchChain();
                call('Push', { kind: 'response', frame: { epoch: epoch, response: response } },
                    function () { poll(current); });
            });
        } else {
            poll(current);
        }
    });
}

let helloTimer = null;  // the one Hello retry timer (keeps it alive)

// Arms the retry after `interval` (default `backoff`). On timeout, a session whose Poll chain made a
// call within WATCH_MS is alive and watched again; otherwise the session is over and Hello is said.
function armHelloRetry(interval = backoff) {
    if (helloTimer === null) {
        helloTimer = new QTimer();
        helloTimer.singleShot = true;
        helloTimer.timeout.connect(function () {
            const quiet = Date.now() - lastChainCall;
            if (epoch !== 0 && quiet < WATCH_MS) {
                armHelloRetry(WATCH_MS - quiet);
                return;
            }
            endSession();
            sendHello();
        });
    }
    helloTimer.stop();
    helloTimer.interval = interval;
    helloTimer.start();
}

// A Poll chain call is outstanding: the session ends if none follows within WATCH_MS.
function watchChain() {
    lastChainCall = Date.now();
    armHelloRetry(WATCH_MS);
}

function hello() {
    const now = Date.now();
    if (epoch !== 0 || now - lastAttempt < backoff) {
        return;
    }
    sendHello();
}

function sendHello() {
    lastAttempt = Date.now();
    armHelloRetry();
    callDBus(SERVICE, OBJECT_PATH, INTERFACE, 'Hello', JSON.stringify({
        protocol_version: PROTOCOL_VERSION,
        script_plugin_id: SCRIPT_PLUGIN_ID,
        supported_operations: OPERATIONS
    }), function (text) {
        let reply;
        try {
            reply = JSON.parse(text);
        } catch (e) {
            return;
        }
        if (reply.type !== 'hello_ack' || reply.payload.protocol_version !== PROTOCOL_VERSION) {
            backoff = Math.min(backoff * 2, HELLO_BACKOFF_MAX_MS);
            armHelloRetry();
            return;
        }
        helloTimer.stop();
        epoch = reply.payload.session_epoch;
        session += 1;
        seq = 0;
        backoff = HELLO_BACKOFF_MIN_MS;
        poll(session);
    });
}

function emit(event, payload) {
    if (epoch === 0) {
        hello(); // a window event is the retry trigger
        return;
    }
    if (Object.prototype.hasOwnProperty.call(payload, 'window_id')) {
        const window = windows.get(payload.window_id);
        payload.window_type = windowType(window);
    }
    seq += 1;
    payload.seq = seq;
    payload.epoch = epoch;
    call('Push', { kind: 'event', frame: { event: event, payload: payload } }, function () {});
}

// Reports the frame changes of a window the daemon knows; a closed window is no longer in `ids`,
// so a signal it still sends neither reports nor registers it again.
function watchFrame(w) {
    w.frameGeometryChanged.connect(function () {
        const id = ids.get(w.internalId.toString());
        if (id !== undefined) {
            emit('window_frame_changed', { window_id: id, frame: rect(w.frameGeometry) });
        }
    });
}

// Reports a window the user moves with the pointer, from the grab to the release. A resize
// (`w.move` false) is no drag. `dragging` makes the release pair with its own start, whatever
// `w.move` reads by then.
const dragging = new Set();
function watchDrag(w) {
    if (!w.interactiveMoveResizeStarted || !w.interactiveMoveResizeFinished) {
        return;
    }
    w.interactiveMoveResizeStarted.connect(function () {
        const id = ids.get(w.internalId.toString());
        if (id !== undefined && w.move) {
            dragging.add(id);
            emit('window_drag_started', { window_id: id, frame: rect(w.frameGeometry) });
        }
    });
    w.interactiveMoveResizeFinished.connect(function () {
        const id = ids.get(w.internalId.toString());
        if (id !== undefined && dragging.delete(id)) {
            emit('window_drag_finished', { window_id: id, at: point(workspace.cursorPos) });
        }
    });
}

workspace.windowAdded.connect(function (w) {
    emit('window_appeared', { window_id: wireId(w) });
    watchFrame(w);
    watchDrag(w);
    emit('outputs_changed', {});
});
workspace.windowRemoved.connect(function (w) {
    const key = w.internalId.toString();
    if (ids.has(key)) {
        const id = ids.get(key);
        emit('window_disappeared', { window_id: id });
        // Wire ids are never reused, so a command still naming it is an unknown window.
        ids.delete(key);
        dragging.delete(id);
        windows.delete(id);
        hiddenByTessera.delete(id);
    }
    emit('outputs_changed', {});
});
workspace.windowActivated.connect(function (w) {
    emit('active_window_changed', { window_id: w ? wireId(w) : null });
});
workspace.currentDesktopChanged.connect(function () {
    emit('workspace_changed', { workspace_id: currentWorkspace() });
});
// Reports the managed window the pointer moved onto, once per entry (the signal itself fires on
// every motion): a panel, a dock or the desktop under the pointer count as no window. The event
// changes nothing in the inventory, so the daemon keeps its snapshot across it.
let hovered = null;
if (workspace.cursorPosChanged) {
    workspace.cursorPosChanged.connect(function () {
        const under = workspace.windowAt(workspace.cursorPos, 1)[0];
        const id = under ? wireId(under) : null;
        if (id !== hovered) {
            hovered = id;
            if (id !== null) {
                emit('pointer_entered', { window_id: id });
            }
        }
    });
}
const watchedOutputs = new Set();
function watchOutput(o) {
    if (watchedOutputs.has(o)) {
        return;
    }
    watchedOutputs.add(o);
    if (o.geometryChanged) {
        o.geometryChanged.connect(function () { emit('outputs_changed', {}); });
    }
    if (o.scaleChanged) {
        o.scaleChanged.connect(function () { emit('outputs_changed', {}); });
    }
}

function wireOutputs() {
    (workspace.screens || []).forEach(watchOutput);
}

workspace.screensChanged.connect(function () {
    wireOutputs();
    emit('outputs_changed', {});
});
if (workspace.screenOrderChanged) {
    workspace.screenOrderChanged.connect(function () {
        emit('outputs_changed', {});
    });
}
wireOutputs();

workspace.windowList().forEach(function (w) { // the windows that exist when the script loads
    watchFrame(w);
    watchDrag(w);
});
hello();
