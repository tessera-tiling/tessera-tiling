// SPDX-License-Identifier: GPL-3.0-or-later
// main.js reports, per output, the area `clientArea(MaximizeArea, output, desktop)`
// leaves after the panels, the scale exactly as KWin states it (a decimal string, never rounded),
// the primary output (first of `screenOrder`) and the output of every window. Run by
// tests/script_settle.rs with `node`, against a fake KWin.
'use strict';
const assert = require('node:assert/strict');
const { fakeBus, fakeTimers, loadMain, signal } = require('./fake_kwin.js');

function fakeOutput(name, geometry, devicePixelRatio) {
    return { name, geometry, devicePixelRatio, geometryChanged: signal(), scaleChanged: signal() };
}

function fakeWindow(id, output, normal) {
    return {
        internalId: id, normalWindow: normal, moveable: true, resizeable: true, output,
        fullScreen: false, modal: false, caption: 't', resourceClass: 'app',
        frameGeometry: { x: 0, y: 0, width: 10, height: 10 }, frameGeometryChanged: signal(),
        minimizedChanged: signal(), maximizedChanged: signal(), desktops: [],
        onAllDesktops: true, maximizeMode: 0, minimized: false,
    };
}

function boot(screens, order, windows, areas) {
    const calls = [];
    const { QTimer } = fakeTimers();
    const bus = fakeBus();
    const { pushed, dbus } = bus;
    const desktop = { id: 'd1' };
    const ws = {
        MaximizeArea: 2, WorkArea: 5,
        windowList: () => windows, desktops: [desktop], screens, screenOrder: order,
        currentDesktop: desktop, activeWindow: null,
        clientArea(option, output, on) {
            calls.push({ option, output, on });
            const area = areas.get(output.name);
            return area === undefined ? { x: NaN, y: NaN, width: NaN, height: NaN } : area;
        },
        windowAdded: signal(), windowRemoved: signal(), windowActivated: signal(),
        currentDesktopChanged: signal(), screensChanged: signal(), screenOrderChanged: signal(),
    };
    loadMain({
        console, Date, JSON, Math, Map, Set, Object, Number, String, QTimer, workspace: ws,
        callDBus: bus.callDBus,
    });
    return {
        ws, calls, desktop, pushed,
        snapshot() {
            assert.ok(dbus.Poll, 'the script is parked in Poll');
            const was = pushed.length;
            dbus.Poll(JSON.stringify({ type: 'command',
                payload: { op: 'request_snapshot_page', payload: { epoch: 7, page_index: 0 } } }));
            const push = pushed.slice(was).find((f) => f.kind === 'response');
            pushed.splice(0, was);
            return push.frame.response.payload;
        },
        events: () => pushed.filter((f) => f.kind === 'event').map((f) => f.frame.event),
    };
}

const left = fakeOutput('DP-1', { x: 0, y: 0, width: 1920, height: 1080 }, 1.25);
const right = fakeOutput('HDMI-1', { x: 1920, y: 0, width: 1280, height: 720 }, 1.5);
const first = fakeWindow('w1', left, true);
const second = fakeWindow('w2', right, true);
const dock = fakeWindow('dock', left, false);
const dialog = fakeWindow('dialog', left, false);
dialog.dialog = true;
const areas = new Map([
    ['DP-1', { x: 0, y: 32, width: 1920, height: 1048 }],   // a panel on the top edge of DP-1 only
    ['HDMI-1', { x: 1920, y: 0, width: 1280, height: 720 }],
]);

const s = boot([left, right], [right, left], [first, second, dock, dialog], areas);
const page = s.snapshot();

// The area of each output, asked for that output on the current desktop.
assert.deepEqual(page.outputs.map((o) => o.work_area), [
    { x: 0, y: 32, width: 1920, height: 1048 },
    { x: 1920, y: 0, width: 1280, height: 720 },
]);
assert.deepEqual(s.calls.map((c) => [c.option, c.output.name, c.on === s.desktop]),
    [[2, 'DP-1', true], [2, 'HDMI-1', true]]);
// The frame of the whole output stays what it was.
assert.deepEqual(page.outputs[0].geometry, { x: 0, y: 0, width: 1920, height: 1080 });

// 1.25 and 1.5 reach the daemon as the raw device pixel ratio; the daemon makes it exact.
assert.deepEqual(page.outputs.map((o) => o.scale), [1.25, 1.5]);

// The first of screenOrder is the primary; each window names its output, including docks.
assert.deepEqual(page.outputs.map((o) => o.primary), [false, true]);
assert.deepEqual(page.windows.map((w) => [w.output, w.window_type]), [[1, 'normal'], [2, 'normal'], [1, 'system'], [1, 'dialog']]);

// A window whose output the script cannot place is reported without one, never with the first.
const stray = fakeWindow('w3', fakeOutput('gone', left.geometry, 1), true);
const t = boot([left], [left], [stray], areas);
assert.equal(t.snapshot().windows[0].output, null);

// A work area KWin does not state is sent as null, never as a rectangle of one pixel.
const blank = boot([left], [left], [], new Map());
assert.equal(blank.snapshot().outputs[0].work_area, null);

// The area is read again on every change that can move it.
const u = boot([left, right], [left, right], [first], areas);
u.snapshot();
const changes = () => u.events().filter((e) => e === 'outputs_changed').length;
u.ws.screensChanged.emit();
assert.equal(changes(), 1, 'screensChanged');
left.scaleChanged.emit();
assert.equal(changes(), 2, 'scaleChanged');
right.geometryChanged.emit();
assert.equal(changes(), 3, 'geometryChanged');
u.ws.screenOrderChanged.emit();
assert.equal(changes(), 4, 'screenOrderChanged');
// A panel is a window that is no normal one: its arrival and departure move the area.
u.ws.windowAdded.emit(dock);
assert.equal(changes(), 5, 'a dock appeared');
u.ws.windowRemoved.emit(dock);
assert.equal(changes(), 6, 'a dock went');

// KWin hands scripts the output rectangle already rotated and scaled
// (KWin v6.8.2 src/core/output.cpp:637, `transform.map(modeSize) / scale`) and exposes no
// transform property, so main.js passes it through: swapping 90/270 here would rotate twice.
// The `transform` field below (KWin's Rotate90 = 1, Rotate270 = 3) must stay unread.
const portrait = fakeOutput('DP-2', { x: 0, y: 0, width: 720, height: 1280 }, 1);
portrait.transform = 1;
const tall = fakeOutput('DP-3', { x: 720, y: 0, width: 1440, height: 2560 }, 1.5); // 3840x2160 @270, 1.5
tall.transform = 3;
const rotated = boot([portrait, tall], [portrait, tall], [], new Map([
    ['DP-2', { x: 0, y: 0, width: 720, height: 1248 }],
    ['DP-3', { x: 720, y: 0, width: 1440, height: 2560 }],
]));
const r = rotated.snapshot();
assert.deepEqual(r.outputs.map((o) => o.geometry), [
    { x: 0, y: 0, width: 720, height: 1280 },
    { x: 720, y: 0, width: 1440, height: 2560 },
]);
assert.deepEqual(r.outputs.map((o) => o.work_area), [
    { x: 0, y: 0, width: 720, height: 1248 },
    { x: 720, y: 0, width: 1440, height: 2560 },
]);
assert.deepEqual(r.outputs.map((o) => o.scale), [1, 1.5], 'rotation leaves the scale');

// Rotating at runtime: KWin changes the rectangle and emits geometryChanged (output.cpp:655);
// the script announces it and the next snapshot reads the rotated rectangle.
const spin = fakeOutput('DP-4', { x: 0, y: 0, width: 1920, height: 1080 }, 1);
const v = boot([spin], [spin], [], new Map());
assert.deepEqual(v.snapshot().outputs[0].geometry, { x: 0, y: 0, width: 1920, height: 1080 });
spin.geometry = { x: 0, y: 0, width: 1080, height: 1920 };
spin.transform = 1;
spin.geometryChanged.emit();
assert.equal(v.events().filter((e) => e === 'outputs_changed').length, 1, 'rotation is announced');
assert.deepEqual(v.snapshot().outputs[0].geometry, { x: 0, y: 0, width: 1080, height: 1920 });

console.log('geometry: ok');
