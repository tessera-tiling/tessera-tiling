// SPDX-License-Identifier: GPL-3.0-or-later
// Plumbing shared by the fake-KWin harnesses (settle.js, observe.js, geometry.js, lifecycle.js):
// the script under test, the wire version, `signal`, the timers and the D-Bus bridge. What a fake
// workspace or window looks like differs per harness and stays there.
'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');

// The Rust runners pass the script this build ships (`package::main_js`) and the wire values of
// src/protocol.rs; no harness hard-codes them.
const MAIN = process.env.TESSERA_MAIN_JS;
assert.ok(MAIN, 'TESSERA_MAIN_JS is set by the Rust runner');
const PROTOCOL_VERSION = Number(process.env.TESSERA_PROTOCOL_VERSION);
assert.ok(Number.isInteger(PROTOCOL_VERSION), 'TESSERA_PROTOCOL_VERSION is set by the Rust runner');
const LIVENESS_MS = Number(process.env.TESSERA_LIVENESS_MS);
const BACKOFF_MIN_MS = Number(process.env.TESSERA_HELLO_BACKOFF_MIN_MS);
const BACKOFF_MAX_MS = Number(process.env.TESSERA_HELLO_BACKOFF_MAX_MS);
assert.ok(LIVENESS_MS && BACKOFF_MIN_MS && BACKOFF_MAX_MS, 'the timing values are set by the Rust runner');
const BUS = {
    service: process.env.TESSERA_BUS_NAME,
    objectPath: process.env.TESSERA_OBJECT_PATH,
    iface: process.env.TESSERA_INTERFACE,
};
assert.ok(BUS.service && BUS.objectPath && BUS.iface, 'the bus names are set by the Rust runner');

function signal() {
    const slots = [];
    return {
        connect: (f) => slots.push(f),
        disconnect: (f) => { const i = slots.indexOf(f); if (i >= 0) slots.splice(i, 1); },
        emit: (...args) => slots.slice().forEach((f) => f(...args)),
        count: () => slots.length,
    };
}

// A `QTimer` that records itself; `fire()` times out those started and not stopped.
function fakeTimers() {
    const timers = [];
    class QTimer {
        constructor() { this.timeout = signal(); this.interval = 0; this.singleShot = false; this.running = false; timers.push(this); }
        start() { this.running = true; }
        stop() { this.running = false; }
    }
    return { timers, QTimer, fire: () => timers.filter((t) => t.running).forEach((t) => { t.running = false; t.timeout.emit(); }) };
}

// The daemon as `callDBus` reaches it: `Hello` is acknowledged with `epoch()` at the daemon's
// version unless `refuseHello()`, `Push` is accepted unless `refusePush()`, `Hello` is never answered while `absent()`, `Poll` stays parked. `calls` has every call,
// `pushed` the Push frames, `dbus[method]` the callback of the latest call of that method.
function fakeBus({ epoch = () => 7, refusePush = () => false, absent = () => false, refuseHello = () => false } = {}) {
    const calls = [];
    const pushed = [];
    const dbus = {};
    function callDBus(service, objectPath, iface, method, text, cb) {
        assert.deepEqual({ service, objectPath, iface }, BUS, 'the script calls the daemon service');
        const frame = JSON.parse(text);
        calls.push({ method, frame, cb });
        dbus[method] = cb;
        if (method === 'Push') { pushed.push(frame); }
        if (method === 'Hello' && absent()) {
            return; // no daemon owns the name: callDBus never calls back
        }
        if (method === 'Hello') {
            assert.equal(frame.protocol_version, PROTOCOL_VERSION, 'the script speaks the daemon protocol version');
            cb(JSON.stringify(refuseHello()
                ? { type: 'refused', payload: { reason: 'busy' } }
                : { type: 'hello_ack', payload: { protocol_version: PROTOCOL_VERSION, session_epoch: epoch() } }));
        } else if (method === 'Push') {
            cb(JSON.stringify(refusePush() ? { type: 'refused', payload: { reason: 'stale' } } : { type: 'accepted' }));
        }
    }
    return { callDBus, calls, pushed, dbus };
}

// Runs main.js in a context made of exactly `globals`; returns the context.
function loadMain(globals) {
    vm.createContext(globals);
    vm.runInContext(fs.readFileSync(MAIN, 'utf8'), globals, { filename: 'main.js' });
    return globals;
}

module.exports = { LIVENESS_MS, BACKOFF_MIN_MS, BACKOFF_MAX_MS, signal, fakeTimers, fakeBus, loadMain };
