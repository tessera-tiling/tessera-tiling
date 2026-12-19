// Socket: loads the shipped extension.js unmodified against fake gi objects and checks the listener's life:
// the socket is bound under a temporary name, made private and renamed, disable() stops the listener before the
// socket path is removed, and a leftover path that is not ours is never touched.
// Usage: node ops_socket.mjs <path/to/extension.js>; exits non-zero on the first failed assertion.
import assert from 'node:assert/strict';
import { installShell, tick } from './fake_gi.mjs';

const gnome = installShell();
await gnome.load(process.argv[2]);
const { boot, state, display, manager, monitors, log, logged, socketInfo, Extension } = gnome;

// A frame announcing more than 1 MiB drops the connection unread; exactly 1 MiB is still waited for.
{
    const over = await boot();
    over.conn.input.push(new Uint8Array([0x00, 0x10, 0x00, 0x01]));
    await tick();
    assert.equal(over.conn.closed, true, '1 MiB + 1 is refused');
    const edge = await boot();
    edge.conn.input.push(new Uint8Array([0x00, 0x10, 0x00, 0x00]));
    await tick();
    assert.equal(edge.conn.closed, false, '1 MiB itself is accepted');
}
// The socket is bound under a temporary name, made private, then renamed: socketPath never exists with the umask's mode.
{
    log.length = 0;
    const h = await boot();
    const S = '/run/user/fake/tessera-gnome.sock';
    assert.deepEqual(log, [
        `unlink ${S}`, `unlink ${S}.tmp`, `bind ${S}.tmp`, `chmod ${S}.tmp ${0o600}`, `rename ${S}.tmp ${S}`,
    ]);
    h.ext.disable();
}

// disable() disconnects what enable() connected on the display (window, grab begin and end, focus, work areas), the workspace manager (active workspace, added, removed, reordered) and the monitor manager.
{
    const before = [display.listeners(), manager.listeners(), monitors.listeners()];
    const h = await boot();
    assert.deepEqual([display.listeners(), manager.listeners(), monitors.listeners()], [before[0] + 6, before[1] + 4, before[2] + 1]);
    h.ext.disable();
    assert.deepEqual([display.listeners(), manager.listeners(), monitors.listeners()], before);
}
// disable() stops the listener, closes it, and only then removes the socket path and a leftover temporary one.
{
    const h = await boot();
    log.length = 0;
    h.ext.disable();
    assert.deepEqual(log, ['service.stop', 'service.close', 'unlink /run/user/fake/tessera-gnome.sock', 'unlink /run/user/fake/tessera-gnome.sock.tmp']);
}
// A leftover socket path is deleted only when it is a socket owned by this user; anything else is
// left untouched and the refusal stops the bind, so nothing is deleted, bound, chmodded or renamed.
for (const [name, uid, mode, code] of [
    ['foreign owner', 1001, 0o140600, 'socket-refused-foreign-owner'],
    ['not a socket', 1000, 0o100644, 'socket-refused-not-a-socket'],
]) {
    Object.assign(state, { focus: null, workspace: 0, opts: {}, windows: [] });
    gnome.resetTimers();
    log.length = 0;
    logged.length = 0;
    gnome.service = null;
    Object.assign(socketInfo, { uid, mode });
    const ext = new Extension();
    ext.enable();
    Object.assign(socketInfo, { uid: 1000, mode: 0o140600 });
    assert.deepEqual(log, [], `${name}: nothing is deleted, bound, chmodded or renamed`);
    assert.equal(gnome.service, null, `${name}: no listener is started`);
    assert.ok(logged.some(m => m.includes(code)), `${name}: the refusal is logged as ${code}`);
    ext.disable();
}

gnome.done('ops_socket');
