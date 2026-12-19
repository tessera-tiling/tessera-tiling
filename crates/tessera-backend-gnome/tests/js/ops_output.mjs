// Output: loads the shipped extension.js unmodified against fake gi objects and checks that the Shell's main
// loop never waits on a peer: frames leave through the stream's async write, in order, one operation in flight.
// Usage: node ops_output.mjs <path/to/extension.js>; exits non-zero on the first failed assertion.
import assert from 'node:assert/strict';
import { installShell, only, tick } from './fake_gi.mjs';

const gnome = installShell();
await gnome.load(process.argv[2]);
const { attach, boot } = gnome;

// Frames leave through the stream's async write, in order, one operation in flight; a peer that stops reading
// is dropped, not waited on.
const emitFrame = h => h.win.emit('position-changed');
const eventSeqs = conn => conn.frames().filter(f => f.event === 'window_frame_changed').map(f => f.payload.seq);
// While the peer does not read, one write waits and the rest queue behind it; all arrive in order.
{
    const h = await boot();
    const out = h.conn.out;
    const base = out.calls;
    out.stalled = true;
    for (let i = 0; i < 5; i++) emitFrame(h);
    assert.equal(out.syncWrites, 0, 'no synchronous write on the Shell main loop');
    assert.equal(out.calls - base, 1, 'one write in flight, the rest queued behind it');
    out.release();
    await tick();
    assert.deepEqual(eventSeqs(h.conn), [1, 2, 3, 4, 5], 'every frame delivered, in order');
    assert.equal(h.conn.closed, false);
}
// A write that takes only part of a frame is continued until the frame is whole.
{
    const h = await boot();
    const before = h.conn.chunks.length;
    h.conn.out.chunk = 7;
    emitFrame(h);
    await tick();
    const parts = h.conn.chunks.slice(before);
    assert.ok(parts.length > 1 && parts.every(p => p.length <= 7), 'taken in pieces of at most 7 bytes');
    assert.deepEqual(eventSeqs(h.conn), [1], 'the frame is reassembled whole');
}
// Answers and events share one queue, so they never overtake each other.
{
    const h = await boot();
    h.conn.out.stalled = true;
    emitFrame(h);
    await h.command('focus_window', { window_id: 7 });
    h.conn.out.release();
    await tick();
    assert.deepEqual(h.conn.frames().slice(1).map(f => f.event ?? f.type), ['window_frame_changed', 'active_window_changed', 'operation_outcome']);
}
// A peer that stops reading is dropped once its queue is full; another peer is not affected.
{
    const h = await boot();
    const stalled = h.conn;
    stalled.out.stalled = true;
    let events = 0;
    while (!stalled.closed && events < 50000) {
        emitFrame(h);
        if (++events % 100 === 0) await tick();
    }
    assert.ok(stalled.closed, 'the peer that stopped reading was dropped');
    assert.ok(events < 50000, 'the queue is bounded');
    assert.equal(stalled.out.cancelledWrites, 1, 'its pending write was cancelled');
    await tick();
    assert.equal(stalled.input.waiters.length, 0, 'its read loop ended');
    const next = await attach();
    assert.ok(next.frames().some(f => f.type === 'handshake_ack'), 'the dropped controller freed the slot');
    assert.equal(next.closed, false);
    const calls = stalled.out.calls;
    emitFrame(h);
    await tick();
    assert.equal(stalled.out.calls, calls, 'nothing is written to a dropped peer');
}
// A failed write drops the connection.
{
    const h = await boot();
    const out = h.conn.out;
    out.error = new Error('G_IO_ERROR_BROKEN_PIPE');
    emitFrame(h);
    await tick();
    assert.equal(h.conn.closed, true, 'a failed write drops the connection');
    const calls = out.calls;
    emitFrame(h);
    await tick();
    assert.equal(out.calls, calls, 'nothing more is written to it');
}
// A stream that takes no bytes cannot keep the Shell spinning: the connection is dropped.
{
    const h = await boot();
    h.conn.out.chunk = 0;
    emitFrame(h);
    await tick();
    assert.equal(h.conn.closed, true);
}
// Disabling cancels the write still waiting and closes the connection.
{
    const h = await boot();
    h.conn.out.stalled = true;
    emitFrame(h);
    h.ext.disable();
    await tick();
    assert.equal(h.conn.out.cancelledWrites, 1, 'the pending write was cancelled');
    assert.equal(h.conn.closed, true);
}

gnome.done('ops_output');
