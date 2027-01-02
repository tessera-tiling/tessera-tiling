// Events: loads the shipped extension.js unmodified against fake Shell objects and checks that every pushed event
// carries the connection's own epoch and a seq that runs through all kinds, and that workspace changes are pushed.
// Usage: node ops_events.mjs <path/to/extension.js>; exits non-zero on the first failed assertion.
import assert from 'node:assert/strict';
import { FakeConnection, tick, installShell } from './fake_gi.mjs';

const gnome = installShell();
await gnome.load(process.argv[2]);
const { gi, boot, state, display, manager, monitors, workspaces, makeWindow } = gnome;

// Events other than frames: every one carries the connection's own epoch and a seq that runs through all kinds.
const events = conn => conn.frames().filter(f => f.event);
{
    const h = await boot();
    // closing a window: window_disappeared, and its handlers go away
    h.win.emit('unmanaged');
    assert.deepEqual(events(h.conn).map(f => [f.event, f.payload.window_id]), [['window_disappeared', 7]]);
    assert.equal(h.win.listeners(), 0, 'an unmanaged window is no longer watched');
    // a new window: window_appeared, then it is watched for frames
    const w8 = makeWindow(8);
    display.emit('window-created', display, w8);
    w8.emit('position-changed');
    // a DESKTOP window (Desktop Icons NG) and a DOCK are neither announced nor followed
    for (const [id, type] of [[9, 2], [10, 3]]) {
        const w = makeWindow(id);
        w.type = type;
        display.emit('window-created', display, w);
        w.emit('position-changed');
        w.emit('unmanaged');
    }
    // focus: a managed window, then none, then a DESKTOP window (reported as none, like the KWin script)
    state.focus = w8;
    display.emit('notify::focus-window');
    state.focus = null;
    display.emit('notify::focus-window');
    const desktop = makeWindow(11);
    desktop.type = 2;
    state.focus = desktop;
    display.emit('notify::focus-window');
    state.workspace = 2;
    manager.emit('active-workspace-changed');
    monitors.emit('monitors-changed');
    await tick();
    const got = events(h.conn);
    assert.deepEqual(got.map(f => [f.event, f.payload.window_id, f.payload.workspace_id]), [
        ['window_disappeared', 7, undefined],
        ['window_appeared', 8, undefined],
        ['window_frame_changed', 8, undefined],
        ['active_window_changed', 8, undefined],
        ['active_window_changed', null, undefined],
        ['active_window_changed', null, undefined],
        ['workspace_changed', undefined, 2],
        ['outputs_changed', undefined, undefined],
    ]);
    assert.deepEqual(got.map(f => f.payload.seq), [1, 2, 3, 4, 5, 6, 7, 8]);
    assert.ok(got.every(f => f.payload.epoch === h.epoch));
    assert.deepEqual(Object.keys(got.at(-1).payload).sort(), ['epoch', 'seq'], 'outputs_changed carries nothing else');
    h.ext.disable();
}

// The card of Tessera: once its id is known it is a splash screen above the others, which Mutter gives no focus, and
// no window Tessera manages. The shortcuts panel only leaves the window lists. Any other window keeps its type.
{
    const h = await boot();
    const [card, other, panel] = [makeWindow(8), makeWindow(9), makeWindow(10)];
    const cardTransitions = [];
    const emitWindow = h.ext._emitWindow.bind(h.ext);
    h.ext._emitWindow = (win, event, ...args) => {
        if (win === card && event === 'window_disappeared') cardTransitions.push('removed');
        return emitWindow(win, event, ...args);
    };
    for (const [w, id] of [
        [card, 'app.tesseratiling.Tessera.Card'],
        [other, 'app.tesseratiling.Tessera'],
        [panel, 'app.tesseratiling.Tessera.Shortcuts'],
    ]) {
        w.wmClass = '';
        w.get_wm_class = () => w.wmClass;
        w.set_type = type => { w.type = type; if (w === card) cardTransitions.push('retagged'); };
        w.make_above = () => { w.above = true; if (w === card) cardTransitions.push('raised'); };
        w.hide_from_window_list = () => { w.unlisted = true; };
        display.emit('window-created', display, w);
        w.emit('notify::wm-class');
        assert.equal(w.type, 0, 'the id is not known yet');
        w.wmClass = id;
        w.emit('notify::wm-class');
        w.emit('position-changed');
    }
    assert.deepEqual([card.type, card.above, card.listeners()], [gi.Meta.WindowType.SPLASHSCREEN, true, 0]);
    assert.deepEqual(cardTransitions, ['removed', 'retagged', 'raised']);
    assert.deepEqual([other.type, other.above, other.unlisted], [0, undefined, undefined]);
    assert.deepEqual([panel.type, panel.above, panel.unlisted], [0, undefined, true]);
    await tick();
    assert.deepEqual(events(h.conn).map(f => [f.event, f.payload.window_id]), [
        ['window_appeared', 8],
        ['window_disappeared', 8],
        ['window_appeared', 9],
        ['window_frame_changed', 9],
        ['window_appeared', 10],
        ['window_frame_changed', 10],
    ]);
}

// request_workspaces reads the Shell's current workspaces and names each time.
{
    const h = await boot();
    const ask = async () => {
        const before = h.conn.frames().filter(f => f.type === 'workspaces').length;
        h.conn.send({ op: 'request_workspaces', payload: { epoch: h.epoch } });
        await tick();
        const replies = h.conn.frames().filter(f => f.type === 'workspaces');
        assert.equal(replies.length, before + 1, 'one workspaces reply per request');
        return replies.at(-1).payload;
    };
    const first = await ask();
    assert.equal(first.epoch, h.epoch);
    assert.equal(first.active, 0);
    assert.deepEqual(first.workspaces, [
        { index: 0, name: 'Work' },
        { index: 1, name: null },
        { index: 2, name: 'Workspace 3' },
    ]);
    state.workspace = 2;
    assert.equal((await ask()).active, 2, 'the active workspace is read again, not remembered');
    workspaces.push({ index: () => 3, activate: () => {} });
    assert.equal((await ask()).workspaces.length, 4, 'a workspace added since is listed');
    workspaces.pop();
    // Nothing is answered to a stale epoch or before the handshake.
    h.conn.send({ op: 'request_workspaces', payload: { epoch: h.epoch + 1 } });
    await tick();
    assert.equal(h.conn.frames().at(-1).payload.reason, 'Stale epoch');
    const stranger = new FakeConnection();
    gnome.incoming(stranger);
    stranger.send({ op: 'request_workspaces', payload: { epoch: 1 } });
    await tick();
    assert.equal(stranger.frames().at(-1).payload.reason, 'Handshake required');
}
// The handshake announces exactly what is served: the workspace reads and the inspection.
{
    const h = await boot();
    const ack = h.conn.frames().find(f => f.type === 'handshake_ack').payload;
    assert.equal(ack.supported_operations.filter(name => name === 'window_resize_started').length, 1);
    for (const op of ['workspace_enumerate', 'workspace_observe', 'workspace_activate', 'window_inspect', 'pointer_read']) {
        assert.ok(ack.supported_operations.includes(op), `${op} is announced`);
    }
}
// request_pointer reads the Shell's pointer each time, in global coordinates (a monitor left of the origin is negative),
// and refuses rather than invent a point when the Shell cannot give two integers.
{
    const h = await boot();
    const ask = async () => {
        const before = h.conn.frames().length;
        h.conn.send({ op: 'request_pointer', payload: { epoch: h.epoch } });
        await tick();
        const replies = h.conn.frames().slice(before);
        assert.equal(replies.length, 1, 'one reply per request');
        return replies[0];
    };
    assert.deepEqual(await ask(), { type: 'pointer', payload: { epoch: h.epoch, x: 640, y: 360 } });
    state.pointer = [-300, -20, 0];
    assert.deepEqual((await ask()).payload, { epoch: h.epoch, x: -300, y: -20 }, 'the pointer is read again, not remembered');
    for (const broken of [[NaN, 1, 0], [1.5, 2, 0], [undefined, undefined, 0]]) {
        state.pointer = broken;
        assert.deepEqual(await ask(), { type: 'refused', payload: { reason: 'Pointer unavailable' } });
    }
    const working = global.get_pointer;
    global.get_pointer = () => { throw new Error('no such function'); };
    assert.equal((await ask()).payload.reason, 'Pointer unavailable');
    global.get_pointer = working;
    h.conn.send({ op: 'request_pointer', payload: { epoch: h.epoch + 1 } });
    await tick();
    assert.equal(h.conn.frames().at(-1).payload.reason, 'Stale epoch');
    const stranger = new FakeConnection();
    gnome.incoming(stranger);
    stranger.send({ op: 'request_pointer', payload: { epoch: 1 } });
    await tick();
    assert.equal(stranger.frames().at(-1).payload.reason, 'Handshake required');
}
// A workspace added, removed or reordered is pushed as workspaces_changed with the active index.
{
    const h = await boot();
    state.workspace = 1;
    for (const signal of ['workspace-added', 'workspace-removed', 'workspaces-reordered']) manager.emit(signal);
    await tick();
    const got = h.conn.frames().filter(f => f.event === 'workspaces_changed');
    assert.equal(got.length, 3);
    assert.ok(got.every(f => f.payload.active_workspace === 1 && f.payload.epoch === h.epoch));
    assert.deepEqual(got.map(f => f.payload.seq), [1, 2, 3]);
}

// A window move is pushed as begin and end (the end with the pointer); a resize is not.
{
    const h = await boot();
    state.pointer = [30, 40, 0];
    display.emit('grab-op-begin', display, h.win, 1);
    display.emit('grab-op-end', display, h.win, 1);
    // The real Mutter 51 resize ops (a direction bit, keyboard bit) are not moves.
    for (const resize of [8193, 8449, 769]) {
        display.emit('grab-op-begin', display, h.win, resize);
        display.emit('grab-op-end', display, h.win, resize);
    }
    await tick();
    const got = h.conn.frames().filter(f => f.event);
    assert.deepEqual(got.map(f => f.event), [
        'window_drag_began', 'window_drag_ended', 'window_resize_started', 'window_resize_finished',
    ]);
    assert.deepEqual(got[2].payload.frame, got[0].payload.frame);
    assert.deepEqual(got[3].payload.frame, got[0].payload.frame);
    assert.deepEqual(got[0].payload.frame, { x: 0, y: 0, width: 10, height: 10 });
    assert.deepEqual([got[1].payload.x, got[1].payload.y], [30, 40]);
    // The keyboard (257) and unconstrained (1025) moves are drags too.
    for (const move of [257, 1025]) {
        display.emit('grab-op-begin', display, h.win, move);
        display.emit('grab-op-end', display, h.win, move);
    }
    await tick();
    assert.equal(h.conn.frames().filter(f => f.event === 'window_drag_began').length, 3);
}
gnome.done('ops_events');
