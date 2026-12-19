// Admission: loads the shipped extension.js unmodified against fake Shell objects and checks who may talk to
// the extension: peers of another uid or executable, one controller, read-only observers and the session token.
// Usage: node ops_auth.mjs <path/to/extension.js>; exits non-zero on the first failed assertion.
import assert from 'node:assert/strict';
import { DAEMON_PID, FakeConnection, PROTOCOL_VERSION, fakeExtensionDirectory, nextSessionEpoch, tick, only, installShell } from './fake_gi.mjs';

const gnome = installShell();
await gnome.load(process.argv[2]);
const { attach, boot, state, workspaces, Extension } = gnome;

// A refused handshake reaches the peer before the connection is closed, even when it reads slowly.
{
    await boot();
    const bad = new FakeConnection();
    bad.out.stalled = true;
    gnome.incoming(bad);
    bad.send({ op: 'handshake', payload: { protocol_version: 99 } });
    await tick();
    assert.equal(bad.closed, false, 'still writing the refusal');
    bad.out.release();
    await tick();
    assert.equal(bad.closed, true);
    assert.deepEqual(bad.frames().map(f => f.type), ['refused']);
    assert.equal(bad.framesAtClose, 1, 'closed after the refusal was written');
}
// A peer of another uid, or one whose credentials are missing or unreadable, is closed before it is read.
{
    await boot();
    const credentials = [
        () => ({ get_unix_user: () => 1001 }),
        () => null,
        () => { throw new Error('no credentials'); },
    ];
    for (const get_credentials of credentials) {
        const stranger = new FakeConnection();
        stranger.get_socket = () => ({ get_credentials });
        gnome.incoming(stranger);
        stranger.send({ op: 'handshake', payload: { protocol_version: PROTOCOL_VERSION, session_epoch: nextSessionEpoch() } });
        await tick();
        assert.equal(stranger.closed, true);
        assert.deepEqual(stranger.frames(), [], 'it is never answered');
    }
}

// One controller: a second peer that handshakes is refused with an explicit reason and closed, the controller keeps
// working, and the slot is free again once the controller's connection ends.
{
    const h = await boot();
    const second = new FakeConnection();
    gnome.incoming(second);
    second.send({ op: 'handshake', payload: { protocol_version: PROTOCOL_VERSION, session_epoch: 2 } });
    await tick();
    assert.deepEqual(second.frames(), [{ type: 'refused', payload: { reason: 'Controller already attached' } }]);
    assert.equal(second.closed, true);
    assert.equal(h.conn.closed, false, 'the controller is untouched');
    await h.command('focus_window', { window_id: 7 });
    assert.equal(h.seen().length, 1, 'the controller still gets answers');
    h.conn.input.push(new Uint8Array(0)); // EOF: the controller is gone
    await tick();
    const third = await attach();
    assert.ok(third.frames().some(f => f.type === 'handshake_ack'), 'controller loss frees the slot');
}
// Observer role: a read-only connection beside the controller. It needs no slot and no token, is acknowledged without a
// token and with the read operations only, reads snapshot/workspaces/inspection (titles included), and every mutating,
// hotkey or unknown operation is refused with an explicit reason, nothing executed. It never frees or takes the slot.
{
    const h = await boot();
    const observer = new FakeConnection();
    gnome.incoming(observer);
    observer.send({ op: 'handshake', payload: { protocol_version: PROTOCOL_VERSION, role: 'observer', session_epoch: 2 } });
    await tick();
    const ack = observer.frames().find(f => f.type === 'handshake_ack');
    assert.ok(ack, 'an observer is acknowledged while the controller is attached');
    assert.equal('session_token' in ack.payload, false, 'an observer holds no token');
    assert.equal(ack.payload.supported_operations.some(op => /move|resize|focus_request|activate|hotkey|sticky|maximize|minimize/.test(op)), false);
    assert.equal(observer.closed, false);
    assert.equal(h.conn.closed, false, 'the controller is untouched');
    const ask = async (op, payload) => {
        const before = observer.frames().length;
        observer.send({ op, payload: { epoch: ack.payload.session_epoch, page_index: 0, ...payload } });
        await tick();
        return observer.frames().slice(before);
    };
    const [page] = await ask('request_snapshot_page', { include_titles: true });
    assert.deepEqual(page.payload.windows.map(w => w.title), ['w7'], 'an observer reads titles');
    assert.equal((await ask('request_workspaces', {}))[0].type, 'workspaces');
    assert.equal((await ask('request_inspection', { include_titles: true }))[0].type, 'inspection');
    for (const op of ['focus_window', 'move_resize_window', 'set_window_state', 'activate_workspace', 'move_window_to_workspace',
        'register_hotkeys', 'unregister_hotkeys', 'request_pointer', 'no_such_op']) {
        assert.deepEqual(await ask(op, { operation_id: 1, window_id: 7 }),
            [{ type: 'refused', payload: { reason: 'Observer is read-only' } }], op);
    }
    assert.equal(h.seen().length, 0, 'no observer operation ran');
    assert.equal(state.focus, null);
    await h.command('focus_window', { window_id: 7 });
    assert.equal(h.seen().length, 1, 'the controller still acts');
    // An observer's end does not free the controller's slot, and a second controller is still refused.
    observer.input.push(new Uint8Array(0));
    await tick();
    const second = new FakeConnection();
    gnome.incoming(second);
    second.send({ op: 'handshake', payload: { protocol_version: PROTOCOL_VERSION, session_epoch: 3 } });
    await tick();
    assert.equal(second.frames()[0].payload.reason, 'Controller already attached');
}
// Observers take the slot of nobody: with no controller an observer handshake leaves the slot free for the daemon, and
// an unknown role is refused and closed.
{
    const h = await boot();
    h.conn.input.push(new Uint8Array(0));
    await tick();
    const observer = new FakeConnection();
    gnome.incoming(observer);
    observer.send({ op: 'handshake', payload: { protocol_version: PROTOCOL_VERSION, role: 'observer', session_epoch: 2 } });
    await tick();
    const daemon = await attach();
    assert.ok(daemon.frames().some(f => f.type === 'handshake_ack' && f.payload.session_token), 'the daemon still becomes the controller');
    const odd = new FakeConnection();
    gnome.incoming(odd);
    odd.send({ op: 'handshake', payload: { protocol_version: PROTOCOL_VERSION, role: 'admin', session_epoch: 3 } });
    await tick();
    assert.deepEqual(odd.frames(), [{ type: 'refused', payload: { reason: 'Unknown role' } }]);
    assert.equal(odd.closed, true);

// The extension consumes the core's handshake epoch; it refuses absent, invalid and reused values.
{
    const h = await boot();
    h.conn.input.push(new Uint8Array(0));
    await tick();
    for (const epoch of [undefined, 0, '1', Number.MAX_SAFE_INTEGER + 1]) {
        const conn = new FakeConnection();
        gnome.incoming(conn);
        conn.send({
            op: 'handshake',
            payload: {
                protocol_version: PROTOCOL_VERSION,
                ...(epoch === undefined ? {} : { session_epoch: epoch }),
            },
        });
        await tick();
        assert.deepEqual(conn.frames(), [{ type: 'refused', payload: { reason: 'Stale epoch' } }]);
        assert.equal(conn.closed, true);
    }
}
{
    const h = await boot();
    h.conn.send({ op: 'handshake', payload: { protocol_version: PROTOCOL_VERSION, session_epoch: h.epoch } });
    await tick();
    assert.deepEqual(h.conn.frames().at(-1), { type: 'refused', payload: { reason: 'Stale epoch' } });
    assert.equal(h.conn.closed, true);
}
}
// The controller may handshake again on its own connection: a new epoch and a new token, and the old token stops working.
{
    const h = await boot();
    const first = h.conn.frames().find(f => f.type === 'handshake_ack').payload;
    h.conn.send({ op: 'handshake', payload: { protocol_version: PROTOCOL_VERSION, session_epoch: first.session_epoch + 1 } });
    await tick();
    const [, again] = h.conn.frames().filter(f => f.type === 'handshake_ack').map(f => f.payload);
    assert.notEqual(again.session_token, first.session_token);
    assert.ok(again.session_epoch > first.session_epoch);
    h.conn.send({ op: 'request_workspaces', payload: { epoch: again.session_epoch }, token: first.session_token });
    await tick();
    assert.equal(h.conn.frames().at(-1).payload.reason, 'Invalid session token');
}
// Every request after the handshake needs the session token: missing, wrong, truncated or of another type is refused
// with an explicit reason, nothing is executed, and the right token is answered.
{
    const h = await boot();
    const token = h.conn.frames().find(f => f.type === 'handshake_ack').payload.session_token;
    assert.match(token, /^[0-9a-f]{32}$/, '128 random bits, hex');
    const reasons = () => h.conn.frames().filter(f => f.type === 'refused').map(f => f.payload.reason);
    for (const bad of [undefined, null, '', 'x'.repeat(32), token.slice(0, 31), token + '0', 5, [token]]) {
        h.conn.send({ op: 'focus_window', payload: { epoch: h.epoch, operation_id: 9, window_id: 7 }, token: bad });
        await tick();
    }
    assert.deepEqual(reasons(), Array(8).fill('Invalid session token'));
    assert.equal(h.seen().length, 0, 'no operation ran without the token');
    assert.equal(state.focus, null);
    h.conn.send({ op: 'focus_window', payload: { epoch: h.epoch, operation_id: 10, window_id: 7 }, token });
    await tick();
    assert.equal(h.seen().length, 1);
    assert.equal(state.focus.get_id(), 7);
    for (const op of ['request_snapshot_page', 'request_workspaces', 'request_inspection', 'move_resize_window', 'set_window_state',
        'activate_workspace', 'move_window_to_workspace', 'register_hotkeys', 'unregister_hotkeys']) {
        const before = h.conn.frames().length;
        h.conn.send({ op, payload: { epoch: h.epoch, operation_id: 1, page_index: 0 }, token: 'nope' });
        await tick();
        const added = h.conn.frames().slice(before);
        assert.deepEqual(added, [{ type: 'refused', payload: { reason: 'Invalid session token' } }], op);
    }
}
// Two sessions never share a token.
{
    const first = await boot();
    const a = first.conn.frames().find(f => f.type === 'handshake_ack').payload.session_token;
    first.ext.disable();
    const second = await boot();
    const b = second.conn.frames().find(f => f.type === 'handshake_ack').payload.session_token;
    assert.notEqual(a, b);
}

// Peer admission: the allow-list is the system executables plus the peers.json the install step wrote
// next to metadata.json. Neither the environment (getenv answers '/tmp/evil' here) nor the home
// directory widens it.
async function handshakeRefusal(metadata) {
    gnome.service = null;
    const ext = new Extension(metadata);
    ext.enable();
    const conn = await attach();
    const refused = conn.frames().some(f => f.type === 'refused' && f.payload.reason === 'Peer is not the Tessera executable');
    const admitted = conn.frames().some(f => f.type === 'handshake_ack');
    assert.ok(refused !== admitted, 'a peer is either refused as foreign or admitted');
    assert.equal(conn.closed, refused, 'only a refused peer is closed');
    ext.disable();
    return admitted;
}
const directory = peers => ({ dir: fakeExtensionDirectory(peers === undefined ? {} : { 'peers.json': peers }) });
gnome.exes.set(DAEMON_PID, '/tmp/evil');
assert.equal(await handshakeRefusal(undefined), false, 'getenv naming the peer does not admit it');
assert.equal(await handshakeRefusal(directory(undefined)), false, 'a missing peers.json adds no peer');
assert.equal(await handshakeRefusal(directory('not json')), false, 'a malformed peers.json adds no peer');
assert.equal(await handshakeRefusal(directory('["tmp/evil",3]')), false, 'relative and non-text entries are ignored');
assert.equal(await handshakeRefusal(directory('["/tmp/other"]')), false, 'an unlisted path stays refused');
assert.equal(await handshakeRefusal(directory('["/tmp/evil"]')), true, 'a path in peers.json is admitted');
gnome.exes.set(DAEMON_PID, '/usr/bin/tessera');
assert.equal(await handshakeRefusal(directory(undefined)), true, 'the system executable needs no peers.json');

gnome.done('ops_auth');
