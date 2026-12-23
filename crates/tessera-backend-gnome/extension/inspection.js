// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (c) 2026 Tessera contributors. This file is licensed under the GNU General Public
// License, version 2 or (at your option) any later version; see LICENSE in this directory.
/**
 * What the extension tells the daemon about the Shell: the managed windows with their outputs and workspace (snapshot
 * pages), the workspaces, and the whole window list (inspection). Every read is answered from the Shell's own state at
 * the moment of the request, and only for a connection that handshaked.
 * - Minimal disclosure: window titles are sent only when the request carries include_titles = true.
 *
 * `host` is the extension's session: `session(connection)` (the live session or undefined), `current(connection,
 * payload)` (the session of a payload that carries its epoch, else a stale-epoch refusal and null),
 * `refuse(connection, reason)` and `send(connection, frame)`.
 */

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';

import { POLICY } from './policy.js';
import { wireFact, wireSizeLimit, wireState } from './prelude.js';

const REASON_HANDSHAKE_REQUIRED = POLICY.reasons.handshake_required;
const REASON_POINTER_UNAVAILABLE = POLICY.reasons.pointer_unavailable;
const MAX_WINDOWS_PER_PAGE = POLICY.limits.max_windows_per_page;
// The wire name of each Meta window type: the snapshot carries the windows of POLICY.snapshot_window_types
// (DESKTOP, DOCK, UTILITY, SPLASHSCREEN and the like stay out), the inspection names every type.
const WINDOW_TYPE_NAMES = [
    ['NORMAL', 'normal'], ['DIALOG', 'dialog'], ['MODAL_DIALOG', 'modal_dialog'],
    ['DESKTOP', 'desktop'], ['DOCK', 'dock'], ['TOOLBAR', 'toolbar'], ['MENU', 'menu'],
    ['UTILITY', 'utility'], ['SPLASHSCREEN', 'splash'], ['DROPDOWN_MENU', 'dropdown_menu'],
    ['POPUP_MENU', 'popup_menu'], ['TOOLTIP', 'tooltip'], ['NOTIFICATION', 'notification'],
    ['COMBO', 'combo'], ['DND', 'dnd'],
];

// The wire name of the Meta type of `win`, 'other' for a type this table does not know.
function windowTypeName(win) {
    const type = win.get_window_type();
    const found = WINDOW_TYPE_NAMES.find(([constant]) => Meta.WindowType[constant] !== undefined && Meta.WindowType[constant] === type);
    return found ? found[1] : 'other';
}

// Whether Tessera manages `win`: the set the snapshot lists, and the only one window events are sent for.
export function isManaged(win) {
    return !win.is_override_redirect() && POLICY.snapshot_window_types.includes(windowTypeName(win));
}

function connectorForLogicalMonitor(logicalIdx) {
    if (logicalIdx < 0 || logicalIdx == null) return null;
    const mm = global.backend?.get_monitor_manager();
    if (!mm) return null;
    if (mm.get_logical_monitors) {
        const logicals = mm.get_logical_monitors() || [];
        const target = logicals.find(lm => (lm.get_number ? lm.get_number() === logicalIdx : false));
        if (target) {
            const phys = target.get_monitors ? target.get_monitors() : [];
            const first = phys[0];
            if (first?.get_connector) return first.get_connector() || null;
        }
    }
    return null;
}

// Every output the Shell has now, with its geometry, work area, scale and the millimetres in `sizes` (null when
// Mutter reported none). `spans` adds whether each one shows the same windows on every workspace: only when asked,
// because an older daemon refuses an output with a field it does not know.
function outputs(sizes, spans) {
    const display = global.display;
    const list = [];
    const nMonitors = display.get_n_monitors();
    const reportedPrimary = display.get_primary_monitor ? display.get_primary_monitor() : null;
    const primaryIdx = Number.isInteger(reportedPrimary) && reportedPrimary >= 0 && reportedPrimary < nMonitors
        ? reportedPrimary
        : POLICY.limits.primary_output_fallback_index;
    const activeWs = global.workspace_manager.get_active_workspace ? global.workspace_manager.get_active_workspace() : null;

    for (let i = 0; i < nMonitors; i++) {
        const geom = display.get_monitor_geometry(i);
        let workArea = geom;
        if (activeWs?.get_work_area_for_monitor) {
            try {
                workArea = activeWs.get_work_area_for_monitor(i) || geom;
            } catch (e) {
                workArea = geom;
            }
        }
        const connector = connectorForLogicalMonitor(i);
        list.push({
            connector,
            geometry: { x: geom.x, y: geom.y, width: geom.width, height: geom.height },
            work_area: { x: workArea.x, y: workArea.y, width: workArea.width, height: workArea.height },
            scale: display.get_monitor_scale(i),
            primary: i === primaryIdx,
            spans_workspaces: spans ? Meta.prefs_get_workspaces_only_on_primary() && i !== primaryIdx : undefined,
            size_mm: sizes.get(connector)?.size ?? null,
            identity: sizes.get(connector)?.identity ?? null,
        });
    }
    return list;
}

// What tells each workspace from the others: a removed one gives its index to the next. Mutter has no
// id for a workspace, so its object carries one, as the Shell's own workspace tracker does.
function workspaceKeys() {
    const manager = global.workspace_manager;
    const keys = [];
    for (let index = 0; index < manager.get_n_workspaces(); index++) {
        const workspace = manager.get_workspace_by_index(index);
        workspace._tesseraKey ??= GLib.uuid_string_random();
        keys.push(workspace._tesseraKey);
    }
    return keys;
}

// Every workspace the Shell has now, with the name it shows for it.
function workspaces() {
    const manager = global.workspace_manager;
    const list = [];
    for (let index = 0; index < manager.get_n_workspaces(); index++) {
        let name = null;
        try {
            name = Meta.prefs_get_workspace_name(index) || null;
        } catch (e) {}
        list.push({ index, name });
    }
    return list;
}

// `[width, height]` of the smallest or largest frame of a window, or null when the Shell reports none.
// Mutter answers through out parameters, which GJS returns as `[ok, w, h]` (or `[w, h]`), and counts a
// shadow the window draws itself but not the borders the Shell draws.
export function sizeLimit(win, method, isMax) {
    if (typeof win[method] !== 'function') return null;
    try {
        const r = win[method]();
        if (!Array.isArray(r) || (r.length >= 3 && r[0] === false)) return null;
        const [width, height] = r.length >= 3 ? r.slice(1) : r;
        const frame = win.client_rect_to_frame_rect(Object.assign(win.get_frame_rect(), { width, height }));
        return wireSizeLimit(width > 0 ? frame.width : 0, height > 0 ? frame.height : 0, isMax);
    } catch (e) {
        return null;
    }
}

// A fact the Shell answered with a boolean; null when it could not be read (never false).
function fact(read) {
    try {
        return wireFact(read());
    } catch (e) {
        return null;
    }
}

// The pin of each window when Mutter last told it.
const pins = new WeakMap();

// With workspaces only on the primary monitor, Mutter reports every window of another monitor on all workspaces, and
// no getter names the reason.
const pinIsHidden = (win) =>
    Meta.prefs_get_workspaces_only_on_primary() && win.get_monitor() >= 0 && !win.is_on_primary_monitor();

// Whether the user pinned `win` to every workspace.
export function isPinned(win) {
    if (!pinIsHidden(win)) pins.set(win, win.is_on_all_workspaces());
    return pins.get(win) ?? false;
}

// Remembers a pin Tessera changed where Mutter tells neither the pin nor its change.
export function notePin(win, pinned) {
    if (!pinIsHidden(win) || isPinned(win) === pinned) return;
    pins.set(win, pinned);
    win.notify('on-all-workspaces');
}

// One window's state facts, the same for the snapshot and the inspection.
export function windowState(win) {
    const horizontal = fact(() => win.maximized_horizontally);
    const vertical = fact(() => win.maximized_vertically);
    const fullscreen = fact(() => win.is_fullscreen());
    return wireState({
        iconic: fact(() => win.minimized),
        fullscreen,
        modal: fact(() => win.get_window_type() === Meta.WindowType.MODAL_DIALOG),
        sticky: fact(() => isPinned(win)),
        // Mutter forbids resizing every full-screen window, so allows_resize() says nothing then.
        resizable: fullscreen === false ? fact(() => win.allows_resize()) : null,
        maximized: horizontal === null || vertical === null ? null : horizontal && vertical
    });
}

// `Meta.Window.get_transient_for()` as a WireParent: the parent's id whether or not the parent is
// listed (on this page, a later one or none), a transient whose parent has no usable id, no
// parent, or unknown when the Shell cannot answer.
function windowParent(win) {
    let parent;
    try {
        parent = win.get_transient_for();
    } catch (e) {
        return 'unknown';
    }
    if (parent === null) return 'none';
    if (parent === undefined) return 'unknown';
    let id;
    try {
        id = parent.get_id();
    } catch (e) {}
    return Number.isInteger(id) && id > 0 ? { id } : 'transient_without_identity';
}

export class Inspection {
    constructor(host) {
        this._host = host;
        this._sizes = new Map(); // connector -> [width_mm, height_mm] from the latest DisplayConfig read
    }

    // Reads each monitor's millimetres from Mutter's DisplayConfig.GetCurrentState (the GJS Meta API has none) and
    // calls `onChange` when the answer changes a size. Asynchronous: the service lives in this very process, so a synchronous
    // call would block the Shell. A failed read leaves every size unknown.
    readPhysicalSizes(onChange) {
        Gio.DBus.session.call('org.gnome.Mutter.DisplayConfig', '/org/gnome/Mutter/DisplayConfig',
            'org.gnome.Mutter.DisplayConfig', 'GetCurrentState', null, null, Gio.DBusCallFlags.NONE, -1, null,
            (bus, result) => {
                const before = JSON.stringify([...this._sizes]);
                this._sizes = new Map();
                try {
                    const [, monitors] = bus.call_finish(result).recursiveUnpack();
                    for (const [[connector, maker, product, serial], , properties] of monitors) {
                        const width = properties['width-mm'], height = properties['height-mm'];
                        const size = Number.isInteger(width) && Number.isInteger(height) && width >= 0 && height >= 0
                            ? [width, height] : null;
                        const identity = [maker, product, serial].every(v => typeof v === 'string')
                            ? [maker, product, serial] : null;
                        this._sizes.set(connector, {size, identity});
                    }
                } catch (e) {
                    log(`Tessera: DisplayConfig.GetCurrentState failed: ${e.message}`);
                }
                if (JSON.stringify([...this._sizes]) !== before) onChange();
            });
    }

    handleSnapshotPage(connection, payload) {
        const state = this._handshakenAt(connection, payload);
        if (!state) return;
        // Collect windows, capped at MAX_WINDOWS_PER_PAGE per page
        const display = global.display;
        const workspaceManager = global.workspace_manager;
        const activeWorkspace = workspaceManager.get_active_workspace_index();
        const totalWorkspaces = workspaceManager.get_n_workspaces();

        const windowActors = global.get_window_actors();
        const allWindows = [];

        for (const actor of windowActors) {
            const metaWindow = actor.meta_window;
            if (!metaWindow || !isManaged(metaWindow)) {
                continue;
            }

            const frame = metaWindow.get_frame_rect();
            let outputConnector = null;
            try {
                const monitorIdx = metaWindow.get_monitor();
                outputConnector = connectorForLogicalMonitor(monitorIdx);
            } catch (e) {}
            const clientRect = metaWindow.get_client_content_rect?.() ?? null;
            const pid = metaWindow.get_pid ? metaWindow.get_pid() : 0;
            allWindows.push({
                id: metaWindow.get_id(),
                frame: { x: frame.x, y: frame.y, width: frame.width, height: frame.height },
                client_rect: clientRect
                    ? { x: clientRect.x, y: clientRect.y, width: clientRect.width, height: clientRect.height }
                    : null,
                workspace: metaWindow.get_workspace()?.index() ?? null,
                state: windowState(metaWindow),
                title: payload?.include_titles === true ? metaWindow.get_title() : null,
                app_id: metaWindow.get_wm_class(),
                parent: windowParent(metaWindow),
                output: outputConnector,
                pid: pid > 0 ? pid : null,
                min_size: sizeLimit(metaWindow, 'get_min_size', false),
                max_size: sizeLimit(metaWindow, 'get_max_size', true)
            });
        }
        const pageIndex = Math.max(0, Number(payload?.page_index) || 0);
        const totalPages = Math.max(1, Math.ceil(allWindows.length / MAX_WINDOWS_PER_PAGE));
        const pageWindows = allWindows.slice(
            pageIndex * MAX_WINDOWS_PER_PAGE,
            (pageIndex + 1) * MAX_WINDOWS_PER_PAGE
        );

        const focusWindow = display.get_focus_window();

        this._host.send(connection, {
            type: 'snapshot_page',
            payload: {
                epoch: state.epoch,
                page_index: pageIndex,
                total_pages: totalPages,
                windows: pageWindows,
                outputs: outputs(this._sizes, payload?.include_workspace_spans === true),
                active_workspace: activeWorkspace,
                workspaces_count: totalWorkspaces,
                // Only when asked: an older daemon refuses a page with a field it does not know.
                workspace_keys: payload?.include_workspace_keys === true ? workspaceKeys() : undefined,
                focused_window: focusWindow && isManaged(focusWindow) ? focusWindow.get_id() : null
            }
        });
    }

    handleWorkspaces(connection, payload) {
        const state = this._handshakenAt(connection, payload);
        if (!state) return;
        this._host.send(connection, {
            type: 'workspaces',
            payload: {
                epoch: state.epoch,
                active: global.workspace_manager.get_active_workspace_index(),
                workspaces: workspaces()
            }
        });
    }

    // Where the pointer is, in the Shell's global coordinates (the space of `get_monitor_geometry`, so no translation).
    // A Shell that cannot answer with two integers is refused, never given a made-up point.
    handlePointer(connection, payload) {
        const state = this._handshakenAt(connection, payload);
        if (!state) return;
        let x;
        let y;
        try {
            [x, y] = global.get_pointer();
        } catch (e) {}
        if (!Number.isInteger(x) || !Number.isInteger(y)) {
            this._host.refuse(connection, REASON_POINTER_UNAVAILABLE);
            return;
        }
        this._host.send(connection, { type: 'pointer', payload: { epoch: state.epoch, x, y } });
    }

    // The whole window list, whatever the type: the read behind `tessera --debug-info` and
    // `debug windows`. Override-redirect windows are not clients and stay out.
    handleInspection(connection, payload) {
        const state = this._handshakenAt(connection, payload);
        if (!state) return;
        const all = [];
        for (const actor of global.get_window_actors()) {
            const win = actor.meta_window;
            if (!win || win.is_override_redirect()) continue;
            const frame = win.get_frame_rect();
            const pid = win.get_pid ? win.get_pid() : 0;
            all.push({
                id: win.get_id(),
                frame: { x: frame.x, y: frame.y, width: frame.width, height: frame.height },
                workspace: win.get_workspace()?.index() ?? null,
                state: windowState(win),
                title: payload.include_titles === true ? win.get_title() || null : null,
                wm_class: win.get_wm_class() || null,
                wm_instance: win.get_wm_class_instance ? win.get_wm_class_instance() || null : null,
                window_type: windowTypeName(win),
                parent: windowParent(win),
                pid: pid > 0 ? pid : null
            });
        }
        const pageIndex = Math.max(0, Number(payload.page_index) || 0);
        const focus = global.display.get_focus_window();
        const first = pageIndex === 0;
        const major = Meta.MAJOR_VERSION;
        this._host.send(connection, {
            type: 'inspection',
            payload: {
                epoch: state.epoch,
                page_index: pageIndex,
                total_pages: Math.max(1, Math.ceil(all.length / MAX_WINDOWS_PER_PAGE)),
                windows: all.slice(pageIndex * MAX_WINDOWS_PER_PAGE, (pageIndex + 1) * MAX_WINDOWS_PER_PAGE),
                outputs: first ? outputs(this._sizes) : [],
                workspaces: first ? workspaces() : [],
                active_workspace: global.workspace_manager.get_active_workspace_index(),
                focused_window: focus ? focus.get_id() : null,
                shell: first
                    ? (major === undefined ? 'GNOME Shell' : `GNOME Shell (Mutter ${major}.${Meta.MINOR_VERSION})`)
                    : null
            }
        });
    }

    // The connection's session, or a `Handshake required` refusal and null.
    _handshaken(connection) {
        const state = this._host.session(connection);
        if (!state) this._host.refuse(connection, REASON_HANDSHAKE_REQUIRED);
        return state ?? null;
    }

    // The session of a request that carries its epoch: a handshake-required refusal before one exists, a stale-epoch one after.
    _handshakenAt(connection, payload) {
        return this._handshaken(connection) && this._host.current(connection, payload);
    }
}
