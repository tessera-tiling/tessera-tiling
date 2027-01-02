// SPDX-License-Identifier: GPL-3.0-or-later
// main.js as windows and sessions come and go, against a fake KWin: windows that exist when the
// script loads report their frames, a closed window is forgotten, a refusal addressed to a
// superseded session does not end the current one, and a lost session says Hello again by itself.
// Run by tests/script_settle.rs with `node`.
'use strict';
const assert = require('node:assert/strict');
const vm = require('node:vm');
const { BACKOFF_MAX_MS, BACKOFF_MIN_MS, LIVENESS_MS, fakeBus, fakeTimers, loadMain, signal } = require('./fake_kwin.js');

function fakeWindow(id, normalWindow = true) {
    let frame = { x: 0, y: 0, width: 100, height: 100 };
    const writes = [];
    return {
        internalId: id, normalWindow, moveable: true, resizeable: true, minimized: false,
        fullScreen: false, modal: false, desktops: [], caption: 't', resourceClass: 'app',
        transient: false, transientFor: null, maximizeMode: 0,
        frameGeometryChanged: signal(), clientGeometryChanged: signal(), decorationChanged: signal(), minSize: { width: 0, height: 0 },
        maxSize: { width: 16384, height: 16384 }, writes,
        get clientGeometry() { return frame; },
        get frameGeometry() { return frame; },
        set frameGeometry(target) { writes.push(target); frame = target; },
        setFrame(next) { frame = next; },
    };
}

// Boots main.js against a fake workspace holding `initial`. Hello is answered with the next
// epoch (7, 8, ...) unless `epochs` lists them; a Poll stays parked until the test answers it;
// `refusePush()` decides whether the daemon refuses a Push.
function boot(initial, refusePush = () => false, absent = () => false, epochs = null, refuseHello = undefined) {
    let clock = 100000;
    let nextEpoch = 7;
    const bus = fakeBus({ epoch: () => (epochs ? epochs.shift() : nextEpoch++), refusePush, absent, refuseHello });
    const timers = fakeTimers();
    const { calls } = bus;
    const ws = {
        windowList: () => initial, desktops: [], currentDesktop: null, activeWindow: null,
        screens: [], windowAdded: signal(), windowRemoved: signal(), windowActivated: signal(),
        currentDesktopChanged: signal(), desktopsChanged: signal(), screensChanged: signal(),
        cursorPosChanged: signal(), cursorPos: { x: 0, y: 0 }, under: null,
        windowAt() { return ws.under ? [ws.under] : []; },
    };
    const ctx = loadMain({
        console, JSON, Math, Map, Object, workspace: ws, Date: { now: () => clock },
        QTimer: timers.QTimer,
        callDBus: bus.callDBus,
    });
    const of = (method) => calls.filter((c) => c.method === method);
    const pushes = (kind) => of('Push').map((c) => c.frame).filter((f) => f.kind === kind);
    return {
        ws, calls, context: ctx,
        advance: (ms) => { clock += ms; },
        fire: timers.fire,
        // The interval of the one running retry or watch timer.
        delay: () => { const r = timers.timers.filter((t) => t.running); assert.equal(r.length, 1); return r[0].interval; },
        hellos: () => of('Hello').length,
        polls: () => of('Poll'),
        // Hands the script a command as the answer to the Poll it is parked in.
        command(op, payload, poll = of('Poll').at(-1)) {
            assert.ok(poll, 'the script is parked in Poll');
            poll.cb(JSON.stringify({ type: 'command', payload: { op, payload } }));
        },
        responses: () => pushes('response').map((f) => f.frame.response),
        events: (name) => pushes('event').filter((f) => f.frame.event === name).map((f) => f.frame.payload),
        // [ids, windows]: what the script still holds of the windows it has seen.
        held: () => Array.from(vm.runInContext('[ids.size, windows.size]', ctx)),
    };
}

const failed = [];
const only = process.env.TESSERA_SCENARIO;
let ran = 0;
function scenario(name, run) {
    if (only && name !== only) { return; }
    ran += 1;
    try { run(); } catch (error) { failed.push(`${name}: ${error.message.split('\n')[0]}`); }
}

const target = { x: 10, y: 20, width: 300, height: 200 };

// 1. Every window reports its native type to the Rust verdict.
scenario('existing windows are hooked', () => {
    const w1 = fakeWindow('w1');
    const w2 = fakeWindow('w2');
    const dialog = fakeWindow('d1', false);
    const s = boot([w1, w2, dialog]);
    assert.deepEqual([w1, w2, dialog].map((w) => w.frameGeometryChanged.count()), [1, 1, 1]);
    s.command('request_snapshot_page', { epoch: 7, page_index: 0 }); // gives the windows their ids
    w2.setFrame(target);
    w2.frameGeometryChanged.emit();
    assert.deepEqual(s.events('window_frame_changed'), [{ window_id: 2, window_type: 'normal', frame: target, seq: 1, epoch: 7 }]);
    const late = fakeWindow('w3');
    s.ws.windowAdded.emit(late);
    assert.equal(late.frameGeometryChanged.count(), 1);
});

scenario('late decoration invalidates the snapshot', () => {
    const w = fakeWindow('w1');
    const s = boot([w]);
    s.command('request_snapshot_page', { epoch: 7, page_index: 0 });
    w.decorationChanged.emit();
    assert.equal(s.events('window_frame_changed').length, 1);
    w.clientGeometryChanged.emit();
    assert.equal(s.events('window_frame_changed').length, 2);
});

// 1b. A removed desktop has the inventory read again, and the page names the desktops that stay.
scenario('a removed desktop is reported', () => {
    const k = boot([]);
    k.ws.desktops = [{ id: 'a' }, { id: 'b' }, { id: 'c' }];
    k.ws.currentDesktop = k.ws.desktops[2];
    const before = k.events('outputs_changed').length;
    k.ws.desktops = [k.ws.desktops[0], k.ws.desktops[2]];
    k.ws.desktopsChanged.emit();
    k.fire();
    assert.equal(k.events('outputs_changed').length, before + 1);
    k.command('request_snapshot_page', { epoch: 7, page_index: 0 });
    k.fire();
    assert.ok(!('workspace_keys' in k.responses().at(-1).payload), 'an older daemon does not ask');
    k.command('request_snapshot_page', { epoch: 7, page_index: 0, include_workspace_keys: true });
    k.fire();
    const page = k.responses().at(-1).payload;
    assert.equal(page.active_workspace, 2);
    assert.equal(page.workspace_keys.join(), 'a,c');
});

// 2. A closed window is forgotten: reported once, not addressable or brought back.
scenario('a closed window is forgotten', () => {
    const w1 = fakeWindow('w1');
    const s = boot([w1]);
    s.command('request_snapshot_page', { epoch: 7, page_index: 0 });
    assert.deepEqual(s.held(), [1, 1]);
    s.ws.windowRemoved.emit(w1);
    assert.deepEqual(s.events('window_disappeared').map((e) => e.window_id), [1]);
    assert.deepEqual(s.held(), [0, 0], 'the closed window is dropped from both maps');
    w1.frameGeometryChanged.emit(); // a frame signal the closing window may still send
    assert.equal(s.events('window_frame_changed').length, 0);
    assert.deepEqual(s.held(), [0, 0], 'a late signal does not register it again');
    const ops = [
        ['focus_window', {}],
        ['move_resize_window', { frame: target }],
        ['set_window_state', { action: 'maximize' }],
        ['move_window_to_workspace', { workspace_id: 1 }],
    ];
    ops.forEach(([op, extra], i) => {
        s.command(op, { epoch: 7, operation_id: i + 1, window_id: 1, ...extra });
        const response = s.responses().at(-1);
        assert.equal(response.payload.status, 'denied', op);
        assert.equal(response.payload.detail.reason, 'unknown window', op);
    });
    assert.deepEqual(w1.writes, [], 'nothing was written to the closed window');
    assert.equal(s.ws.activeWindow, null);
});

// 3. A refusal addressed to a superseded session does not end the session that replaced it.
scenario('a superseded refusal is ignored', () => {
    let refuse = false;
    const w1 = fakeWindow('w1');
    const s = boot([w1], () => refuse);
    const stale = s.polls().at(-1); // parked in session 7
    // The daemon refuses a Push: session 7 is over, and the next event after the backoff says Hello.
    refuse = true;
    s.ws.windowActivated.emit(w1);
    refuse = false;
    s.advance(6000);
    s.ws.windowActivated.emit(w1);
    assert.equal(s.hellos(), 2);
    assert.equal(s.polls().at(-1).frame.epoch, 8);
    // The daemon answers the old Poll once the new Hello superseded it, or garbles the reply.
    stale.cb(JSON.stringify({ type: 'refused', payload: { reason: 'superseded' } }));
    stale.cb('not json');
    s.command('request_snapshot_page', { epoch: 8, page_index: 0 });
    assert.equal(s.responses().length, 1, 'session 8 still serves commands');
    assert.equal(s.calls.filter((c) => c.frame.kind === 'response').at(-1).frame.frame.epoch, 8);
    // A refusal addressed to the current session still ends it: the next event says Hello again.
    s.polls().at(-1).cb(JSON.stringify({ type: 'refused', payload: { reason: 'stale epoch' } }));
    s.advance(BACKOFF_MIN_MS + 1);
    s.ws.windowActivated.emit(w1);
    assert.equal(s.hellos(), 3);
});

// 4. An operation outside the closed set is refused in-band and touches nothing, whatever it carries.
scenario('an unknown operation is refused and applied to nothing', () => {
    const w1 = fakeWindow('w1');
    const s = boot([w1]);
    s.command('request_snapshot_page', { epoch: 7, page_index: 0 });
    ['eval', 'spawn', 'format_disk'].forEach((op, i) => {
        const answered = s.responses().length;
        s.command(op, { epoch: 7, operation_id: i + 1, window_id: 1, code: 'workspace.activeWindow = null' });
        assert.equal(s.responses().length, answered + 1, `${op}: one answer`);
        assert.deepEqual(s.responses().at(-1), { type: 'refused', payload: { reason: 'unknown operation' } }, op);
    });
    assert.deepEqual(w1.writes, [], 'nothing was written to the window');
    assert.equal(s.ws.activeWindow, null);
});

// 5. A snapshot is cut into pages of at most MAX_WINDOWS_PER_PAGE, the daemon's announced cap;
//    an uncut page would make the daemon reject the whole snapshot.
scenario('a snapshot page holds at most MAX_WINDOWS_PER_PAGE windows', () => {
    const s = boot(Array.from({ length: 300 }, (_, i) => fakeWindow(`w${i}`)));
    const limit = vm.runInContext('MAX_WINDOWS_PER_PAGE', s.context);
    const count = 300;
    const sizes = [0, 1].map((page_index) => {
        s.command('request_snapshot_page', { epoch: 7, page_index });
        const page = s.responses().at(-1).payload;
        assert.equal(page.total_pages, Math.ceil(count / limit));
        return page.windows.length;
    });
    assert.deepEqual(sizes, [limit, count - limit]);
});

// 5b. A snapshot window names its parent by wire id (`Window.transientFor`): a child listed on
//     page 0 before its parent on page 1 keeps the parent's id, and so does a child whose parent
//     page is never requested or whose parent is listed nowhere (never 'none').
scenario('a child keeps its parent id across snapshot pages', () => {
    const all = Array.from({ length: 300 }, (_, i) => fakeWindow(`w${i}`));
    const ghost = fakeWindow('ghost');
    const transient = (w, parent) => Object.assign(w, { transient: true, transientFor: parent });
    transient(all[0], all[299]);
    transient(all[1], ghost);
    transient(all[2], {});
    const s = boot(all);
    const page = (page_index) => {
        s.command('request_snapshot_page', { epoch: 7, page_index });
        return s.responses().at(-1).payload;
    };
    const p0 = page(0);
    const [child, orphan, anonymous, plain] = p0.windows;
    assert.equal(typeof child.parent.id, 'number');
    assert.equal(typeof orphan.parent.id, 'number');
    assert.notEqual(child.parent.id, orphan.parent.id);
    assert.deepEqual([anonymous.parent, plain.parent], ['transient_without_identity', 'none']);
    assert.deepEqual(Object.keys(child.state).sort(),
        ['fixed_size', 'fullscreen', 'iconic', 'maximized', 'modal', 'sticky'], 'every fact is sent');
    const parent = page(1).windows.at(-1);
    assert.deepEqual([parent.id, parent.parent], [child.parent.id, 'none']);
    assert.equal(page(0).windows[0].parent.id, child.parent.id, 'the id is stable');
});

// 5c. A fact KWin does not expose is null, never false; an unexposed parent is 'unknown'.
scenario('an unread fact is null and an unread parent unknown', () => {
    const w = fakeWindow('w1');
    delete w.fullScreen;
    delete w.maximizeMode;
    delete w.transient;
    delete w.transientFor;
    const s = boot([w]);
    s.command('request_snapshot_page', { epoch: 7, page_index: 0 });
    const [win] = s.responses().at(-1).payload.windows;
    assert.deepEqual([win.state.fullscreen, win.state.maximized, win.state.iconic, win.parent], [null, null, false, 'unknown']);
});

// 6. Pointer entries include native type facts for the Rust verdict.
scenario('the pointer entering a managed window is reported once per entry', () => {
    const w1 = fakeWindow('w1');
    const w2 = fakeWindow('w2');
    const panel = fakeWindow('p1', false);
    const s = boot([w1, w2, panel]);
    s.command('request_snapshot_page', { epoch: 7, page_index: 0 }); // gives the windows their ids
    const move = (under) => { s.ws.under = under; s.ws.cursorPosChanged.emit(); };
    const entered = () => s.events('pointer_entered').map((e) => e.window_id);
    move(w1);
    move(w1);
    move(w2);
    move(panel);
    move(null);
    move(w2);
    assert.deepEqual(entered(), [1, 2, 3, 2]);
    assert.deepEqual(s.events('pointer_entered').map((e) => e.window_type), ['normal', 'normal', 'system', 'normal']);
    assert.deepEqual(s.events('pointer_entered').map((e) => e.seq), [1, 2, 3, 4]);
});

// 7. With the daemon absent at load and no window event after, the script retries Hello on its own
//    timer, with the backoff, and stops once connected.
scenario('Hello is retried without a window event until connected', () => {
    let absent = true;
    const s = boot([fakeWindow('w1')], () => false, () => absent);
    assert.equal(s.hellos(), 1);
    s.advance(BACKOFF_MIN_MS);
    s.fire();
    assert.equal(s.hellos(), 2, 'first retry after the 5 s backoff');
    absent = false;
    s.advance(BACKOFF_MIN_MS);
    s.fire();
    assert.equal(s.hellos(), 3);
    assert.equal(s.polls().length, 1, 'connected: parked in Poll');
    s.advance(BACKOFF_MAX_MS);
    s.polls().at(-1).cb(JSON.stringify({ type: 'idle' })); // the daemon answers a parked Poll within its poll window
    s.fire();
    assert.equal(s.hellos(), 3, 'no retry once connected');
});

// A refused Hello arms the next delay of the schedule, and an accepted one starts it over.
scenario('a refused Hello waits longer and an accepted one starts over', () => {
    let refusals = 2;
    let absent = false;
    const s = boot([fakeWindow('w1')], () => false, () => absent, null, () => refusals-- > 0);
    assert.deepEqual([s.hellos(), s.delay()], [1, 10000], 'the delay after the first refusal');
    s.advance(10000);
    s.fire();
    assert.deepEqual([s.hellos(), s.delay()], [2, 20000], 'the delay after the second refusal');
    s.advance(20000);
    s.fire();
    assert.equal(s.hellos(), 3);
    assert.equal(s.polls().length, 1, 'accepted: parked in Poll');
    // The session ends and the next Hello goes unanswered: the schedule is back at its start.
    absent = true;
    s.advance(LIVENESS_MS);
    s.fire();
    assert.deepEqual([s.hellos(), s.delay()], [4, BACKOFF_MIN_MS], 'the first delay again');
});

// 8. The script says Hello as it loads, with no window open and no window event after.
scenario('Hello is sent at load with no window open', () => {
    const s = boot([]);
    assert.equal(s.hellos(), 1);
    assert.equal(s.polls().length, 1, 'connected: parked in Poll');
});

// 9. A Poll the daemon never answers (callDBus drops the callback on a D-Bus error, e.g. a daemon
//    stalled past the call timeout) ends the session: Hello is said again with no window event.
scenario('a dead Poll ends the session and Hello is retried without a window event', () => {
    const s = boot([fakeWindow('w1')]);
    assert.equal(s.polls().length, 1, 'connected: parked in Poll');
    s.advance(LIVENESS_MS);
    s.fire();
    assert.equal(s.hellos(), 2, 'Hello once the Poll chain is silent for the liveness window');
    assert.equal(s.polls().at(-1).frame.epoch, 8, 'the new session polls');
});

// 10. A refusal of the current session arms the Hello retry: no window event is needed to reconnect.
scenario('a refused Poll arms the Hello retry', () => {
    const s = boot([fakeWindow('w1')]);
    s.polls().at(-1).cb(JSON.stringify({ type: 'refused', payload: { reason: 'no session' } }));
    s.advance(BACKOFF_MIN_MS);
    s.fire();
    assert.equal(s.hellos(), 2);
    assert.equal(s.polls().at(-1).frame.epoch, 8);
});

// 11. A daemon that restarted while the script stayed loaded is served the open windows again:
//     the Hello retry reconnects with no window event and the new session re-reports them.
scenario('a restarted daemon gets the open windows again', () => {
    const w1 = fakeWindow('w1');
    const s = boot([w1]);
    s.command('request_snapshot_page', { epoch: 7, page_index: 0 });
    const id = s.responses().at(-1).payload.windows[0].id;
    s.advance(LIVENESS_MS);
    s.fire();
    assert.equal(s.hellos(), 2, 'Hello retried without a window event');
    assert.equal(s.polls().at(-1).frame.epoch, 8, 'the restarted daemon serves a new session');
    s.command('request_snapshot_page', { epoch: 8, page_index: 0 });
    const page = s.responses().at(-1).payload;
    assert.equal(page.epoch, 8);
    assert.deepEqual(page.windows.map((w) => w.id), [id], 'the open window is reported again');
});

// 12. A restarted daemon numbers its sessions from the start again, so the new session may carry
//     the epoch of the old one. A late answer to a call of the old session neither ends the new
//     session nor starts a second Poll chain.
scenario('a late answer from a restarted daemon leaves the same-numbered new session alone', () => {
    let refuse = false;
    const w1 = fakeWindow('w1');
    const s = boot([w1], () => refuse, () => false, [7, 7]);
    const stale = s.polls().at(-1); // parked in the old daemon's session 7
    refuse = true; // the old daemon is gone: the new one has no session yet
    s.ws.windowActivated.emit(w1);
    refuse = false;
    s.advance(BACKOFF_MIN_MS);
    s.fire();
    assert.equal(s.hellos(), 2);
    assert.equal(s.polls().at(-1).frame.epoch, 7, 'the new daemon reissued epoch 7');
    const polls = s.polls().length;
    stale.cb(JSON.stringify({ type: 'idle' }));
    assert.equal(s.polls().length, polls, 'the old Poll chain does not resume');
    stale.cb(JSON.stringify({ type: 'refused', payload: { reason: 'superseded' } }));
    s.advance(BACKOFF_MIN_MS + 1);
    s.fire();
    s.ws.windowActivated.emit(w1);
    assert.equal(s.hellos(), 2, 'the new session stands');
    s.command('request_snapshot_page', { epoch: 7, page_index: 0 });
    assert.equal(s.responses().length, 1, 'the new session still serves commands');
});

scenario('resize stays a resize even after the grab flags clear', () => {
    const w = fakeWindow('w');
    w.interactiveMoveResizeStarted = signal();
    w.interactiveMoveResizeFinished = signal();
    const s = boot([w]);
    s.command('request_snapshot_page', { epoch: 7, page_index: 0 });
    const before = w.frameGeometry;
    w.resize = true;
    w.interactiveMoveResizeStarted.emit();
    w.setFrame(target);
    w.frameGeometryChanged.emit();
    w.resize = false;
    w.interactiveMoveResizeFinished.emit();
    assert.deepEqual(s.events('window_resize_started').map(e => e.frame), [before]);
    assert.deepEqual(s.events('window_frame_changed').map(e => e.frame), [target]);
    assert.deepEqual(s.events('window_resize_finished').map(e => e.frame), [target]);
    assert.deepEqual(s.events('window_drag_started'), []);
    assert.deepEqual(s.events('window_drag_finished'), []);
    assert.ok(s.calls.find(c => c.method === 'Hello').frame.supported_operations.includes('window_resize_started'));
});

assert.ok(ran, `no scenario is named ${only}`);
assert.deepEqual(failed, []);
console.log('lifecycle: ok');
