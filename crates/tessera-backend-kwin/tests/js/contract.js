// SPDX-License-Identifier: GPL-3.0-or-later
// Runs main.js against a fake KWin for the scenarios tests/script_contract.rs sends on stdin
// (`[{ world, commands }]`, each command in its wire form) and prints, per scenario, the Hello
// the script sent and the responses it pushed. The Rust test decodes them with the daemon's
// own types. `world`: `plain`, `framed` (decorated by KWin), `fixed` (size pinned), `fullscreen`, `clientside` (draws its own
// title bar: no server decoration, though KWin accepts a `noBorder` write) or `bare` (starts without a border); every world
// has two outputs, one at 1.25 and one without a pixel ratio, and a window on desktop 1 of 2.
'use strict';
const assert = require('node:assert/strict');
const { fakeBus, fakeTimers, loadMain, signal } = require('./fake_kwin.js');

function fakeWindow(world, desktops) {
    let frame = { x: 0, y: 0, width: 10, height: 10 };
    let owned = desktops.slice(0, 1);
    let minimized = false;
    let fullScreen = world === 'fullscreen';
    const fullyMaximized = world === 'maximized-full';
    let maximizeMode = world === 'maximized-horizontal' ? 1 : world === 'maximized-vertical' ? 2 : fullyMaximized ? 3 : 0;
    const restoreFrame = frame;
    if (fullyMaximized) frame = { x: 0, y: 0, width: 100, height: 100 };
    let noBorder = world === 'bare';
    const win = {
        internalId: 'w1', normalWindow: true, moveable: true, resizeable: world !== 'fixed',
        modal: false, caption: 't', resourceClass: 'app', transient: false, transientFor: null,
        pid: 4242, minSize: { width: 0, height: 0 }, maxSize: { width: 16384, height: 16384 },
        frameGeometryChanged: signal(), minimizedChanged: signal(), maximizedChanged: signal(),
        fullScreenChanged: signal(),
        desktopsChanged: signal(), onAllDesktopsChanged: signal(), decorationChanged: signal(),
        // a server-side decoration makes the frame larger than the client area
        get clientGeometry() {
            return world === 'framed' && !noBorder ? { ...frame, height: frame.height - 1 } : frame;
        },
        get frameGeometry() { return frame; },
        set frameGeometry(target) { if (maximizeMode === 0) frame = target; },
        get desktops() { return owned; },
        set desktops(next) { owned = next; win.desktopsChanged.emit(); },
        get onAllDesktops() { return owned.length === 0; },
        get maximizeMode() { return maximizeMode; },
        setMaximize(vertically, horizontally) {
            maximizeMode = (vertically ? 1 : 0) | (horizontally ? 2 : 0);
            if (fullyMaximized && maximizeMode === 0) frame = restoreFrame;
            win.maximizedChanged.emit();
        },
        get minimized() { return minimized; },
        set minimized(next) { minimized = next; win.minimizedChanged.emit(); },
        get fullScreen() { return fullScreen; },
        set fullScreen(next) { fullScreen = next; win.fullScreenChanged.emit(); },
        get noBorder() { return noBorder; },
        set noBorder(next) {
            if (world === 'fullscreen') {
                return;
            }
            noBorder = next;
            win.decorationChanged.emit();
        },
    };
    return win;
}

function fakeOutput(name, devicePixelRatio) {
    const geometry = { x: 0, y: 0, width: 100, height: 100 };
    return { name, geometry, devicePixelRatio, geometryChanged: signal(), scaleChanged: signal() };
}

function run({ world, commands }) {
    const { QTimer, fire } = fakeTimers();
    const bus = fakeBus();
    const desktops = [{ id: 'd1' }, { id: 'd2' }];
    const win = fakeWindow(world, desktops);
    const screens = world === 'no-screens' ? [] : world === 'one-screen'
        ? [fakeOutput('A', undefined)] : [fakeOutput('A', 1.25), fakeOutput('B', undefined)];
    let current = desktops.at(0);
    let active = null;
    const ws = {
        MaximizeArea: 2, windowList: () => screens.length ? [win] : [], desktops, screens,
        screenOrder: world === 'screen-order' ? [screens[1], screens[0]]
            : world === 'no-screen-order' ? null : world === 'empty-screen-order' ? [] : screens,
        clientArea: (option, output) => output.geometry,
        cursorPos: { x: 640, y: -12 },
        get currentDesktop() { return current; },
        set currentDesktop(d) { current = d; ws.currentDesktopChanged.emit(); },
        get activeWindow() { return active; },
        set activeWindow(w) { active = w; ws.windowActivated.emit(); },
        windowAdded: signal(), windowRemoved: signal(), windowActivated: signal(),
        currentDesktopChanged: signal(), screensChanged: signal(), screenOrderChanged: signal(),
    };
    loadMain({
        console, Date, JSON, Math, Map, Set, Object, Number, String, QTimer, workspace: ws,
        callDBus: bus.callDBus,
        registerShortcut: () => {},
    });
    const send = (command) => {
        assert.ok(bus.dbus.Poll, 'the script is parked in Poll');
        bus.dbus.Poll(JSON.stringify({ type: 'command', payload: command }));
        fire();
    };
    // Gives the window its wire id (1) before any command names it.
    send({ op: 'request_snapshot_page', payload: { epoch: 7, page_index: 0 } });
    bus.pushed.length = 0;
    commands.forEach(send);
    return {
        hello: bus.calls.find((c) => c.method === 'Hello').frame,
        responses: bus.pushed.filter((f) => f.kind === 'response').map((f) => f.frame.response),
    };
}

const input = JSON.parse(require('node:fs').readFileSync(0, 'utf8'));
process.stdout.write(JSON.stringify(input.map(run)));
