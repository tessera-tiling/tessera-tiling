// Policy: loads the shipped extension.js unmodified against fake Shell objects and checks that it enforces what Rust
// owns: the protocol version, every refusal reason, the operations it announces and serves, the text-key rule, the
// window types of a snapshot, the indicator, frame, page and request limits and the socket name. Rust hands over its
// side as JSON (`TESSERA_EXTENSION_CONTRACT`: `policy` is `protocol::extension_policy()`, `commands` every command
// the daemon can send); the extension is judged by what it does, never by its source.
// Usage: node ops.mjs <path/to/extension.js> <path/to/metadata.json>; exits non-zero on the first failed assertion.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { FakeConnection, installShell, nextSessionEpoch, tick } from './js/fake_gi.mjs';

const { policy, commands, resizeEvent } = JSON.parse(process.env.TESSERA_EXTENSION_CONTRACT);
const [, , extensionFile, metadataFile] = process.argv;
const { reasons, operations, limits, hotkeys, indicator } = policy;
// The extension's own copy of the policy (`policy.js`): its lists must equal Rust's, entry for entry.
const { POLICY: shipped } = await import(pathToFileURL(join(dirname(extensionFile), 'policy.js')));
const sorted = list => [...list].sort();
const settle = async () => { for (let i = 0; i < 20; i++) await tick(); };

// metadata.json declares the version the daemon's handshake demands.
assert.equal(JSON.parse(readFileSync(metadataFile, 'utf8'))['protocol-version'], policy.protocol_version);

const gnome = installShell();
const { gi, display } = gnome;

// Hotkeys: the Shell grabs what is not `refused`; the one binding setting names `<Super>s`.
const refusedGrabs = new Set();
let nextAction = 100;
Object.assign(display, {
    grab_accelerator: accelerator => (refusedGrabs.has(accelerator) ? 0 : nextAction++),
    ungrab_accelerator: () => true,
});
Object.assign(gi.Meta, {
    KeyBindingFlags: { NONE: 0 },
    KeyBindingAction: { NONE: 0 },
    external_binding_name_for_action: action => `external-grab-${action}`,
});
Object.assign(gi.Meta.WindowType, { UTILITY: 4 });
gi.Shell = { ActionMode: { NONE: 0, NORMAL: 1, OVERVIEW: 2 } };
const settingsData = { 'org.gnome.shell.keybindings': { 'toggle-overview': ['<Super>s'] } };
gi.Gio.SettingsSchemaSource = {
    get_default: () => ({
        lookup: id => {
            const data = settingsData[id];
            return data && {
                data,
                list_keys: () => Object.keys(data),
                get_key: () => ({ get_value_type: () => ({ dup_string: () => 'as' }) }),
            };
        },
    }),
};
gi.Gio.Settings = class {
    constructor({ settings_schema }) { this.data = settings_schema.data; }
    get_strv(key) { return this.data[key]; }
};

// The panel: just enough to draw a menu.
class Actor {
    constructor(props = {}) { Object.assign(this, props); this.children = []; }
    add_child(child) { this.children.push(child); }
    insert_child_below(child) { this.children.push(child); }
    connect() { return 1; }
    destroy() {}
}
gi.St = {
    BoxLayout: class extends Actor {},
    Icon: class extends Actor {},
    Label: class extends Actor {},
    Widget: class extends Actor {},
    ImageContent: { new_with_preferred_size: () => ({ set_bytes() {} }) },
};
gi.Cogl = { PixelFormat: { RGBA_8888_PRE: 'rgba-8888-pre' } };
gi.Clutter = { ActorAlign: { CENTER: 'center' }, ContentGravity: { RESIZE_ASPECT: 'resize-aspect' } };
gi.GLib.Bytes = { new: data => ({ data }) };
class Menu {
    items = [];
    addMenuItem(item) { this.items.push(item); }
    removeAll() { this.items = []; }
}
class Item extends Actor {
    constructor(label) { super(); this.label = new gi.St.Label({ text: label }); }
    setOrnament(ornament) { this.ornament = ornament; }
    setSensitive() {}
}
// The button the extension put in the panel: what it drew is what the tests read back.
let drawn = null;
globalThis.__ui = {
    Main: { wm: { allowKeybinding() {} }, panel: { addToStatusArea(_id, button) { drawn = button; } } },
    PanelMenu: { Button: class extends Actor { constructor() { super(); this.menu = new Menu(); } } },
    PopupMenu: {
        Ornament: { NONE: 0, DOT: 1, CHECK: 2 },
        PopupMenuItem: Item,
        PopupSeparatorMenuItem: class extends Actor {},
        PopupSubMenuMenuItem: class extends Item { constructor(label) { super(label); this.menu = new Menu(); } },
    },
};

await gnome.load(
    extensionFile,
    src => src
        .replaceAll("import('resource:///org/gnome/shell/ui/main.js')", 'Promise.resolve(globalThis.__ui.Main)')
        .replace("import('resource:///org/gnome/shell/ui/panelMenu.js')", 'Promise.resolve(globalThis.__ui.PanelMenu)')
        .replace("import('resource:///org/gnome/shell/ui/popupMenu.js')", 'Promise.resolve(globalThis.__ui.PopupMenu)'),
);
const { boot, incoming, log } = gnome;

const ackOf = conn => conn.frames().find(f => f.type === 'handshake_ack')?.payload;
const refusal = frames => frames.find(f => f.type === 'refused')?.payload.reason;
const header = length => {
    const bytes = new Uint8Array(4);
    new DataView(bytes.buffer).setUint32(0, length, false);
    return bytes;
};
const sendRaw = (conn, body) => {
    conn.input.push(header(body.length));
    conn.input.push(new Uint8Array(body));
};
const peer = async (payload, pid) => {
    const conn = new FakeConnection(pid);
    incoming(conn);
    conn.send({ op: 'handshake', payload: { protocol_version: policy.protocol_version, session_epoch: nextSessionEpoch(), ...payload } });
    await settle();
    return conn;
};
// What `conn` is sent in answer to `request`.
const answer = async (conn, request) => {
    const before = conn.frames().length;
    conn.send(request);
    await settle();
    return conn.frames().slice(before);
};

// Version, identity and the operations announced: a controller gets every operation of Rust's adapter and the
// ones this Shell adds, an observer the reads only.
{
    log.length = 0;
    const h = await boot();
    const ack = ackOf(h.conn);
    assert.equal(ack.protocol_version, policy.protocol_version);
    assert.equal(ack.extension_uuid, policy.extension_uuid);
    assert.ok(operations.announced.includes(resizeEvent));
    assert.ok(!commands.some(command => command.op === resizeEvent));
    const eventRequest = { op: resizeEvent, token: ack.session_token, payload: { epoch: ack.session_epoch } };
    assert.equal(refusal(await answer(h.conn, eventRequest)), `Unsupported operation: ${resizeEvent}`);
    assert.deepEqual(sorted(ack.supported_operations),
        sorted([...operations.announced, ...operations.with_hotkeys, ...operations.with_indicator]));
    assert.ok(log.includes(`bind /run/user/fake/${policy.socket_name}.tmp`), `the socket is ${policy.socket_name}`);

    const observer = await peer({ role: 'observer' });
    assert.deepEqual(sorted(ackOf(observer).supported_operations), sorted(operations.observer));

    // A hello of another version is refused naming the version the extension speaks.
    const stale = await peer({ protocol_version: policy.protocol_version + 1 });
    assert.equal(stale.frames().find(f => f.type === 'refused').payload.protocol_version, policy.protocol_version);

    // Every command the daemon can send is served; an observer is refused every one but its reads.
    for (const command of commands.filter(c => c.op !== 'handshake')) {
        const reply = await answer(h.conn, command);
        assert.ok(!refusal(reply)?.startsWith('Unsupported operation'), `${command.op} is dispatched`);
        // The fields Rust encodes are the ones the extension reads: at the live epoch a controller is answered, never refused.
        const answered = { register_hotkeys: 'hotkeys_registered', indicator_publish: 'indicator_published', request_inspection: 'inspection' }[command.op];
        if (answered) {
            const live = await answer(h.conn, { ...command, payload: { ...command.payload, epoch: ackOf(h.conn).session_epoch } });
            const frame = live.find(f => f.type === answered);
            assert.ok(frame, `${command.op} is answered with ${answered}: ${JSON.stringify(live)}`);
            if (command.op === 'indicator_publish') {
                // What the extension draws is what Rust named: a field renamed on the wire would draw an empty submenu.
                const [layouts] = drawn.menu.items;
                assert.equal(layouts.label.text, 'Layouts');
                const [grid] = layouts.menu.items;
                assert.equal(grid.label.text, 'Grid');
                assert.equal(grid.ornament, globalThis.__ui.PopupMenu.Ornament.DOT);
            }
            if (command.op === 'request_inspection') {
                assert.ok(frame.payload.windows.length > 0 && frame.payload.windows.every(w => typeof w.title === 'string'), 'include_titles carries titles');
            }
        }
        const asObserver = refusal(await answer(observer, command));
        assert.equal(asObserver === reasons.observer_read_only, !operations.observer_commands.includes(command.op), command.op);
    }
    assert.deepEqual(sorted(operations.observer_commands),
        sorted(commands.map(c => c.op).filter(op => operations.observer_commands.includes(op))),
        'the daemon can send every command an observer may');
}

// Refusal wording.
{
    const h = await boot();
    const epoch = ackOf(h.conn).session_epoch;
    assert.equal(refusal((await peer({})).frames()), reasons.controller_busy);
    assert.equal(refusal(await answer(h.conn, { op: 'request_workspaces', payload: { epoch }, token: 'nope' })), reasons.invalid_token);
    assert.equal(refusal((await peer({}, 555)).frames()), reasons.foreign_peer);
    assert.equal(refusal((await peer({ role: 'admin' })).frames()), reasons.unknown_role);
    const observer = await peer({ role: 'observer' });
    assert.equal(refusal(await answer(observer, { op: 'focus_window', payload: { epoch, operation_id: 1, window_id: 7 } })), reasons.observer_read_only);
    const early = new FakeConnection();
    incoming(early);
    assert.equal(refusal(await answer(early, { op: 'request_snapshot_page', payload: { page_index: 0 } })), reasons.handshake_required);
    assert.equal(refusal(await answer(h.conn, { op: 'request_inspection', payload: { epoch: epoch + 1 } })), reasons.stale_epoch);

    await h.command('focus_window', { window_id: 999 });
    await h.command('activate_workspace', { workspace_id: 99 });
    assert.deepEqual(h.seen().map(o => [o.status, o.detail.reason]),
        [['denied', reasons.window_not_found], ['denied', reasons.workspace_not_found]]);
}

// Frames: exactly the largest frame is waited for, one byte more drops the connection; a snapshot page holds at most
// as many windows as Rust reads per page.
{
    const over = await boot();
    over.conn.input.push(header(limits.max_frame_bytes + 1));
    await settle();
    assert.equal(over.conn.closed, true);
    const edge = await boot();
    edge.conn.input.push(header(limits.max_frame_bytes));
    await settle();
    assert.equal(edge.conn.closed, false);

    const crowded = await boot({}, () => {
        for (let id = 8; id < 8 + limits.max_windows_per_page; id++) gnome.state.windows.push(gnome.makeWindow(id));
    });
    const [page] = await answer(crowded.conn, { op: 'request_snapshot_page', payload: { epoch: crowded.epoch, page_index: 0 } });
    assert.equal(page.payload.windows.length, limits.max_windows_per_page);
    assert.equal(page.payload.total_pages, 2);
}

// Requests: a peer may send `rate_burst` back to back (its handshake was the first), then `rate_per_second` for each
// second of silence; the next one drops it before its frame is parsed.
{
    const flood = async (conn, requests) => {
        for (let i = 0; i < requests; i++) conn.send({ op: 'request_workspaces', payload: { epoch: 0 } });
        await settle();
    };
    const burst = await boot();
    await flood(burst.conn, limits.rate_burst - 1);
    assert.equal(burst.conn.closed, false, 'the burst is admitted');
    await flood(burst.conn, 1);
    assert.equal(burst.conn.closed, true, 'one request more is not');

    const paced = await boot();
    await flood(paced.conn, limits.rate_burst - 1);
    await gnome.advance(1);
    await flood(paced.conn, limits.rate_per_second);
    assert.equal(paced.conn.closed, false, 'a second of silence refills the sustained rate');
    await flood(paced.conn, 1);
    assert.equal(paced.conn.closed, true);
}
// Bytes: the burst admits as many near-maximal frames as fit in `bytes_burst`, and a second of silence refills
// `bytes_per_second`.
{
    const framing = JSON.stringify({ op: 'no_such_op', pad: '' });
    const big = Buffer.from(JSON.stringify({ op: 'no_such_op', pad: 'a'.repeat(limits.max_frame_bytes - 64 - framing.length) }));
    assert.equal(big.length, limits.max_frame_bytes - 64);
    const fits = Math.floor(limits.bytes_burst / big.length);
    const send = async conn => {
        const answered = conn.frames().length;
        sendRaw(conn, big);
        await settle();
        return conn.frames().length > answered;
    };
    const h = await boot();
    for (let i = 0; i < fits; i++) assert.equal(await send(h.conn), true, `frame ${i + 1} fits the burst`);
    assert.equal(await send(h.conn), false);
    assert.equal(h.conn.closed, true, 'the frame over the burst drops the peer');

    const paced = await boot();
    for (let i = 0; i < fits; i++) await send(paced.conn);
    await gnome.advance(1);
    assert.equal(await send(paced.conn), true, 'a second of silence refills the sustained byte rate');
    assert.equal(await send(paced.conn), false);
    assert.equal(paced.conn.closed, true);
}

// Window types: the snapshot lists the types Rust names, the inspection names every type the way the wire does.
{
    const wire = { NORMAL: 'normal', DIALOG: 'dialog', MODAL_DIALOG: 'modal_dialog', DESKTOP: 'desktop', DOCK: 'dock', UTILITY: 'utility', SPLASHSCREEN: 'splash' };
    const h = await boot({}, () => {
        gnome.state.windows = Object.values(gi.Meta.WindowType).map(type => Object.assign(gnome.makeWindow(100 + type), { type }));
    });
    const [page] = await answer(h.conn, { op: 'request_snapshot_page', payload: { epoch: h.epoch, page_index: 0 } });
    const [inspection] = await answer(h.conn, { op: 'request_inspection', payload: { epoch: h.epoch, page_index: 0 } });
    assert.deepEqual(sorted(shipped.snapshot_window_types), sorted(policy.snapshot_window_types), 'the extension lists exactly the types Rust names');
    const typeOf = id => inspection.payload.windows.find(w => w.id === id).window_type;
    for (const [name, type] of Object.entries(gi.Meta.WindowType)) {
        assert.equal(typeOf(100 + type), wire[name], name);
        assert.equal(page.payload.windows.some(w => w.id === 100 + type), policy.snapshot_window_types.includes(wire[name]), name);
    }
}

// Text keys: a grab without Control, Alt or Super takes only keys that type nothing; Shift does not change that.
{
    const h = await boot();
    const register = async accelerators => {
        const frames = await answer(h.conn, {
            op: 'register_hotkeys',
            payload: { epoch: h.epoch, operation_id: 1, hotkeys: accelerators.map((accelerator, id) => ({ id, accelerator })) },
        });
        return frames.find(f => f.type === 'hotkeys_registered').payload;
    };
    assert.deepEqual(sorted(shipped.hotkeys.non_text_keysyms), sorted(hotkeys.non_text_keysyms), 'the extension exempts exactly the keys Rust names');
    const exempt = [
        ...hotkeys.non_text_keysyms, `F1`, `F${hotkeys.max_function_key}`, `${hotkeys.non_text_prefix.toUpperCase()}AudioPlay`,
    ];
    const free = await register(exempt);
    assert.deepEqual(free.collisions, [], 'keys that type nothing are grabbed bare');
    assert.equal(free.registered.length, exempt.length);

    const typing = ['a', '1', 'space', 'comma', '<Shift>a', `F${hotkeys.max_function_key + 1}`];
    const refused = await register(typing);
    assert.deepEqual(refused.registered, []);
    assert.deepEqual(refused.collisions.map(c => c.reason), typing.map(() => hotkeys.refusals.unmodified_text_key));

    const modified = await register(['<Control>a', '<Alt>space', '<Super>comma']);
    assert.deepEqual(modified.collisions, [], 'Control, Alt or Super make any key safe');

    refusedGrabs.add('<Control>x');
    const other = await register(['<Super>s', '<Control>x']);
    assert.deepEqual(other.collisions.map(c => c.reason), [hotkeys.refusals.occupied, hotkeys.refusals.grabbed]);
    refusedGrabs.clear();
}

// Indicator: the limits Rust names are the ones that separate a drawn menu from a refused one.
{
    const h = await boot();
    const image = length => Array.from({ length }, () => 255);
    const entry = (id, label = 'x', more = {}) => ({ id, kind: 'action', label, enabled: true, checked: false, ...more });
    const nested = levels => {
        let item = entry(0);
        for (let level = levels; level > 1; level--) item = { id: 0, kind: 'submenu', label: 'x', enabled: true, checked: false, children: [item] };
        return item;
    };
    const publish = async (items, more = {}) => {
        const frames = await answer(h.conn, {
            op: 'indicator_publish',
            payload: {
                epoch: h.epoch, operation_id: 1,
                indicator: { seq: 1, button_name: 'x', tooltip: 'x', icon_rgba: [], organizing: true, items, ...more },
            },
        });
        return frames.some(f => f.type === 'indicator_published');
    };
    const flat = count => Array.from({ length: count }, (_, id) => entry(id));
    assert.equal(await publish(flat(indicator.max_items)), true);
    assert.equal(await publish(flat(indicator.max_items + 1)), false);
    assert.equal(await publish([nested(indicator.max_depth)]), true);
    assert.equal(await publish([nested(indicator.max_depth + 1)]), false);
    assert.equal(await publish([entry(0, 'x'.repeat(indicator.max_text))]), true);
    assert.equal(await publish([entry(0, 'x'.repeat(indicator.max_text + 1))]), false);
    assert.equal(await publish([], { tooltip: 'x'.repeat(indicator.max_text + 1) }), false);
    assert.equal(await publish([], { button_name: 'x'.repeat(indicator.max_text + 1) }), false);
    assert.equal(await publish([entry(0, 'x', { accessible_name: 'x'.repeat(indicator.max_text + 1) })]), false);
    assert.equal(indicator.image_bytes, indicator.image_width * indicator.image_height * 4);
    assert.equal(await publish([], { icon_rgba: image(indicator.image_bytes) }), true);
    assert.equal(await publish([], { icon_rgba: image(indicator.image_bytes - 4) }), false);
    assert.equal(await publish([entry(0, 'x', { thumbnail_rgba: image(indicator.image_bytes + 4) })]), false);
}

gnome.done('ops');
