// move_resize_window: loads the shipped extension.js unmodified against fake Shell objects and checks that the
// answer is sent at once with the frame the Shell reports right after the request, never the frame that was asked
// for (a move Mutter has not applied yet, or never applies, is reported as it is), that a request for a window that
// is gone or from a stale epoch is denied, and that the extension waits for nothing: no listener, no timer.
// Usage: node ops_move_resize.mjs <path/to/extension.js>; exits non-zero on the first failed assertion.
import assert from 'node:assert/strict';
import { tick, installShell } from './fake_gi.mjs';

const gnome = installShell();
await gnome.load(process.argv[2]);
const { boot, timers } = gnome;

const START = { x: 0, y: 0, width: 10, height: 10 };
const TARGET = { x: 100, y: 50, width: 640, height: 480 };

// A window whose frame the case controls. `mode` is what Mutter does with the request: 'at once' applies it before
// `move_resize_frame` returns, 'later' applies it when the case calls `settle()`, 'never' ignores it.
const framed = mode => w => {
    w.frame = { ...START };
    w.get_frame_rect = () => ({ ...w.frame });
    w.move_resize_frame = (_userOp, x, y, width, height) => {
        w.requested = { x, y, width, height };
        if (mode === 'at once') w.frame = { ...w.requested };
    };
    w.settle = () => { w.frame = { ...w.requested }; };
};
const moveResize = (h, payload = {}) => h.command('move_resize_window', { window_id: 7, frame: TARGET, ...payload });
const answers = h => h.seen();
const only = h => {
    assert.equal(answers(h).length, 1, JSON.stringify(answers(h)));
    return answers(h)[0];
};

// Applied at once: Mutter had moved the window by the time the request returned.
{
    const h = await boot({}, framed('at once'));
    const before = h.win.listeners();
    await moveResize(h);
    assert.deepEqual(only(h), { status: 'applied', detail: { operation_id: 1, observed_frame: TARGET } });
    assert.equal(h.win.listeners(), before, 'nothing was waited for');
    assert.equal(timers.size, 1, 'only the connection deadline remains');
}
// Not applied yet, or never: answered at once with the frame the Shell has; the daemon judges it, the extension
// neither waits nor falls back on a timer.
for (const mode of ['later', 'never']) {
    const h = await boot({}, framed(mode));
    const before = h.win.listeners();
    await moveResize(h);
    assert.deepEqual(only(h), { status: 'applied', detail: { operation_id: 1, observed_frame: START } }, mode);
    assert.equal(h.win.listeners(), before, `${mode}: nothing was waited for`);
    assert.equal(timers.size, 1, `${mode}: only the connection deadline remains`);
    h.win.settle();
    await tick();
    assert.equal(answers(h).length, 1, `${mode}: a later frame change answers nothing more`);
}
// Either maximized axis must be restored before Mutter receives the frame request.
for (const [horizontal, vertical] of [[true, false], [false, true], [true, true]]) {
    const h = await boot({}, framed('at once'));
    let restored = 0;
    h.win.hMax = horizontal;
    h.win.vMax = vertical;
    const unmaximize = h.win.unmaximize;
    h.win.unmaximize = () => { restored++; unmaximize(); };
    await moveResize(h);
    assert.equal(restored, 1, `maximized axes ${horizontal}/${vertical}`);
    assert.equal(only(h).status, 'applied');
}
// Restoring makes the window smaller, but neither its old size nor its old origin replaces the request.
for (const x of [TARGET.x, TARGET.x + 640]) {
    const h = await boot({}, framed('at once'));
    h.win.frame = { ...TARGET };
    h.win.hMax = h.win.vMax = true;
    const unmaximize = h.win.unmaximize;
    h.win.unmaximize = () => { unmaximize(); h.win.frame = { ...START }; };
    const frame = { ...TARGET, x };
    await moveResize(h, { frame });
    assert.deepEqual(h.win.requested, frame);
    assert.deepEqual(only(h).detail.observed_frame, frame);
}
// An X11 window in Mutter: a size that Mutter fits to what the window accepts is applied from the old frame, the side
// the window's gravity names held still, so the requested position is lost. A bare move keeps the size.
const x11 = (fit, gravity) => w => {
    framed('at once')(w);
    w.clientType = 'x11';
    w.calls = [];
    w.move_frame = (userOp, x, y) => {
        w.calls.push(['move', userOp]);
        w.frame = { ...w.frame, x, y };
    };
    w.move_resize_frame = (userOp, x, y, width, height) => {
        w.calls.push(['move and resize', userOp]);
        const size = fit(width, height);
        const kept = size.width === width && size.height === height;
        const old = w.frame;
        const held = gravity === 'south-east'
            ? { x: old.x + old.width - size.width, y: old.y + old.height - size.height }
            : { x: old.x, y: old.y };
        w.frame = { ...(kept ? { x, y } : held), ...size };
    };
};
const steps = (width, height) => ({ width: width - width % 7, height: height - height % 13 });
const minimum = (width, height) => ({ width: Math.max(width, 700), height });
const exact = (width, height) => ({ width, height });
for (const [name, fit, gravity, requests] of [
    ['size steps', steps, 'north-west', 2],
    ['size steps, held at the lower right', steps, 'south-east', 2],
    ['a minimum size', minimum, 'north-west', 2],
    ['any size', exact, 'north-west', 1],
]) {
    const h = await boot({}, x11(fit, gravity));
    await moveResize(h);
    assert.deepEqual(only(h).detail.observed_frame, { x: TARGET.x, y: TARGET.y, ...fit(TARGET.width, TARGET.height) }, name);
    assert.deepEqual(h.win.calls, [['move and resize', true], ['move', true]].slice(0, requests), name);
}
// A Wayland window applies the frame once its client answers: a move before that would order its old size again.
{
    const h = await boot({}, w => {
        framed('later')(w);
        w.move_frame = () => assert.fail('a second request');
    });
    await moveResize(h);
    assert.deepEqual(only(h).detail.observed_frame, START);
}
// Asked for a size outside the limits of a Wayland window, Mutter fits it and keeps the old position. The size the
// window will have anyway is asked for instead, so the position arrives with it.
for (const [name, limits, size] of [
    ['a minimum above the place', { min: [true, 700, 300] }, { width: 700, height: 480 }],
    ['a maximum below the place', { max: [true, 500, 400] }, { width: 500, height: 400 }],
    ['one axis limited', { max: [true, 500, 2147483647] }, { width: 500, height: 480 }],
    ['the place within the limits', { min: [true, 300, 200], max: [true, 900, 900] }, { width: 640, height: 480 }],
    ['a minimum above the maximum, which Mutter resolves to the minimum', { min: [true, 700, 300], max: [true, 500, 900] }, { width: 700, height: 480 }],
    ['no limits', { min: [false, 0, 0], max: [false, 0, 0] }, { width: 640, height: 480 }],
    ['a minimum with a shadow', { min: [true, 740, 340], shadow: 20 }, { width: 700, height: 480 }],
    ['a maximum with a shadow', { max: [true, 640, 440], shadow: 20 }, { width: 600, height: 400 }],
    ['one axis limited, with a shadow', { max: [true, 540, 2147483647], shadow: 20 }, { width: 500, height: 480 }],
]) {
    const h = await boot({}, w => {
        framed('later')(w);
        w.shadow = limits.shadow;
        w.get_min_size = () => limits.min ?? [false, 0, 0];
        w.get_max_size = () => limits.max ?? [false, 0, 0];
        w.move_frame = () => assert.fail('a second request');
    });
    await moveResize(h);
    assert.deepEqual(h.win.requested, { x: TARGET.x, y: TARGET.y, ...size }, name);
}
// A window that is not there is denied, and nothing is requested.
{
    const h = await boot({}, framed('at once'));
    await moveResize(h, { window_id: 99 });
    assert.deepEqual(only(h), { status: 'denied', detail: { operation_id: 1, reason: 'Window not found' } });
    assert.equal(h.win.requested, undefined);
}
// A stale epoch, or no payload at all, is denied before the window is looked up.
{
    const h = await boot({}, framed('at once'));
    h.conn.send({ op: 'move_resize_window', payload: { epoch: 999, operation_id: 3, window_id: 7, frame: TARGET } });
    await tick();
    h.conn.send({ op: 'move_resize_window' });
    await tick();
    assert.deepEqual(answers(h), [
        { status: 'denied', detail: { operation_id: 3, reason: 'Stale epoch' } },
        { status: 'denied', detail: { operation_id: 0, reason: 'Stale epoch' } },
    ]);
    assert.equal(h.win.requested, undefined, 'the window was not touched');
}

gnome.done('ops_move_resize');
