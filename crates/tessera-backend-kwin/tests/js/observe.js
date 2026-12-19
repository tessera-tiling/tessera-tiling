// SPDX-License-Identifier: GPL-3.0-or-later
// main.js answers focus / workspace / move-to-workspace / sticky with the state it reads
// back from KWin, never with what was asked, at once: the daemon owns every deadline and judges the
// changes the script reports after. Run by tests/script_settle.rs with `node`.
'use strict';
const assert = require('node:assert/strict');
const { fakeBus, fakeTimers, loadMain, signal } = require('./fake_kwin.js');

// `refuse`: the desktops property ignores the write, as a window that cannot change does.
function fakeWindow(id, refuse) {
    let desktops = [];
    let minimized = false;
    let maximizeMode = 0;
    const win = {
        internalId: id, normalWindow: true, moveable: true, resizeable: true,
        fullScreen: false, modal: false, caption: 't', resourceClass: 'app', pid: 4242,
        frameGeometry: { x: 0, y: 0, width: 10, height: 10 }, frameGeometryChanged: signal(),
        minimizedChanged: signal(), maximizedChanged: signal(), refuseState: false,
        get desktops() { return desktops; },
        set desktops(next) { if (!refuse) { desktops = next; } },
        get onAllDesktops() { return desktops.length === 0; },
        // KWin MaximizeMode: vertical 1 | horizontal 2 (full = 3).
        get maximizeMode() { return maximizeMode; },
        setMaximize(vertically, horizontally) {
            if (!win.refuseState) { maximizeMode = (vertically ? 1 : 0) | (horizontally ? 2 : 0); win.maximizedChanged.emit(); }
        },
        get minimized() { return minimized; },
        set minimized(next) { if (!win.refuseState) { minimized = next; win.minimizedChanged.emit(); } },
    };
    return win;
}

// `opts.refuseFocus` / `opts.refuseDesktop` make workspace ignore the write.
function boot(windows, desktops, opts) {
    const { timers, QTimer, fire } = fakeTimers();
    const bus = fakeBus();
    const { pushed, dbus } = bus;
    let current = desktops.at(0);
    let active = null;
    const ws = {
        windowList: () => windows, desktops, screens: [],
        get currentDesktop() { return current; },
        set currentDesktop(d) { if (!opts.refuseDesktop) { current = d; } },
        get activeWindow() { return active; },
        set activeWindow(w) { if (!opts.refuseFocus) { active = w; } },
        windowAdded: signal(), windowRemoved: signal(), windowActivated: signal(),
        currentDesktopChanged: signal(), screensChanged: signal(),
    };
    loadMain({ console, Date, JSON, Math, Map, Object, QTimer, workspace: ws, callDBus: bus.callDBus });
    const s = {
        ws, timers,
        // Lands the focus the way KWin does once the window takes it.
        grantFocus(w) { active = w; ws.windowActivated.emit(); },
        command(op, payload) {
            assert.ok(dbus.Poll, 'the script is parked in Poll');
            dbus.Poll(JSON.stringify({ type: 'command', payload: { op, payload } }));
        },
        responses: () => pushed.filter((f) => f.kind === 'response').map((f) => f.frame.response),
        // The state changes the script reported after answering, for the daemon to judge.
        observations: () => pushed
            .filter((f) => f.kind === 'event' && f.frame.event === 'operation_observed')
            .map((f) => f.frame.payload),
        fire,
    };
    s.command('request_snapshot_page', { epoch: 7, page_index: 0 });
    pushed.length = 0;
    return s;
}

function state(response) {
    assert.equal(response.type, 'operation_outcome');
    assert.equal(response.payload.status, 'applied');
    return response.payload.detail.observed_state;
}

const d1 = { id: 'd1' };
const d2 = { id: 'd2' };

// focus: the window KWin reports as active, answered at once when it took the focus.
{
    const s = boot([fakeWindow('w1')], [d1, d2], {});
    s.command('focus_window', { epoch: 7, operation_id: 1, window_id: 1 });
    assert.deepEqual(state(s.responses()[0]), { kind: 'focus', window_id: 1 });
}
// focus refused: answered at once with the window KWin has focused (none); no timer is armed.
{
    const s = boot([fakeWindow('w1')], [d1, d2], { refuseFocus: true });
    s.command('focus_window', { epoch: 7, operation_id: 1, window_id: 1 });
    assert.deepEqual(state(s.responses()[0]), { kind: 'focus', window_id: null });
    assert.equal(s.timers.length, 1, 'the only timer is the Hello retry');
}
// focus that lands late: answered at once, then the change is reported as an observation of
// that command; the next command releases the listener.
{
    const win = fakeWindow('w1');
    const s = boot([win], [d1, d2], { refuseFocus: true });
    const before = s.ws.windowActivated.count();
    s.command('focus_window', { epoch: 7, operation_id: 1, window_id: 1 });
    assert.deepEqual(state(s.responses()[0]), { kind: 'focus', window_id: null });
    s.grantFocus(win);
    assert.equal(s.responses().length, 1, 'one answer per command');
    const [seen] = s.observations();
    assert.equal(seen.operation_id, 1);
    assert.deepEqual({ ...seen.observed }, { kind: 'focus', window_id: 1 });
    s.command('activate_workspace', { epoch: 7, operation_id: 2, workspace_id: 1 });
    assert.equal(s.ws.windowActivated.count(), before, 'the focus listener is released');
}
// activate_workspace: the current desktop, 1-based.
{
    const s = boot([fakeWindow('w1')], [d1, d2], {});
    s.command('activate_workspace', { epoch: 7, operation_id: 2, workspace_id: 2 });
    assert.deepEqual(state(s.responses()[0]), { kind: 'workspace', workspace_id: 2 });
}
{
    const s = boot([fakeWindow('w1')], [d1, d2], { refuseDesktop: true });
    s.command('activate_workspace', { epoch: 7, operation_id: 2, workspace_id: 2 });
    assert.deepEqual(state(s.responses()[0]), { kind: 'workspace', workspace_id: 1 });
}
// move_window_to_workspace: every desktop the window is on; refused leaves [] (all desktops).
{
    const s = boot([fakeWindow('w1')], [d1, d2], {});
    s.command('move_window_to_workspace', { epoch: 7, operation_id: 3, window_id: 1, workspace_id: 2 });
    assert.deepEqual(state(s.responses()[0]), { kind: 'window_workspaces', workspace_ids: [2] });
}
{
    const s = boot([fakeWindow('w1', true)], [d1, d2], {});
    s.command('move_window_to_workspace', { epoch: 7, operation_id: 3, window_id: 1, workspace_id: 2 });
    assert.deepEqual(state(s.responses()[0]), { kind: 'window_workspaces', workspace_ids: [] });
}
// sticky: onAllDesktops read back after unpin / pin.
{
    const s = boot([fakeWindow('w1')], [d1, d2], {});
    s.command('set_window_state', { epoch: 7, operation_id: 4, window_id: 1, action: 'unpin_sticky' });
    assert.deepEqual(state(s.responses()[0]), { kind: 'sticky', on_all_workspaces: false });
    s.command('set_window_state', { epoch: 7, operation_id: 5, window_id: 1, action: 'pin_sticky' });
    assert.deepEqual(state(s.responses()[1]), { kind: 'sticky', on_all_workspaces: true });
}
{
    const s = boot([fakeWindow('w1', true)], [d1, d2], {});
    s.command('set_window_state', { epoch: 7, operation_id: 4, window_id: 1, action: 'unpin_sticky' });
    assert.deepEqual(state(s.responses()[0]), { kind: 'sticky', on_all_workspaces: true }, 'the refused unpin is still sticky');
}
// maximize / unmaximize / minimize: the state KWin reports after the change, never the request.
{
    const s = boot([fakeWindow('w1')], [d1, d2], {});
    s.command('set_window_state', { epoch: 7, operation_id: 6, window_id: 1, action: 'maximize' });
    assert.deepEqual(state(s.responses()[0]), { kind: 'window_state', maximized: true, minimized: false });
    s.command('set_window_state', { epoch: 7, operation_id: 7, window_id: 1, action: 'unmaximize' });
    assert.deepEqual(state(s.responses()[1]), { kind: 'window_state', maximized: false, minimized: false });
    s.command('set_window_state', { epoch: 7, operation_id: 8, window_id: 1, action: 'minimize' });
    assert.deepEqual(state(s.responses()[2]), { kind: 'window_state', maximized: false, minimized: true });
    assert.equal(s.responses()[0].payload.detail.unchanged, false);
}
// An already maximized window: answered at once, flagged unchanged.
{
    const win = fakeWindow('w1');
    win.setMaximize(true, true);
    const s = boot([win], [d1, d2], {});
    s.command('set_window_state', { epoch: 7, operation_id: 6, window_id: 1, action: 'maximize' });
    assert.equal(s.responses()[0].payload.detail.unchanged, true);
}
// A refused maximize is answered at once with the state KWin still has; nothing is reported after.
{
    const win = fakeWindow('w1');
    win.refuseState = true;
    const s = boot([win], [d1, d2], {});
    s.command('set_window_state', { epoch: 7, operation_id: 6, window_id: 1, action: 'maximize' });
    assert.deepEqual(state(s.responses()[0]), { kind: 'window_state', maximized: false, minimized: false });
    assert.equal(s.observations().length, 0);
}
// A maximize KWin applies later: answered at once with the state before it lands, then the landed
// state is reported as an observation; the next command releases the listener.
{
    const win = fakeWindow('w1');
    const apply = win.setMaximize;
    win.setMaximize = function () {};
    const s = boot([win], [d1, d2], {});
    s.command('set_window_state', { epoch: 7, operation_id: 6, window_id: 1, action: 'maximize' });
    assert.deepEqual(state(s.responses()[0]), { kind: 'window_state', maximized: false, minimized: false });
    apply(true, true);
    const [seen] = s.observations();
    assert.equal(seen.operation_id, 6);
    assert.deepEqual({ ...seen.observed }, { kind: 'window_state', maximized: true, minimized: false });
    s.command('activate_workspace', { epoch: 7, operation_id: 7, workspace_id: 1 });
    assert.equal(win.maximizedChanged.count(), 0, 'the listener is released');
}
// A window that is already the focus: answered at once, flagged unchanged.
{
    const win = fakeWindow('w1');
    const s = boot([win], [d1, d2], {});
    s.grantFocus(win);
    s.command('focus_window', { epoch: 7, operation_id: 1, window_id: 1 });
    assert.equal(s.responses()[0].payload.detail.unchanged, true);
}

// snapshot: a window reports the process that owns it (Window.pid), null where KWin has none.
{
    const withPid = fakeWindow('w1');
    const noPid = Object.assign(fakeWindow('w2'), { pid: -1 });
    const s = boot([withPid, noPid], [d1], {});
    s.command('request_snapshot_page', { epoch: 7, page_index: 0 });
    const page = s.responses().pop();
    assert.deepEqual(page.payload.windows.map((w) => w.pid), [4242, null]);
}

// KWin disables resizing during fullscreen, so the snapshot has no fixed-size fact.
{
    const win = Object.assign(fakeWindow('w1'), { fullScreen: true, resizeable: false });
    const s = boot([win], [d1], {});
    s.command('request_snapshot_page', { epoch: 7, page_index: 0 });
    const fullscreen = s.responses().pop().payload.windows[0].state;
    assert.equal(fullscreen.fullscreen, true);
    assert.equal(fullscreen.fixed_size, null);

    win.fullScreen = false;
    s.command('request_snapshot_page', { epoch: 7, page_index: 0 });
    const windowed = s.responses().pop().payload.windows[0].state;
    assert.equal(windowed.fullscreen, false);
    assert.equal(windowed.fixed_size, true);
}

// snapshot: a window reports every desktop it is on, 1-based and in order; [] is every desktop.
{
    const onBoth = fakeWindow('w1');
    onBoth.desktops = [d1, d2];
    const onSecond = fakeWindow('w2');
    onSecond.desktops = [d2];
    const pinned = fakeWindow('w3');
    const s = boot([onBoth, onSecond, pinned], [d1, d2], {});
    s.command('request_snapshot_page', { epoch: 7, page_index: 0 });
    const page = s.responses().pop();
    assert.deepEqual(page.payload.windows.map((w) => w.workspaces), [[1, 2], [2], []]);
}

// a watched window KWin deleted: disconnecting from its signals throws in KWin, and the next state
// command is still answered (a throw here left the daemon's command unanswered: the session dropped).
{
    const w1 = fakeWindow('w1');
    const s = boot([w1, fakeWindow('w2')], [d1], {});
    s.command('set_window_state', { epoch: 7, operation_id: 4, window_id: 1, action: 'minimize' });
    const deleted = () => { throw new Error('Function.prototype.disconnect: cannot disconnect from deleted QObject'); };
    w1.minimizedChanged.disconnect = deleted;
    w1.maximizedChanged.disconnect = deleted;
    s.command('set_window_state', { epoch: 7, operation_id: 5, window_id: 2, action: 'minimize' });
    assert.deepEqual(state(s.responses()[1]), { kind: 'window_state', maximized: false, minimized: true });
}

console.log('observe: ok');
