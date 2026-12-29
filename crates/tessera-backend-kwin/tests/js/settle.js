// SPDX-License-Identifier: GPL-3.0-or-later
// main.js answers a move or a resize at once with the frame it reads back, against a fake KWin.
// Run by tests/script_settle.rs with `node`; exits non-zero on the first failed assertion.
'use strict';
const assert = require('node:assert/strict');
const { fakeBus, fakeTimers, loadMain, signal } = require('./fake_kwin.js');

// A window whose frame changes only when the test says the client acked.
function fakeWindow(frame, onWrite) {
    let current = frame;
    const w = {
        internalId: 'w1', normalWindow: true, moveable: true, resizeable: true,
        minimized: false, fullScreen: false, modal: false, desktops: [], caption: 't',
        resourceClass: 'app', frameGeometryChanged: signal(),
        minSize: { width: 0, height: 0 }, maxSize: { width: 16384, height: 16384 },
        get clientGeometry() { return current; },
        get frameGeometry() { return current; },
        set frameGeometry(target) { onWrite(w, target, (next) => { current = next; w.frameGeometryChanged.emit(); }); },
        setFrame(next) { current = next; },
    };
    return w;
}

// Boots main.js against a fake workspace; returns the Push frames the script sent.
function boot(win) {
    const { timers, QTimer } = fakeTimers();
    const bus = fakeBus();
    loadMain({
        console, Date, JSON, Math, Map, Object, QTimer,
        workspace: {
            windowList: () => [win], desktops: [], currentDesktop: null, activeWindow: null, screens: [],
            windowAdded: signal(), windowRemoved: signal(), windowActivated: signal(),
            currentDesktopChanged: signal(), screensChanged: signal(),
        },
        callDBus: bus.callDBus,
    });
    const { pushed, dbus } = bus;
    const session = {
        pushed, timers,
        // Hands the script a command as the answer to its parked Poll.
        command(op, payload) {
            const cb = dbus.Poll;
            assert.ok(cb, 'the script is parked in Poll');
            cb(JSON.stringify({ type: 'command', payload: { op, payload } }));
        },
        // The command responses (not events) the script pushed.
        responses: () => pushed.filter((f) => f.kind === 'response').map((f) => f.frame.response),
    };
    // A snapshot first: it is what gives the window its wire id.
    session.command('request_snapshot_page', { epoch: 7, page_index: 0 });
    pushed.length = 0;
    return session;
}

const target = { x: 10, y: 20, width: 800, height: 600 };
const start = { x: 0, y: 0, width: 400, height: 300 };
const moveResize = { epoch: 7, operation_id: 5, window_id: 1, frame: target };

function observed(response) {
    assert.equal(response.type, 'operation_outcome');
    return response.payload.detail.observed_frame;
}

// 1. A resize the client has not acked is answered at once with the frame it has; the ack that
// follows reaches the daemon as a frame-changed event, which is where the daemon's wait ends.
{
    let ack;
    const win = fakeWindow(start, (w, t, settle) => { ack = () => settle(t); });
    const s = boot(win);
    s.command('move_resize_window', moveResize);
    const [r] = s.responses();
    assert.equal(r.payload.status, 'applied');
    assert.deepEqual({ ...observed(r) }, start, 'the frame is what the window has, never the request');
    ack();
    const frames = s.pushed.filter((f) => f.kind === 'event' && f.frame.event === 'window_frame_changed');
    assert.equal(frames.length, 1);
    assert.deepEqual({ ...frames[0].frame.payload.frame }, target);
    assert.equal(s.responses().length, 1, 'one answer per command');
}

// 2. The script holds no settle timer: the daemon owns every deadline.
{
    const win = fakeWindow(start, () => {});
    const s = boot(win);
    s.command('move_resize_window', moveResize);
    assert.equal(s.responses().length, 1);
    assert.equal(s.timers.length, 1, 'the only timer is the Hello retry');
}

// 3. A change KWin applies at once (a move) is answered at once, with the frame read back.
{
    const win = fakeWindow(start, (w) => { w.setFrame({ x: 10, y: 20, width: 400, height: 300 }); });
    const s = boot(win);
    s.command('move_resize_window', { ...moveResize, frame: { x: 10, y: 20, width: 400, height: 300 } });
    const [r] = s.responses();
    assert.deepEqual(observed(r), { x: 10, y: 20, width: 400, height: 300 });
}

// 4. X11: the frame equals the request at once and is answered at once; a later correction by the
// client arrives as a frame-changed event the daemon judges.
{
    const win = fakeWindow(start, (w, t) => { w.setFrame(t); });
    const s = boot(win);
    s.command('move_resize_window', moveResize);
    assert.deepEqual({ ...observed(s.responses()[0]) }, target);
}


// 6. KWin does not clamp a script-set size: main.js writes the size inside the client's bounds.
{
    let written;
    const win = fakeWindow(start, (w, t) => { written = t; });
    win.minSize = { width: 300, height: 200 };
    win.maxSize = { width: 500, height: 400 };
    const s = boot(win);
    s.command('move_resize_window', { ...moveResize, frame: { x: 0, y: 0, width: 100, height: 900 } });
    // `written` is an object literal of main.js's vm realm: strict equality would compare prototypes.
    assert.deepEqual({ ...written }, { x: 0, y: 0, width: 300, height: 400 });
}

// A maximum of 0, or of 16384 and above, limits nothing on that axis.
{
    let written;
    const win = fakeWindow(start, (w, t) => { written = t; });
    win.maxSize = { width: 0, height: 20000 };
    const s = boot(win);
    s.command('move_resize_window', { ...moveResize, frame: { x: 0, y: 0, width: 800, height: 20500 } });
    assert.deepEqual({ ...written }, { x: 0, y: 0, width: 800, height: 20500 });
}

// The snapshot reports a maximum below 16384 and sends one of 16384 as unlimited.
{
    const win = fakeWindow(start, () => {});
    win.maxSize = { width: 16383, height: 16384 };
    const s = boot(win);
    s.command('request_snapshot_page', { epoch: 7, page_index: 0 });
    assert.deepEqual([...s.responses()[0].payload.windows[0].max_size], [16383, 0]);
}

{
    const frame = { x: 0, y: 0, width: 500, height: 528 };
    const client = { x: 0, y: 28, width: 500, height: 500 };
    const win = fakeWindow(frame, () => {});
    Object.defineProperty(win, 'clientGeometry', { get: () => client });
    const s = boot(win);
    s.command('request_snapshot_page', { epoch: 7, page_index: 0 });
    assert.deepEqual({ ...s.responses()[0].payload.windows[0].client_rect }, client);
}

// A repeated hide writes the border once and answers that nothing changed.
{
    const win = fakeWindow(start, () => {});
    let noBorder = false;
    let writes = 0;
    Object.defineProperty(win, 'noBorder', {
        get: () => noBorder,
        set: next => { writes += 1; noBorder = next; win.decorationChanged.emit(); },
    });
    Object.defineProperty(win, 'clientGeometry', {
        get: () => (noBorder ? start : { ...start, height: start.height - 28 }),
    });
    win.decorationChanged = signal();
    const s = boot(win);
    const hide = { epoch: 7, operation_id: 5, window_id: 1, hidden: true };
    s.command('set_window_decoration', hide);
    s.command('set_window_decoration', { ...hide, operation_id: 6 });
    assert.equal(writes, 1);
    assert.deepEqual(s.responses().map(r => r.payload.detail.unchanged), [false, true]);
}

// 7. A full-screen window is refused with its own reason and nothing is written.
{
    let wrote = false;
    const win = fakeWindow(start, () => { wrote = true; });
    win.fullScreen = true;
    const s = boot(win);
    s.command('move_resize_window', moveResize);
    const [r] = s.responses();
    assert.equal(r.payload.status, 'denied');
    assert.equal(r.payload.detail.reason, 'window_fullscreen');
    assert.equal(wrote, false);
}

// 8. A resize on a non-resizable window whose min/max equal its frame is denied as window_fixed,
//    while a pure move on the same window is allowed when moveable.
{
    let writes = [];
    const fixedFrame = { x: 100, y: 80, width: 400, height: 328 };
    const win = {
        internalId: 'w_fixed', normalWindow: true, moveable: true, resizeable: false,
        minimized: false, fullScreen: false, modal: false, desktops: [], caption: 't',
        resourceClass: 'app', frameGeometryChanged: signal(),
        minSize: { width: 400, height: 300 }, maxSize: { width: 400, height: 300 },
        get clientGeometry() { return { x: fixedFrame.x, y: fixedFrame.y, width: 400, height: 300 }; },
        get frameGeometry() { return fixedFrame; },
        set frameGeometry(target) { writes.push(target); },
    };
    const s = boot(win);
    s.command('move_resize_window', {
        epoch: 7, operation_id: 1, window_id: 1,
        frame: { x: 100, y: 80, width: 500, height: 408 },
    });
    const grow = s.responses().at(-1);
    assert.equal(grow.payload.status, 'denied');
    assert.equal(grow.payload.detail.reason, 'window is fixed');
    assert.equal(writes.length, 0);

    s.command('move_resize_window', {
        epoch: 7, operation_id: 2, window_id: 1,
        frame: { x: 140, y: 110, width: 400, height: 328 },
    });
    const moved = s.responses().at(-1);
    assert.equal(moved.payload.status, 'applied');
    assert.deepEqual({ ...writes[0] }, { x: 140, y: 110, width: 400, height: 328 });
}

// 9. A pure move preserves the window's current size even when current is below min + extra.
{
    let written;
    const win = {
        internalId: 'w_move', normalWindow: true, moveable: true, resizeable: false,
        minimized: false, fullScreen: false, modal: false, desktops: [], caption: 't',
        resourceClass: 'app', frameGeometryChanged: signal(),
        minSize: { width: 500, height: 400 }, maxSize: { width: 500, height: 400 },
        get clientGeometry() { return { x: 70, y: 0, width: 500, height: 398 }; },
        get frameGeometry() { return { x: 70, y: 0, width: 500, height: 426 }; },
        set frameGeometry(target) { written = target; },
    };
    const s = boot(win);
    s.command('move_resize_window', {
        epoch: 7, operation_id: 3, window_id: 1,
        frame: { x: 110, y: 30, width: 500, height: 426 },
    });
    assert.deepEqual({ ...written }, { x: 110, y: 30, width: 500, height: 426 });
    assert.equal(s.responses().at(-1).payload.status, 'applied');
}

console.log('settle: ok');
