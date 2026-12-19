// Operation answers: loads the shipped extension.js unmodified against fake gi/Meta objects and checks
// that focus / workspace / move-to-workspace / sticky / window state answer with the state read back from the
// Shell, never with what was asked (a refused change is reported as it is), and that the extension waits for nothing.
// Usage: node ops_state.mjs <path/to/extension.js>; exits non-zero on the first failed assertion.
import assert from 'node:assert/strict';
import { tick, only, installShell } from './fake_gi.mjs';

const gnome = installShell();
await gnome.load(process.argv[2]);
const { boot, timers, state, display, workspaces, Extension } = gnome;

// focus: read back from the display's focus window.
{
    const h = await boot();
    await h.command('focus_window', { window_id: 7 });
    await only(h, { kind: 'focus', window_id: 7 });
}
{
    const h = await boot({ refuseFocus: true });
    await h.command('focus_window', { window_id: 7 });
    await only(h, { kind: 'focus', window_id: null });
    assert.equal(h.seen()[0].detail.unchanged, false);
}
// The extension never waits: it holds no listener and no timer once it has answered.
{
    const h = await boot({ refuseFocus: true });
    const before = display.listeners();
    await h.command('focus_window', { window_id: 7 });
    await only(h, { kind: 'focus', window_id: null });
    assert.equal(display.listeners(), before, 'nothing was waited for');
    assert.equal(timers.size, 1, 'only the connection deadline remains');
}
// activate_workspace: the active workspace index.
{
    const h = await boot();
    await h.command('activate_workspace', { workspace_id: 2 });
    await only(h, { kind: 'workspace', workspace_id: 2 });
}
{
    const h = await boot({ refuseWorkspace: true });
    await h.command('activate_workspace', { workspace_id: 2 });
    await only(h, { kind: 'workspace', workspace_id: 0 });
}
// move_window_to_workspace: the workspaces the window is on; empty when it is on all of them.
{
    const h = await boot();
    await h.command('move_window_to_workspace', { window_id: 7, workspace_id: 2 });
    await only(h, { kind: 'window_workspaces', workspace_ids: [2] });
}
{
    const h = await boot({ refuseMove: true });
    await h.command('move_window_to_workspace', { window_id: 7, workspace_id: 2 });
    await only(h, { kind: 'window_workspaces', workspace_ids: [0] });
}
{
    const h = await boot({ refuseMove: true }, w => { w.sticky = true; });
    await h.command('move_window_to_workspace', { window_id: 7, workspace_id: 2 });
    await only(h, { kind: 'window_workspaces', workspace_ids: [] });
}
// set_window_state: pin / unpin read back from is_on_all_workspaces; the rest is unsupported.
{
    const h = await boot();
    await h.command('set_window_state', { window_id: 7, action: 'pin_sticky' });
    await only(h, { kind: 'sticky', on_all_workspaces: true });
}
{
    const h = await boot({}, w => { w.sticky = true; });
    await h.command('set_window_state', { window_id: 7, action: 'unpin_sticky' });
    await only(h, { kind: 'sticky', on_all_workspaces: false });
}
{
    const h = await boot({ refuseSticky: true });
    await h.command('set_window_state', { window_id: 7, action: 'pin_sticky' });
    await only(h, { kind: 'sticky', on_all_workspaces: false });
}
// maximize / unmaximize / minimize: the Meta.Window flags read back, never the request.
{
    const h = await boot();
    await h.command('set_window_state', { window_id: 7, action: 'maximize' });
    await only(h, { kind: 'window_state', maximized: true, minimized: false });
    assert.equal(h.seen()[0].detail.unchanged, false);
}
{
    const h = await boot({}, w => { w.hMax = true; w.vMax = true; });
    await h.command('set_window_state', { window_id: 7, action: 'unmaximize' });
    await only(h, { kind: 'window_state', maximized: false, minimized: false });
}
{
    const h = await boot();
    await h.command('set_window_state', { window_id: 7, action: 'minimize' });
    await only(h, { kind: 'window_state', maximized: false, minimized: true });
}
// Half maximized (one axis only) is not maximized.
{
    const h = await boot({}, w => { w.hMax = true; });
    await h.command('set_window_state', { window_id: 7, action: 'maximize' });
    const o = await only(h, { kind: 'window_state', maximized: true, minimized: false });
    assert.equal(o.detail.unchanged, false);
}
// Already maximized: answered at once and flagged unchanged.
{
    const h = await boot({}, w => { w.hMax = true; w.vMax = true; });
    await h.command('set_window_state', { window_id: 7, action: 'maximize' });
    const o = await only(h, { kind: 'window_state', maximized: true, minimized: false });
    assert.equal(o.detail.unchanged, true);
}
// enter/exit fullscreen: is_fullscreen() read back, never the request.
{
    const h = await boot();
    await h.command('set_window_state', { window_id: 7, action: 'enter_fullscreen' });
    const o = await only(h, { kind: 'fullscreen', fullscreen: true });
    assert.equal(o.detail.unchanged, false);
}
{
    const h = await boot({}, w => { w.full = true; });
    await h.command('set_window_state', { window_id: 7, action: 'exit_fullscreen' });
    await only(h, { kind: 'fullscreen', fullscreen: false });
}
// Already fullscreen: answered at once and flagged unchanged.
{
    const h = await boot({}, w => { w.full = true; });
    await h.command('set_window_state', { window_id: 7, action: 'enter_fullscreen' });
    const o = await only(h, { kind: 'fullscreen', fullscreen: true });
    assert.equal(o.detail.unchanged, true);
}
// A refused enter is reported with the state the Shell still has.
{
    const h = await boot({ refuseState: true });
    const before = h.win.listeners();
    await h.command('set_window_state', { window_id: 7, action: 'enter_fullscreen' });
    await only(h, { kind: 'fullscreen', fullscreen: false });
    assert.equal(h.win.listeners(), before, 'nothing was waited for');
}
// An action nothing serves stays unsupported.
{
    const h = await boot();
    await h.command('set_window_state', { window_id: 7, action: 'fullscreen' });
    const [o] = h.seen();
    assert.equal(o.status, 'unsupported', JSON.stringify(o));
}
// A window that already holds the focus: answered at once and flagged unchanged.
{
    const h = await boot({}, () => {});
    state.focus = h.win;
    await h.command('focus_window', { window_id: 7 });
    const o = await only(h, { kind: 'focus', window_id: 7 });
    assert.equal(o.detail.unchanged, true);
}
// A stale epoch and an unknown window are denied, never applied.
{
    const h = await boot();
    h.conn.send({ op: 'focus_window', payload: { epoch: 999, operation_id: 3, window_id: 7 } });
    await tick();
    h.conn.send({ op: 'focus_window', payload: { epoch: h.epoch, operation_id: 4, window_id: 99 } });
    await tick();
    assert.deepEqual(h.seen().map(o => o.status), ['denied', 'denied']);
}
// An operation outside the closed set is refused in-band and changes nothing, whatever it carries.
{
    const h = await boot();
    const ops = ['eval', 'spawn', 'format_disk'];
    for (const op of ops) {
        h.conn.send({ op, payload: { epoch: h.epoch, operation_id: 6, window_id: 7, code: 'global.stage.destroy()' } });
        await tick();
    }
    const refusals = h.conn.frames().filter(f => f.type === 'refused').map(f => f.payload.reason);
    assert.deepEqual(refusals, ops.map(op => `Unsupported operation: ${op}`));
    assert.deepEqual(h.seen(), [], 'no operation_outcome: nothing was applied');
    assert.equal(state.focus, null, 'the window was not touched');
}
gnome.done('ops_state');
