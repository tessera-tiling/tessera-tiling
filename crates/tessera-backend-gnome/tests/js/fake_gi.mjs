// Fakes shared by the GNOME extension harnesses (ops_*.mjs, hotkeys.mjs, indicator.mjs, session.mjs): the Gio
// stream and connection doubles, GObject-style signals, the Shell they run in, the extension loader and
// the wire version.
import assert from 'node:assert/strict';
import { randomBytes, randomUUID } from 'node:crypto';
import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

// The Rust runners pass `PROTOCOL_VERSION` of src/protocol.rs; no harness hard-codes it.
export const PROTOCOL_VERSION = Number(process.env.TESSERA_PROTOCOL_VERSION);
assert.ok(Number.isInteger(PROTOCOL_VERSION), 'TESSERA_PROTOCOL_VERSION is set by the Rust runner');

// The Shell the extension declares support for (`shell-version` of metadata.json); the fake reports that major.
const metadata = JSON.parse(readFileSync(join(dirname(fileURLToPath(import.meta.url)), '../../extension/metadata.json'), 'utf8'));
export const SHELL_MAJOR = Number(metadata['shell-version'][0]);
assert.ok(Number.isInteger(SHELL_MAJOR), 'metadata.json names a Shell version');

// Gio.File('/dev/urandom').read(): the stream the extension draws its session token from.
export const urandom = { read_bytes: n => ({ get_data: () => Uint8Array.from(randomBytes(n)) }), close() {} };

export const cancelled = () => new Error('G_IO_ERROR_CANCELLED');
export const connections = []; // every FakeConnection, so a case can look back at all of them

// Gio.Cancellable: cancel() is idempotent and runs the connected handlers once.
export class FakeCancellable {
    constructor() { this.c = false; this.handlers = []; }
    cancel() { if (!this.c) { this.c = true; this.handlers.forEach(fn => fn()); } }
    is_cancelled() { return this.c; }
    connect(fn) { this.handlers.push(fn); }
}

export class FakeStream {
    constructor() { this.queue = []; this.waiters = []; }
    push(bytes) { const w = this.waiters.shift(); if (w) w(bytes); else this.queue.push(bytes); }
    read_bytes_async(n, _priority, cancellable) {
        const take = bytes => {
            const part = bytes.slice(0, n);
            if (bytes.length > n) this.queue.unshift(bytes.slice(n));
            return { get_data: () => part };
        };
        if (cancellable?.is_cancelled()) return Promise.reject(cancelled());
        if (this.queue.length) return Promise.resolve(take(this.queue.shift()));
        return new Promise((res, rej) => {
            const waiter = b => res(take(b));
            this.waiters.push(waiter);
            cancellable?.connect(() => {
                const at = this.waiters.indexOf(waiter);
                if (at >= 0) { this.waiters.splice(at, 1); rej(cancelled()); }
            });
        });
    }
}

// Gio.OutputStream.write_bytes_async as the Shell sees it: one operation at a time (a second one
// fails PENDING), at most `chunk` bytes taken per call, parked while `stalled` (a peer that does
// not read) and rejected when its cancellable fires. The bytes are copied at the call, as GJS does.
export class FakeOutput {
    constructor(chunks) {
        Object.assign(this, {
            chunks, calls: 0, syncWrites: 0, cancelledWrites: 0, pending: false, stalled: false, chunk: Infinity, error: null, parked: null,
        });
    }
    // The blocking write the Shell must never make: counted, so the end of the run can name it.
    write_all(frame) { this.syncWrites++; this.chunks.push(Uint8Array.from(frame)); }
    write_bytes_async(bytes, _priority, cancellable) {
        this.calls++;
        if (this.pending) return Promise.reject(new Error('G_IO_ERROR_PENDING'));
        const data = Uint8Array.from(bytes);
        this.pending = true;
        const finish = () => {
            this.pending = false;
            if (this.error) throw this.error;
            const part = data.slice(0, this.chunk);
            this.chunks.push(part);
            return part.length;
        };
        return new Promise((res, rej) => {
            const settle = () => { try { res(finish()); } catch (e) { rej(e); } };
            if (!this.stalled) return settle();
            this.parked = settle;
            cancellable.connect(() => {
                if (this.parked !== settle) return;
                this.parked = null;
                this.pending = false;
                this.cancelledWrites++;
                rej(cancelled());
            });
        });
    }
    release() { this.stalled = false; const settle = this.parked; this.parked = null; if (settle) settle(); }
}

// The core picks each handshake's epoch; a fake daemon takes the next one, strictly increasing.
let sessionEpochClock = 0;
export const nextSessionEpoch = () => ++sessionEpochClock;
export const DAEMON_PID = 4242; // the Tessera executable's fake pid

export class FakeConnection {
    constructor(pid = DAEMON_PID) {
        connections.push(this);
        this.input = new FakeStream();
        this.chunks = [];
        this.out = new FakeOutput(this.chunks);
        this.closed = false;
        this.pid = pid;
    }
    // The default peer is the Tessera executable; `exes` of the shell harness names what any other pid runs.
    get_socket() { return { get_credentials: () => ({ get_unix_user: () => 1000, get_unix_pid: () => this.pid }) }; }
    get_input_stream() { return this.input; }
    get_output_stream() { return this.out; }
    close() { this.closed = true; this.framesAtClose = this.frames().length; }
    send(obj) {
        // After the handshake a peer presents the token it was issued, unless the case sets `token` itself.
        const ack = obj.op === 'handshake' || 'token' in obj ? null : this.frames().filter(f => f.type === 'handshake_ack').pop();
        if (ack) obj = { ...obj, token: ack.payload.session_token };
        const body = new TextEncoder().encode(JSON.stringify(obj));
        const frame = new Uint8Array(4 + body.length);
        new DataView(frame.buffer).setUint32(0, body.length, false);
        frame.set(body, 4);
        this.input.push(frame);
    }
    // What the peer reads: the byte stream cut into length-prefixed frames, complete ones only.
    frames() {
        const all = Buffer.concat(this.chunks);
        const out = [];
        for (let at = 0; at + 4 <= all.length;) {
            const end = at + 4 + all.readUInt32BE(at);
            if (end > all.length) break;
            out.push(JSON.parse(all.subarray(at + 4, end).toString()));
            at = end;
        }
        return out;
    }
}

// The Gio.File of the installed extension directory the Shell hands to the extension: only
// `get_child(name).load_contents()` is faked, over `files` (name -> text). A missing name throws.
export const fakeExtensionDirectory = files => ({
    get_child: name => ({
        load_contents: () => {
            if (!(name in files)) throw new Error(`${name}: No such file or directory`);
            return [true, new TextEncoder().encode(files[name]), null];
        },
    }),
});

// Anything with GObject-style connect/disconnect; `listeners()` counts what is still attached.
export class Signals {
    constructor() { this._h = new Map(); this._next = 1; }
    connect(name, fn) { const id = this._next++; this._h.set(id, [name, fn]); return id; }
    disconnect(id) { this._h.delete(id); }
    emit(name, ...args) { [...this._h.values()].filter(([n]) => n === name).forEach(([, fn]) => fn(...args)); }
    listeners() { return this._h.size; }
}

// Every `*.js` next to the entry point `file` is a module of the extension. The only gi import form they use is
// `import X from 'gi://X';`: each one reads the fake `globalThis.__gi.X`, which the harness sets before loading.
// `rewrite` patches anything else, in every module. The rewritten copies sit in a directory of their own, where the
// relative imports between the modules resolve as they do in the Shell.
async function importRewritten(file, rewrite, name) {
    const source = dirname(file);
    const copy = mkdtempSync(join(tmpdir(), 'tessera-extension-'));
    try {
        writeFileSync(join(copy, 'package.json'), '{"type":"module"}');
        for (const module of readdirSync(source).filter(entry => entry.endsWith('.js'))) {
            writeFileSync(join(copy, module), rewrite(readFileSync(join(source, module), 'utf8').replace(
                /^import (\w+) from 'gi:\/\/(\w+)';$/gm,
                (_, local, mod) => `const ${local} = globalThis.__gi.${mod};`,
            )));
        }
        return await import(pathToFileURL(join(copy, name)).href);
    } finally {
        rmSync(copy, { recursive: true, force: true });
    }
}

// The extension class: the default export of the entry point `file`.
export async function loadExtension(file, rewrite = s => s) {
    return (await importRewritten(file, rewrite, basename(file))).default;
}

// The exports of a module next to the entry point `file` (`name` is its file name, e.g. 'transport.js').
export const loadModule = (file, name, rewrite = s => s) => importRewritten(file, rewrite, name);

export const tick = async () => { for (let i = 0; i < 10; i++) await new Promise(r => setImmediate(r)); };

// The Shell the harnesses run the extension in: the fake gi modules (socket service, timers, clock,
// /proc), the display, workspaces and windows. A harness adds the gi modules it needs, then `load`s.
// `exes` is the fake /proc (pid -> target of /proc/<pid>/exe; an absent pid has an unreadable one),
// `log` records listener and socket-path calls in order, `chmods`/`renames` the same calls structured.
// `opts.refuse*` (set by `boot`): the Shell ignores the request (a window or workspace that cannot change).
export function installShell() {
    const timers = new Map(); // coarse timers: id -> fn
    const timerDue = new Map(); // coarse timer id -> virtual due time in ms (see `advanceMs`)
    let msNow = 1000;
    const clock = { mono: 1_000_000 }; // monotonic time and millisecond timers share one virtual clock
    let nextTimer = 1;
    const log = [];
    const chmods = [];
    const renames = [];
    const exes = new Map([[DAEMON_PID, '/usr/bin/tessera']]);
    const socketInfo = { uid: 1000, mode: 0o140600, get_attribute_uint32: attr => (attr === 'unix::uid' ? socketInfo.uid : socketInfo.mode) };
    // Mutter's org.gnome.Mutter.DisplayConfig on the session bus: `monitors` is the GetCurrentState monitor list,
    // unpacked; `fail` makes the read fail. Only the asynchronous call answers.
    const displayConfig = { monitors: [], fail: false, calls: 0, syncCalls: 0 };
    const gnome = { service: null, log, chmods, renames, exes, socketInfo, timers, clock, logged: [], displayConfig };
    const gi = {
        Gio: {
            _promisify() {},
            DBusCallFlags: { NONE: 0 },
            DBus: {
                session: {
                    call(name, path, iface, method, _params, _replyType, _flags, _timeout, _cancellable, callback) {
                        displayConfig.calls++;
                        const ok = name === 'org.gnome.Mutter.DisplayConfig' && path === '/org/gnome/Mutter/DisplayConfig'
                            && iface === 'org.gnome.Mutter.DisplayConfig' && method === 'GetCurrentState' && !displayConfig.fail;
                        const reply = ok ? [1, structuredClone(displayConfig.monitors), [], {}] : null;
                        queueMicrotask(() => callback(this, { reply }));
                    },
                    call_finish(result) {
                        if (!result.reply) throw new Error('GDBus.Error: DisplayConfig unavailable');
                        return { recursiveUnpack: () => result.reply };
                    },
                    call_sync() { displayConfig.syncCalls++; throw new Error('a synchronous call blocks the Shell'); },
                },
            },
            InputStream: { prototype: {} },
            OutputStream: { prototype: {} },
            Cancellable: FakeCancellable,
            File: { new_for_path: path => ({ query_info: () => socketInfo, delete: () => log.push(`unlink ${path}`), read: () => urandom }) },
            FileQueryInfoFlags: { NOFOLLOW_SYMLINKS: 1 },
            UnixSocketAddress: { new_with_type: p => p },
            UnixSocketAddressType: { PATH: 0 },
            SocketType: { STREAM: 0 },
            SocketProtocol: { DEFAULT: 0 },
            Credentials: { new: () => ({ get_unix_user: () => 1000 }) },
            SocketService: class {
                constructor() { this.handlers = {}; gnome.service = this; }
                add_address(address) { log.push(`bind ${address}`); }
                connect(name, fn) { this.handlers[name] = fn; }
                start() {}
                stop() { log.push('service.stop'); }
                close() { log.push('service.close'); }
            },
        },
        GLib: {
            get_user_runtime_dir: () => '/run/user/fake',
            get_home_dir: () => '/home/fake',
            uuid_string_random: () => randomUUID(),
            getenv: () => '/tmp/evil', // a trap: the extension must not take any decision from the environment
            file_read_link: path => {
                const exe = exes.get(Number(path.match(/^\/proc\/(\d+)\/exe$/)?.[1]));
                if (exe === undefined) throw new Error(`readlink ${path}: permission denied`);
                return exe;
            },
            build_filenamev: parts => parts.join('/'),
            chmod: (path, mode) => { log.push(`chmod ${path} ${mode}`); chmods.push({ path, mode }); return 0; },
            rename: (from, to) => { log.push(`rename ${from} ${to}`); renames.push({ from, to }); return 0; },
            get_real_time: () => 1000,
            get_monotonic_time: () => clock.mono,
            PRIORITY_DEFAULT: 0,
            SOURCE_REMOVE: false,
            timeout_add: (_prio, ms, fn) => { const id = nextTimer++; timers.set(id, fn); timerDue.set(id, msNow + ms); return id; },
            source_remove: id => { timers.delete(id); timerDue.delete(id); },
        },
        Meta: {
            WindowClientType: { X11: 'x11', WAYLAND: 'wayland' },
            WindowType: { NORMAL: 0, DIALOG: 1, DESKTOP: 2, DOCK: 3, SPLASHSCREEN: 5, MODAL_DIALOG: 9 },
            GrabOp: { NONE: 0, MOVING: 1, KEYBOARD_MOVING: 257, MOVING_UNCONSTRAINED: 1025, RESIZING_E: 8193, KEYBOARD_RESIZING_E: 8449, KEYBOARD_RESIZING_UNKNOWN: 769 },
            MAJOR_VERSION: SHELL_MAJOR,
            MINOR_VERSION: 1,
            // The Shell's own name for each workspace; an unnamed one reads as an empty string.
            prefs_get_workspaces_only_on_primary: () => state.opts.onlyOnPrimary ?? false,
            prefs_get_workspace_name: index => ['Work', ''][index] ?? `Workspace ${index + 1}`,
        },
    };
    globalThis.__gi = gi;

    const state = { focus: null, workspace: 0, windows: [], opts: {}, pointer: [640, 360, 0] };
    const display = Object.assign(new Signals(), {
        get_focus_window: () => state.focus,
        get_n_monitors: () => 0,
    });
    const workspaces = [0, 1, 2].map(i => ({
        index: () => i,
        activate: () => { if (!state.opts.refuseWorkspace) { state.workspace = i; manager.emit('active-workspace-changed'); } },
    }));
    const manager = Object.assign(new Signals(), {
        get_active_workspace_index: () => state.workspace,
        get_n_workspaces: () => workspaces.length,
        get_workspace_by_index: i => workspaces[i] ?? null,
    });
    const monitors = new Signals();

    function makeWindow(id) {
        const w = Object.assign(new Signals(), { id, type: 0, ws: 0, sticky: false, hMax: false, vMax: false, minimized: false, full: false });
        Object.defineProperties(w, {
            maximized_horizontally: { get: () => w.hMax, configurable: true },
            maximized_vertically: { get: () => w.vMax, configurable: true },
        });
        Object.assign(w, {
            get_id: () => id,
            get_frame_rect: () => ({ x: 0, y: 0, width: 10, height: 10 }),
            get_client_type: () => w.clientType ?? 'wayland',
            get_client_content_rect: () => w.clientRect,
            is_override_redirect: () => false,
            get_workspace: () => workspaces[w.ws],
            // `sticky` is what was asked for; Mutter reports the monitor's reason in the same answer.
            is_on_all_workspaces: () => w.sticky || (state.opts.onlyOnPrimary === true && w.secondary === true),
            notify: name => w.emit(`notify::${name}`),
            get_monitor: () => (w.secondary ? 1 : 0),
            is_on_primary_monitor: () => {
                if (w.get_monitor() < 0) throw new Error('Mutter logs a critical warning');
                return !w.secondary;
            },
            // `shadow`: what the window draws around its frame on each side, below 0 for borders of the Shell.
            client_rect_to_frame_rect: ({ width, height }) => {
                const axis = size => (size === 2147483647 ? size : size - 2 * (w.shadow ?? 0));
                return { x: 0, y: 0, width: axis(width), height: axis(height) };
            },
            activate: () => { if (!state.opts.refuseFocus) { state.focus = w; display.emit('notify::focus-window'); } },
            change_workspace_by_index: i => { if (!state.opts.refuseMove) { w.ws = i; w.emit('workspace-changed'); } },
            stick: () => { if (!state.opts.refuseSticky) w.changeAllWorkspaces(() => { w.sticky = true; }); },
            unstick: () => { if (!state.opts.refuseSticky) w.changeAllWorkspaces(() => { w.sticky = false; }); },
            // Mutter signals only a change of the answer.
            changeAllWorkspaces: change => {
                const before = w.is_on_all_workspaces();
                change();
                if (w.is_on_all_workspaces() !== before) w.emit('notify::on-all-workspaces');
            },
            maximize: () => { if (!state.opts.refuseState) { w.hMax = true; w.vMax = true; w.emit('notify::maximized-horizontally'); w.emit('notify::maximized-vertically'); } },
            unmaximize: () => { if (!state.opts.refuseState) { w.hMax = false; w.vMax = false; w.emit('notify::maximized-horizontally'); w.emit('notify::maximized-vertically'); } },
            minimize: () => { if (!state.opts.refuseState) { w.minimized = true; w.emit('notify::minimized'); } },
            make_fullscreen: () => { if (!state.opts.refuseState) { w.full = true; } },
            unmake_fullscreen: () => { if (!state.opts.refuseState) { w.full = false; } },
            is_fullscreen: () => w.full,
            get_transient_for: () => w.parent ?? null,
            is_attached_dialog: () => w.attached === true,
            get_window_type: () => w.type,
            get_title: () => `w${id}`,
            get_wm_class: () => 'fake',
        });
        return w;
    }

    globalThis.global = {
        display,
        workspace_manager: manager,
        backend: { get_monitor_manager: () => monitors },
        stage: { context: { get_backend: () => ({ get_cogl_context: () => 'cogl-context' }) } },
        get_window_actors: () => state.windows.map(meta_window => ({ meta_window })),
        get_current_time: () => 1,
        get_pointer: () => state.pointer,
    };
    globalThis.logError = e => { throw e; };
    globalThis.log = message => gnome.logged.push(message); // the extension's own log() lines

    // Virtual time: moves the monotonic clock and runs the deadlines that fall due, in order.
    async function advance(seconds) {
        advanceMs(seconds * 1000);
        await tick();
    }

    // Another handshaked connection to the extension just enabled.
    async function attach() {
        const conn = new FakeConnection();
        gnome.incoming(conn);
        conn.send({ op: 'handshake', payload: { protocol_version: PROTOCOL_VERSION, session_epoch: nextSessionEpoch() } });
        await tick();
        return conn;
    }

    // A fresh extension, window 7 and a handshaked connection per case.
    async function boot(opts = {}, setup = () => {}) {
        Object.assign(state, { focus: null, workspace: 0, opts, pointer: [640, 360, 0] });
        gnome.resetTimers();
        const win = makeWindow(7);
        state.windows = [win];
        setup(win);
        const ext = new gnome.Extension();
        ext.enable();
        const conn = await attach();
        const epoch = conn.frames().find(f => f.type === 'handshake_ack').payload.session_epoch;
        const seen = () => conn.frames().filter(f => f.type === 'operation_outcome').map(f => f.payload);
        return {
            ext, win, conn, seen, epoch,
            async command(op, payload, operation_id = 1) {
                conn.send({ op, payload: { epoch, operation_id, ...payload } });
                await tick();
            },
        };
    }

    // Virtual milliseconds: runs GLib timers and advances monotonic time in order.
    function advanceMs(ms) {
        const end = msNow + ms;
        for (;;) {
            const next = [...timerDue.entries()].filter(([, due]) => due <= end).sort((a, b) => a[1] - b[1])[0];
            if (!next) break;
            msNow = Math.max(msNow, next[1]);
            clock.mono = msNow * 1000;
            timerDue.delete(next[0]);
            const fn = timers.get(next[0]);
            timers.delete(next[0]);
            fn?.();
        }
        msNow = end;
        clock.mono = msNow * 1000;
    }

    return Object.assign(gnome, {
        advanceMs, gi, state, display, workspaces, manager, monitors, makeWindow, advance, attach, boot,
        incoming: conn => gnome.service.handlers.incoming(gnome.service, conn),
        resetTimers: () => { timers.clear(); timerDue.clear(); },
        fireTimers: () => {
            const next = [...timerDue.entries()].sort((a, b) => a[1] - b[1])[0];
            if (!next) return;
            const [id] = next;
            const fn = timers.get(id);
            timers.delete(id);
            timerDue.delete(id);
            fn?.();
        },
        // End of a run: the Shell's main loop never wrote to any peer synchronously.
        done(name) {
            assert.equal(connections.filter(c => c.out.syncWrites > 0).length, 0, 'the Shell main loop never wrote synchronously');
            console.log(`${name}: ok`);
        },
        // Loads the shipped extension.js (after the harness added its gi modules); `boot` builds on it.
        async load(file, rewrite) { gnome.Extension = await loadExtension(file, rewrite); return gnome.Extension; },
    });
}

// The one answer to a command: applied, with the state the Shell reports read back.
export async function only(h, expected) {
    const [o, ...rest] = h.seen();
    assert.equal(rest.length, 0, 'one answer per command');
    assert.equal(o.status, 'applied', JSON.stringify(o));
    assert.deepEqual(o.detail.observed_state, expected);
    return o;
}
