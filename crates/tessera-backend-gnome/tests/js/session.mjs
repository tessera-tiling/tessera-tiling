// Loads the shipped extension.js unmodified against fake gi modules, runs three
// socket sessions and prints what the extension did as JSON for tests/js_session.rs.
// Usage: node session.mjs <path/to/extension.js>
import { DAEMON_PID, FakeConnection, PROTOCOL_VERSION, fakeExtensionDirectory, installShell, nextSessionEpoch, tick } from './fake_gi.mjs';

const SOCKET_DIR = '/run/user/fake';
const gnome = installShell();
const { advance, exes, state } = gnome;

const window = gnome.makeWindow(7);
state.windows = [window];

const Extension = await gnome.load(process.argv[2]);

const ext = new Extension();
ext.enable();
const socketOps = { chmods: [...gnome.chmods], renames: [...gnome.renames] }; // later scenarios enable fresh extensions

async function session() {
    const conn = new FakeConnection();
    gnome.incoming(conn);
    conn.send({ op: 'handshake', payload: { protocol_version: PROTOCOL_VERSION, session_epoch: nextSessionEpoch() } });
    await tick();
    window.emit('position-changed');
    window.emit('size-changed');
    await tick();
    const frames = conn.frames();
    const ack = frames.find(f => f.type === 'handshake_ack');
    const events = frames.filter(f => f.event === 'window_frame_changed');
    conn.close();
    conn.input.push(new Uint8Array(0)); // EOF: lets _readFrames end and drop the connection state
    await tick();
    return {
        epoch: ack.payload.session_epoch,
        event_epochs: events.map(e => e.payload.epoch),
        seqs: events.map(e => e.payload.seq),
    };
}

const sessions = [];
for (let i = 0; i < 3; i++) sessions.push(await session());

// Peer cap: 12 peers that never handshake. Beyond the cap the oldest peer that has not handshaken
// makes room for each newcomer, so the newest 8 stay and the oldest 4 were closed by the Shell.
const capConns = [];
for (let i = 0; i < 12; i++) {
    const conn = new FakeConnection();
    capConns.push(conn);
    gnome.incoming(conn);
}
await tick();
const cap = {
    opened: capConns.filter(c => !c.closed).length,
    refused: capConns.filter(c => c.closed).length,
    oldest_closed: capConns.slice(0, 4).every(c => c.closed),
    newest_open: capConns.slice(4).every(c => !c.closed),
};
for (const conn of capConns) conn.close();
ext.disable();

// A fresh extension per scenario; `accept` connects a peer, handshaking it unless told not to.
// `peers` is the text of the peers.json the install step wrote next to metadata.json, if any.
async function scenario(body, peers) {
    gnome.resetTimers();
    const e = new Extension(peers === undefined ? undefined : { dir: fakeExtensionDirectory({ 'peers.json': peers }) });
    e.enable();
    const accept = async (handshake = true, pid = DAEMON_PID) => {
        const conn = new FakeConnection(pid);
        gnome.incoming(conn);
        if (handshake) {
            conn.send({ op: 'handshake', payload: { protocol_version: PROTOCOL_VERSION, session_epoch: nextSessionEpoch() } });
            await tick();
        }
        return conn;
    };
    const result = await body(accept);
    e.disable();
    return result;
}

const limits = {};
limits.handshake_deadline = await scenario(async accept => {
    const silent = await accept(false);
    await advance(7);
    const alive_before = !silent.closed;
    await advance(2);
    return { alive_before, closed_after: silent.closed };
});
limits.handshake_deadline_late_timer = await scenario(async accept => {
    await advance(0.5);
    const silent = await accept(false);
    await advance(8.1);
    return { closed_by_deadline: silent.closed };
});
limits.handshake_clears_the_deadline = await scenario(async accept => {
    const conn = await accept(true);
    await advance(60);
    return { alive: !conn.closed };
});
limits.idle_deadline = await scenario(async accept => {
    const quiet = await accept(true);
    await advance(599);
    const alive_at_599 = !quiet.closed;
    await advance(2); // 601 s
    return { alive_at_599, quiet_closed_at_601: quiet.closed };
});
limits.idle_deadline_chatty = await scenario(async accept => {
    const chatty = await accept(true);
    await advance(500);
    chatty.send({ op: 'noop' });
    await tick();
    await advance(101); // 601 s after accept
    const chatty_alive_at_601 = !chatty.closed;
    await advance(500); // 1101 s: 601 s after the last request
    return { chatty_alive_at_601, chatty_closed_later: chatty.closed };
});
limits.daemon_reserved_slot = await scenario(async accept => {
    const squatters = [];
    for (let i = 0; i < 8; i++) squatters.push(await accept(false));
    const daemon = await accept(true);
    return {
        acked: daemon.frames().some(f => f.type === 'handshake_ack'),
        daemon_open: !daemon.closed,
        oldest_squatter_closed: squatters[0].closed,
        open_squatters: squatters.filter(c => !c.closed).length,
    };
});
// One controller: the second peer that handshakes is refused explicitly and closed, the daemon is untouched.
limits.second_controller = await scenario(async accept => {
    const daemon = await accept(true);
    const intruder = await accept(true);
    return {
        daemon_acked: daemon.frames().some(f => f.type === 'handshake_ack'),
        daemon_open: !daemon.closed,
        intruder_frames: intruder.frames(),
        intruder_closed: intruder.closed,
    };
});
// A refused second peer does not hold or disturb the slot; controller loss frees it for the next peer.
limits.controller_loss_frees_slot = await scenario(async accept => {
    const daemon = await accept(true);
    const intruder = await accept(true);
    daemon.close();
    daemon.input.push(new Uint8Array(0)); // EOF: the controller is gone
    await tick();
    const successor = await accept(true);
    return {
        intruder_closed: intruder.closed,
        successor_acked: successor.frames().some(f => f.type === 'handshake_ack'),
        successor_open: !successor.closed,
    };
});
// A peer that never handshook cannot act: its requests are refused, whatever op they name.
limits.unhandshaken_peer_cannot_act = await scenario(async accept => {
    const daemon = await accept(true);
    const stranger = await accept(false);
    stranger.send({ op: 'unregister_hotkeys', payload: { epoch: 1, operation_id: 1 }, token: 'whatever' });
    stranger.send({ op: 'request_snapshot_page', payload: { epoch: 1, page_index: 0, include_titles: true }, token: 'whatever' });
    await tick();
    return {
        stranger_types: stranger.frames().map(f => f.type),
        daemon_open: !daemon.closed,
    };
});
// Every request carries the token issued at the handshake: a wrong one is refused and answers nothing, the right one is answered.
limits.token = await scenario(async accept => {
    const daemon = await accept(true);
    const issued = daemon.frames().find(f => f.type === 'handshake_ack').payload.session_token;
    const ask = async token => {
        const before = daemon.frames().length;
        daemon.send({ op: 'unregister_hotkeys', payload: { epoch: daemon.frames()[0].payload.session_epoch, operation_id: 1 }, token });
        await tick();
        return daemon.frames().slice(before).map(f => [f.type, f.payload.reason ?? null]);
    };
    return {
        issued,
        right: await ask(issued),
        wrong: await ask('0'.repeat(32)),
        missing: await ask(undefined),
        open: !daemon.closed,
    };
});
limits.byte_bucket_caps_at_burst = await scenario(async accept => {
    const peer = await accept(true);
    const pad = 'x'.repeat(900000);
    const answered = () => peer.frames().filter(f => f.type === 'refused').length;
    for (let i = 0; i < 2; i++) peer.send({ op: 'noop', pad });
    await tick();
    const drained = answered();
    await advance(1); // a second refills 1 MiB: the next frame fits
    peer.send({ op: 'noop', pad });
    await tick();
    const after_one_second = answered();
    const open_after_refill = !peer.closed;
    await advance(500); // a long silence (under the idle deadline) refills no more than the burst
    for (let i = 0; i < 3; i++) peer.send({ op: 'noop', pad });
    await tick();
    return {
        drained,
        after_one_second,
        open_after_refill,
        answered_after_silence: answered() - after_one_second,
        closed_after_silence: peer.closed,
    };
});
limits.byte_limit = await scenario(async accept => {
    const big = await accept(false);
    const steady = await accept(true);
    const pad = 'x'.repeat(900000);
    for (let i = 0; i < 3; i++) big.send({ op: 'noop', pad });
    await tick();
    const answered = big.frames().filter(f => f.type === 'refused').length;
    // 600 KB a second stays under the sustained byte rate, however long the peer stays.
    const chunk = 'x'.repeat(600000);
    for (let i = 0; i < 20; i++) {
        steady.send({ op: 'noop', pad: chunk });
        await advance(1);
    }
    return { big_closed: big.closed, big_answered: answered, steady_open: !steady.closed };
});
limits.rate_limit = await scenario(async accept => {
    const flood = await accept(false);
    const steady = await accept(true);
    for (let i = 0; i < 400; i++) flood.send({ op: 'noop' });
    await tick();
    const refused = flood.frames().filter(f => f.type === 'refused').length;
    // One request per second never runs dry, however long the peer stays.
    for (let i = 0; i < 600; i++) {
        steady.send({ op: 'noop' });
        await advance(1);
    }
    return { flood_closed: flood.closed, flood_answered: refused, steady_open: !steady.closed };
});

// The controller must be the Tessera executable: another binary, an unreadable or deleted `exe`
// and a missing pid are refused by name and closed; the executables the peers file lists are admitted (relative or non-text entries are ignored).
const foreign = {};
exes.set(5001, '/usr/bin/python3');
exes.set(5002, '/usr/bin/tessera (deleted)');
exes.set(5003, '/home/fake/.cargo/bin/tessera');
exes.set(5004, '/opt/test/wayland_live-0123');
exes.set(5006, '/usr/local/bin/tessera');
// The peers file the installer writes for the fake home, generated by the Rust side.
const HOME_PEERS = process.env.TESSERA_PEERS_MANIFEST;
const refusedPeer = async (pid, peers) => scenario(async accept => {
    const peer = await accept(true, pid);
    return { frames: peer.frames(), closed: peer.closed };
}, peers);
foreign.other_executable = await refusedPeer(5001);
foreign.deleted_executable = await refusedPeer(5002);
foreign.unreadable_executable = await refusedPeer(5999);
foreign.no_pid = await refusedPeer(0);
foreign.home_executable_without_peers_file = await refusedPeer(5003);
foreign.home_executable = await refusedPeer(5003, HOME_PEERS);
foreign.unlisted_test_binary = await refusedPeer(5004, HOME_PEERS);
foreign.listed_test_binary = await refusedPeer(
    5004,
    '["/home/fake/.cargo/bin/tessera","relative/ignored",7,"/opt/test/wayland_live-0123"]',
);
foreign.malformed_peers_file = await refusedPeer(5003, 'not json');
// An empty list admits only the system executables; a foreign path stays refused.
foreign.system_executable_with_empty_list = await refusedPeer(5006, '[]');
foreign.foreign_executable_with_empty_list = await refusedPeer(5001, '[]');
// A refused foreign peer leaves the slot free: the daemon that comes next is the controller.
foreign.slot_after_refusal = await scenario(async accept => {
    const intruder = await accept(true, 5001);
    const daemon = await accept(true);
    return {
        intruder_closed: intruder.closed,
        daemon_acked: daemon.frames().some(f => f.type === 'handshake_ack'),
    };
});

console.log(JSON.stringify({ ...socketOps, sessions, cap, limits, foreign, socket_path: `${SOCKET_DIR}/tessera-gnome.sock` }));
