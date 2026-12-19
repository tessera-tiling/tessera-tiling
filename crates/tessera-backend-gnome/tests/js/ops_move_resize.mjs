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
// A window still maximized is restored first, since Mutter ignores a frame request for it.
{
    const h = await boot({}, framed('at once'));
    let restored = 0;
    h.win.hMax = true;
    h.win.vMax = true;
    const unmaximize = h.win.unmaximize;
    h.win.unmaximize = () => { restored++; unmaximize(); };
    await moveResize(h);
    assert.equal(restored, 1);
    assert.equal(only(h).status, 'applied');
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
