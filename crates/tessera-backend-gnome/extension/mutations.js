// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (c) 2026 Tessera contributors. This file is licensed under the GNU General Public
// License, version 2 or (at your option) any later version; see LICENSE in this directory.
/**
 * The commands that change the Shell: move/resize, focus, workspace activation, window to workspace, window state.
 * Every one makes its request and answers `operation_outcome` at once with the state the Shell reports right then,
 * never with what was asked: a change the Shell has not shown yet, or refuses, is reported as it is. The daemon waits
 * for it to settle and judges it.
 *
 * `host` is the extension's session: `checked(connection, payload)` (the session of a payload that carries its epoch,
 * else a stale-epoch denial and null), `deny(connection, operationId, reason)` and `send(connection, frame)`.
 */

import Meta from 'gi://Meta';

import { isPinned, notePin, sizeLimit } from './inspection.js';
import { POLICY } from './policy.js';

const REASON_WINDOW_NOT_FOUND = POLICY.reasons.window_not_found;
const REASON_WORKSPACE_NOT_FOUND = POLICY.reasons.workspace_not_found;

const rectOf = (r) => ({ x: r.x, y: r.y, width: r.width, height: r.height });

// `size` within the minimum and maximum the window declares; an axis of 0 has no limit.
function withinLimits(win, size) {
    const [minWidth, minHeight] = sizeLimit(win, 'get_min_size', false) ?? [0, 0];
    const [maxWidth, maxHeight] = sizeLimit(win, 'get_max_size', true) ?? [0, 0];
    return {
        width: Math.max(minWidth, Math.min(size.width, maxWidth || Infinity)),
        height: Math.max(minHeight, Math.min(size.height, maxHeight || Infinity)),
    };
}

export class Mutations {
    constructor(host) {
        this._host = host;
    }

    handleMoveResize(connection, payload) {
        this._withWindow(connection, payload, (win) => {
            const target = payload.frame;
            // Mutter ignores a frame request for a maximized window.
            if (POLICY.geometry.unmaximize_before_move && (win.maximized_horizontally || win.maximized_vertically)) win.unmaximize();
            // Mutter drops the position when it fits the size to what the window accepts. An X11 window has its frame
            // when the request returns, so it is moved once more; a Wayland window is asked for the fitted size.
            const x11 = win.get_client_type() === Meta.WindowClientType.X11;
            const { width, height } = x11 ? target : withinLimits(win, target);
            win.move_resize_frame(true, target.x, target.y, width, height);
            if (x11) {
                const { x, y } = win.get_frame_rect();
                if (x !== target.x || y !== target.y) win.move_frame(true, target.x, target.y);
            }
            this._answer(connection, payload.operation_id, { observed_frame: rectOf(win.get_frame_rect()) });
        });
    }

    handleFocusWindow(connection, payload) {
        this._withWindow(connection, payload, (win) => {
            const read = () => ({ kind: 'focus', window_id: global.display.get_focus_window()?.get_id() ?? null });
            const was = read().window_id === win.get_id();
            win.activate(global.get_current_time());
            this._answerState(connection, payload.operation_id, read(), was);
        });
    }

    handleActivateWorkspace(connection, payload) {
        if (!this._host.checked(connection, payload)) return;
        const manager = global.workspace_manager;
        const ws = manager.get_workspace_by_index(payload.workspace_id);
        if (!ws) {
            this._host.deny(connection, payload.operation_id, REASON_WORKSPACE_NOT_FOUND);
            return;
        }
        const was = manager.get_active_workspace_index() === payload.workspace_id;
        ws.activate(global.get_current_time());
        this._answerState(connection, payload.operation_id,
            { kind: 'workspace', workspace_id: manager.get_active_workspace_index() }, was);
    }

    handleMoveToWorkspace(connection, payload) {
        this._withWindow(connection, payload, (win) => {
            if (!global.workspace_manager.get_workspace_by_index(payload.workspace_id)) {
                this._host.deny(connection, payload.operation_id, REASON_WORKSPACE_NOT_FOUND);
                return;
            }
            const read = () => {
                const ws = win.get_workspace();
                return {
                    kind: 'window_workspaces',
                    workspace_ids: win.is_on_all_workspaces() || !ws ? [] : [ws.index()]
                };
            };
            const reached = (s) => s.workspace_ids.length === 1 && s.workspace_ids[0] === payload.workspace_id;
            const was = reached(read());
            win.change_workspace_by_index(payload.workspace_id, false);
            notePin(win, false); // Mutter unpins a window it sends to one workspace
            this._answerState(connection, payload.operation_id, read(), was);
        });
    }

    // Pin/unpin read back `isPinned`; maximize/unmaximize/minimize read back the
    // Meta.Window flags (GNOME 49+: maximize() takes no flags); enter/exit fullscreen read back
    // `is_fullscreen()` after `make_fullscreen()`/`unmake_fullscreen()`. Other actions are unsupported.
    handleSetWindowState(connection, payload) {
        this._withWindow(connection, payload, (win) => {
            const windowState = () => ({
                kind: 'window_state',
                maximized: win.maximized_horizontally && win.maximized_vertically,
                minimized: win.minimized
            });
            const fullscreenState = () => ({
                kind: 'fullscreen',
                fullscreen: win.is_fullscreen()
            });
            const goals = {
                maximize: [() => win.maximize(), (s) => s.maximized, windowState],
                unmaximize: [() => win.unmaximize(), (s) => !s.maximized, windowState],
                minimize: [() => win.minimize(), (s) => s.minimized, windowState],
                enter_fullscreen: [() => win.make_fullscreen(), (s) => s.fullscreen, fullscreenState],
                exit_fullscreen: [() => win.unmake_fullscreen(), (s) => !s.fullscreen, fullscreenState]
            };
            const goal = goals[payload.action];
            if (goal) {
                const [act, reached, read] = goal;
                const was = reached(read());
                act();
                this._answerState(connection, payload.operation_id, read(), was);
                return;
            }
            if (payload.action !== 'pin_sticky' && payload.action !== 'unpin_sticky') {
                this._host.send(connection, {
                    type: 'operation_outcome',
                    payload: {
                        status: 'unsupported',
                        detail: { operation_id: payload.operation_id, reason: `Unsupported window state action: ${payload.action}` }
                    }
                });
                return;
            }
            const sticky = payload.action === 'pin_sticky';
            const was = isPinned(win) === sticky;
            if (sticky) win.stick(); else win.unstick();
            notePin(win, sticky);
            this._answerState(connection, payload.operation_id,
                { kind: 'sticky', on_all_workspaces: isPinned(win) }, was);
        });
    }

    // Epoch check and window lookup shared by the window commands; `run(win)` makes the request.
    _withWindow(connection, payload, run) {
        if (!this._host.checked(connection, payload)) return;
        const actor = global.get_window_actors().find(a => a.meta_window && a.meta_window.get_id() === payload.window_id);
        if (!actor || !actor.meta_window) {
            this._host.deny(connection, payload.operation_id, REASON_WINDOW_NOT_FOUND);
            return;
        }
        run(actor.meta_window);
    }

    // `unchanged`: the state already held before the request, so nothing was changed.
    _answerState(connection, operationId, observed, unchanged) {
        this._answer(connection, operationId, { observed_state: observed, unchanged });
    }

    _answer(connection, operationId, detail) {
        this._host.send(connection, {
            type: 'operation_outcome',
            payload: { status: 'applied', detail: { operation_id: operationId, ...detail } }
        });
    }
}
