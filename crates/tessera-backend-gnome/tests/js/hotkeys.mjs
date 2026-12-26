// Global shortcuts: loads the shipped extension.js unmodified against fake Shell objects and checks
// that register_hotkeys grabs through Meta.Display.grab_accelerator and names every refusal (a binding of
// the Shell's keybinding settings owns the accelerator, the Shell refuses the grab) instead of reporting
// a success the Shell did not give, that a pressed accelerator reaches only the controller that grabbed it,
// that a grab ends with its connection (the extension admits one controller at a time, so a second
// connection cannot grab anything), and that nothing is announced when the Shell cannot grab. The fake
// settings expose no setter: any write would throw.
// Usage: node hotkeys.mjs <path/to/extension.js>; exits non-zero on the first failed assertion.
import assert from 'node:assert/strict';
import { FakeConnection, PROTOCOL_VERSION, installShell, nextSessionEpoch, tick } from './fake_gi.mjs';

const gnome = installShell();
const { gi, display } = gnome;

// What the Shell offers for grabbing: `grab_accelerator` hands out action numbers, refuses what
// `refused` lists, and `ungrab_accelerator` gives them back. `allowed` records the keybinding filter.
const shell = { next: 100, grabs: new Map(), ungrabbed: [], refused: new Set(), allowed: [] };
Object.assign(display, {
    grab_accelerator(accelerator, flags) {
        shell.lastFlags = flags;
        if (shell.refused.has(accelerator)) return 0;
        const action = shell.next++;
        shell.grabs.set(action, accelerator);
        return action;
    },
    ungrab_accelerator(action) {
        shell.ungrabbed.push(action);
        return shell.grabs.delete(action);
    },
});
gi.Meta.KeyBindingFlags = { NONE: 0 };
gi.Meta.KeyBindingAction = { NONE: 0 };
gi.Meta.external_binding_name_for_action = action => `external-grab-${action}`;
gi.Shell = { ActionMode: { NONE: 0, NORMAL: 1, OVERVIEW: 2 } };

// The Shell's keybinding settings, read only: a key that is not a list of strings is skipped, the
// media-keys custom bindings are separate relocatable settings.
const settingsData = {
    'org.gnome.desktop.wm.keybindings': {
        'switch-input-source': ['<Super>space', 'XF86Keyboard'],
        'close': ['<Alt>F4'],
        'num-workspaces-hint': 'not a binding',
    },
    'org.gnome.shell.keybindings': { 'toggle-overview': ['<Super>s'] },
    'org.gnome.settings-daemon.plugins.media-keys': {
        'screensaver': ['<Super>l'],
        'custom-keybindings': ['/custom/0/'],
    },
};
const customBindings = { '/custom/0/': '<Control><Alt>t' };
gi.Gio.SettingsSchemaSource = {
    get_default: () => ({
        lookup: id => {
            const data = settingsData[id];
            if (!data) return null;
            return {
                data,
                list_keys: () => Object.keys(data),
                get_key: key => ({ get_value_type: () => ({ dup_string: () => (Array.isArray(data[key]) ? 'as' : 's') }) }),
            };
        },
    }),
};
gi.Gio.Settings = class {
    constructor({ settings_schema, schema_id, path }) {
        this.data = settings_schema ? settings_schema.data : null;
        this.path = path;
        assert.ok(settings_schema || schema_id, 'a settings object names its schema');
    }
    get_strv(key) { return this.data[key]; }
    get_string() { return customBindings[this.path]; }
};

const Extension = await gnome.load(
    process.argv[2],
    src => src.replace("import('resource:///org/gnome/shell/ui/main.js')", 'Promise.resolve(globalThis.__main)'),
);

// A fresh extension and a handshaked connection per case; `main` is what ui/main.js provides.
async function boot({ main = { wm: { allowKeybinding: (name, modes) => shell.allowed.push([name, modes]) } }, Type = Extension } = {}) {
    Object.assign(shell, { next: 100, ungrabbed: [], allowed: [], lastFlags: undefined });
    shell.grabs.clear();
    shell.refused.clear();
    gnome.resetTimers();
    globalThis.__main = main;
    const ext = new Type();
    ext.enable();
    const peer = () => {
        const conn = new FakeConnection();
        gnome.incoming(conn);
        return conn;
    };
    const handshake = async conn => {
        conn.send({ op: 'handshake', payload: { protocol_version: PROTOCOL_VERSION, session_epoch: nextSessionEpoch() } });
        await tick();
        const ack = conn.frames().find(f => f.type === 'handshake_ack').payload;
        return {
            conn,
            ack,
            epoch: ack.session_epoch,
            frames: type => conn.frames().filter(f => f.type === type),
            events: () => conn.frames().filter(f => f.event === 'hotkey_triggered'),
            async command(op, payload, operation_id = 1) {
                conn.send({ op, payload: { epoch: ack.session_epoch, operation_id, ...payload } });
                await tick();
            },
        };
    };
    await tick();
    const first = await handshake(peer());
    return { ext, first, bystander: peer, successor: async () => handshake(peer()) };
}
const hotkey = (id, accelerator) => ({ id, accelerator });
const press = async action => { display.emit('accelerator-activated', display, action, null, 0); await tick(); };

// Announced only when the Shell can grab: grab_accelerator and the Main module that lifts the filter.
{
    const h = await boot();
    assert.ok(h.first.ack.supported_operations.includes('global_hotkey_register'));
    assert.ok(h.first.ack.supported_operations.includes('global_hotkey_unregister'));
}
{
    const h = await boot({ main: null });
    assert.ok(!h.first.ack.supported_operations.includes('global_hotkey_register'), 'no Main module, nothing announced');
}
{
    const grab = display.grab_accelerator;
    delete display.grab_accelerator;
    const h = await boot();
    assert.ok(!h.first.ack.supported_operations.includes('global_hotkey_register'), 'no grab_accelerator, nothing announced');
    display.grab_accelerator = grab;
}

// register: grabbed accelerators are answered as registered, each lifted through the keybinding filter
// for the normal mode only, and a press reaches its connection as hotkey_triggered with that id.
{
    const h = await boot();
    await h.first.command('register_hotkeys', { hotkeys: [hotkey(0, '<Alt><Shift>space'), hotkey(5, '<Alt>j')] });
    const [answer, ...rest] = h.first.frames('hotkeys_registered');
    assert.equal(rest.length, 0, 'one answer per command');
    assert.deepEqual(answer.payload.registered, [0, 5]);
    assert.deepEqual(answer.payload.collisions, []);
    assert.equal(answer.payload.operation_id, 1);
    assert.equal(answer.payload.epoch, h.first.epoch);
    assert.deepEqual([...shell.grabs.values()], ['<Alt><Shift>space', '<Alt>j']);
    assert.equal(shell.lastFlags, 0);
    assert.deepEqual(shell.allowed, [['external-grab-100', 3], ['external-grab-101', 3]], 'the filter is lifted for the normal and overview modes only');
    const bystander = h.bystander();
    await press(101);
    assert.deepEqual(bystander.frames(), [], 'a press reaches the controller that grabbed it and no other peer');
    assert.deepEqual(h.first.events().map(f => f.payload.hotkey_id), [5]);
    assert.equal(h.first.events()[0].payload.epoch, h.first.epoch);
    await press(100);
    assert.deepEqual(h.first.events().map(f => f.payload.hotkey_id), [5, 0]);
    const seqs = h.first.conn.frames().filter(f => f.event).map(f => f.payload.seq);
    assert.deepEqual(seqs, seqs.map((_, i) => i + 1), 'hotkey events share the connection seq stream');
    await press(999); // an action of someone else's grab
    assert.equal(h.first.events().length, 2, 'a press that is not ours reports nothing');
}

// Collisions are named, never reported as grabbed: a binding of the Shell's settings (whatever the
// spelling of modifiers and the case of the key), a custom keybinding, a refused grab and an accelerator
// that is not one.
{
    const h = await boot();
    shell.refused.add('<Alt>x');
    await h.first.command('register_hotkeys', {
        hotkeys: [
            hotkey(1, '<Super>SPACE'),
            hotkey(2, '<Primary><Alt>T'),
            hotkey(3, '<Super>l'),
            hotkey(4, '<Alt>x'),
            hotkey(5, 'no modifiers or key <>'),
            hotkey(6, '<Alt>k'),
        ],
    });
    const [{ payload }] = h.first.frames('hotkeys_registered');
    assert.deepEqual(payload.registered, [6], 'only the free accelerator is grabbed');
    const byId = Object.fromEntries(payload.collisions.map(c => [c.id, c]));
    assert.deepEqual(byId[1], { id: 1, reason: 'occupied', owner: 'org.gnome.desktop.wm.keybindings switch-input-source' });
    assert.deepEqual(byId[2], { id: 2, reason: 'occupied', owner: 'org.gnome.settings-daemon.plugins.media-keys.custom-keybinding /custom/0/' });
    assert.deepEqual(byId[3], { id: 3, reason: 'occupied', owner: 'org.gnome.settings-daemon.plugins.media-keys screensaver' });
    assert.deepEqual(byId[4], { id: 4, reason: 'grabbed' }, 'the Shell refused the grab');
    assert.deepEqual(byId[5], { id: 5, reason: 'grabbed' });
    assert.equal(payload.collisions.length, 5);
    assert.deepEqual([...shell.grabs.values()], ['<Alt>k'], 'nothing is grabbed for a collision');

    // Another connection cannot hold a grab because it cannot become a controller.
    const other = h.bystander();
    other.send({ op: 'handshake', payload: { protocol_version: PROTOCOL_VERSION, session_epoch: nextSessionEpoch() } });
    await tick();
    assert.equal(other.frames()[0].payload.reason, 'Controller already attached');
    assert.equal(other.closed, true);
    assert.deepEqual([...shell.grabs.values()], ['<Alt>k'], 'the refused peer grabbed nothing');
}

// A text key without Control, Alt or Super is refused as unmodified_text_key, never grabbed; F12 and the
// XF86 keys are not text and are grabbed; Shift alone does not make a text key safe.
{
    const h = await boot();
    await h.first.command('register_hotkeys', {
        hotkeys: [hotkey(0, 'a'), hotkey(1, '<Shift>comma'), hotkey(2, 'space'), hotkey(3, 'F12'), hotkey(4, 'XF86AudioPlay'), hotkey(5, '<Alt>a')],
    });
    const [{ payload }] = h.first.frames('hotkeys_registered');
    assert.deepEqual(payload.registered, [3, 4, 5]);
    assert.deepEqual(payload.collisions.map(c => [c.id, c.reason]), [[0, 'unmodified_text_key'], [1, 'unmodified_text_key'], [2, 'unmodified_text_key']]);
    assert.deepEqual([...shell.grabs.values()], ['F12', 'XF86AudioPlay', '<Alt>a']);
}

// The grab cap holds for the controller's whole set: the most it may register is grabbed, and a registration over the cap is refused.
{
    const h = await boot();
    await h.first.command('register_hotkeys', { hotkeys: Array.from({ length: 256 }, (_, i) => hotkey(i, `<Super><Alt>x${i}`)) });
    assert.equal(shell.grabs.size, 256);
    const [{ payload }] = h.first.frames('hotkeys_registered');
    assert.equal(payload.registered.length, 256);
}

// Replacing: a second register_hotkeys on the same connection lets go of the first set before it grabs.
{
    const h = await boot();
    await h.first.command('register_hotkeys', { hotkeys: [hotkey(0, '<Alt>a')] }, 1);
    await h.first.command('register_hotkeys', { hotkeys: [hotkey(7, '<Alt>a'), hotkey(8, '<Alt>b')] }, 2);
    const answers = h.first.frames('hotkeys_registered').map(f => f.payload);
    assert.deepEqual(answers.map(a => a.registered), [[0], [7, 8]], 'the same accelerator is free again once released');
    assert.deepEqual(shell.ungrabbed, [100]);
    assert.deepEqual([...shell.grabs.values()], ['<Alt>a', '<Alt>b']);
    await press(100);
    assert.equal(h.first.events().length, 0, 'a released grab no longer triggers');
}

// unregister: released is the count, the filter is closed again, and no press is reported after.
{
    const h = await boot();
    await h.first.command('register_hotkeys', { hotkeys: [hotkey(0, '<Alt>a'), hotkey(1, '<Alt>b')] });
    await h.first.command('unregister_hotkeys', {}, 2);
    const [{ payload }] = h.first.frames('hotkeys_released');
    assert.deepEqual(payload, { epoch: h.first.epoch, operation_id: 2, released: 2 });
    assert.deepEqual(shell.ungrabbed, [100, 101]);
    assert.deepEqual(shell.allowed.slice(2), [['external-grab-100', 0], ['external-grab-101', 0]]);
    assert.equal(shell.grabs.size, 0);
    await h.first.command('unregister_hotkeys', {}, 3);
    assert.equal(h.first.frames('hotkeys_released')[1].payload.released, 0, 'nothing left to release');
}

// A grab ends with its connection, and with the extension; the next controller starts clean.
{
    const h = await boot();
    await h.first.command('register_hotkeys', { hotkeys: [hotkey(0, '<Alt>a')] });
    h.first.conn.input.push(new Uint8Array(0)); // EOF: the controller is gone
    await tick();
    assert.equal(shell.grabs.size, 0, 'the dropped connection lost its grab');
    const next = await h.successor();
    await next.command('register_hotkeys', { hotkeys: [hotkey(0, '<Alt>a')] });
    assert.deepEqual(next.frames('hotkeys_registered')[0].payload.registered, [0], 'the accelerator is free for the next controller');
    h.ext.disable();
    assert.equal(shell.grabs.size, 0, 'disable() lets go of every grab');
}

// Commands that are not exactly right are refused in-band, and nothing is grabbed.
{
    const h = await boot();
    const reasons = () => h.first.frames('refused').map(f => f.payload.reason);
    h.first.conn.send({ op: 'register_hotkeys', payload: { epoch: h.first.epoch + 1, operation_id: 1, hotkeys: [] } });
    await tick();
    h.first.conn.send({ op: 'unregister_hotkeys', payload: { epoch: h.first.epoch + 1, operation_id: 2 } });
    await tick();
    await h.first.command('register_hotkeys', { hotkeys: 'nope' });
    await h.first.command('register_hotkeys', { hotkeys: [{ id: -1, accelerator: '<Alt>a' }] });
    await h.first.command('register_hotkeys', { hotkeys: [{ id: 1, accelerator: 5 }] });
    await h.first.command('register_hotkeys', { hotkeys: Array.from({ length: 257 }, (_, i) => hotkey(i, `<Alt>F${i}`)) });
    assert.deepEqual(reasons(), ['Stale epoch', 'Stale epoch', 'Malformed hotkeys', 'Malformed hotkeys', 'Malformed hotkeys', 'Malformed hotkeys']);
    assert.equal(shell.grabs.size, 0);
    assert.equal(h.first.frames('hotkeys_registered').length, 0);
}

// A register from a peer that never handshaked is refused like every command.
{
    const h = await boot();
    const stranger = new FakeConnection();
    gnome.incoming(stranger);
    stranger.send({ op: 'register_hotkeys', payload: { epoch: 1, operation_id: 1, hotkeys: [hotkey(0, '<Alt>a')] } });
    await tick();
    assert.equal(stranger.frames()[0].payload.reason, 'Stale epoch');
    assert.equal(shell.grabs.size, 0);
}
// Core-generated hotkey vectors: every bare key derived from the core NamedKey table is
// classified identically by the extension when registered over the socket.
if (process.env.TESSERA_HOTKEY_VECTORS) {
    const vectors = JSON.parse(process.env.TESSERA_HOTKEY_VECTORS);
    assert.ok(vectors.length > 0, 'core hotkey vectors must not be empty');
    const batchSize = 128;
    for (let offset = 0; offset < vectors.length; offset += batchSize) {
        const batch = vectors.slice(offset, offset + batchSize);
        const h = await boot();
        await h.first.command('register_hotkeys', {
            hotkeys: batch.map(([acc], i) => hotkey(i, acc)),
        });
        const [{ payload }] = h.first.frames('hotkeys_registered');
        const expectedRegistered = [];
        const expectedTextRefused = [];
        for (const [i, [, isText]] of batch.entries()) {
            if (isText) {
                expectedTextRefused.push([i, 'unmodified_text_key']);
            } else {
                expectedRegistered.push(i);
            }
        }
        assert.deepEqual(payload.registered, expectedRegistered, `batch ${offset}: registered mismatch`);
        assert.deepEqual(
            payload.collisions.map(c => [c.id, c.reason]),
            expectedTextRefused,
            `batch ${offset}: unmodified_text_key mismatch`,
        );
        assert.equal(shell.grabs.size, expectedRegistered.length);
    }
}

// The cap on active grabs holds on its own: an extension that takes a longer request still stops at 256.
{
    const Roomy = await gnome.load(process.argv[2], src => src
        .replace("import('resource:///org/gnome/shell/ui/main.js')", 'Promise.resolve(globalThis.__main)')
        .replace('"max_hotkeys": 256', '"max_hotkeys": 257'));
    const h = await boot({ Type: Roomy });
    await h.first.command('register_hotkeys', { hotkeys: Array.from({ length: 257 }, (_, i) => hotkey(i, `<Super><Alt>x${i}`)) });
    assert.equal(shell.grabs.size, 256);
    const [{ payload }] = h.first.frames('hotkeys_registered');
    assert.deepEqual(payload.collisions.map(c => [c.id, c.reason]), [[256, 'grabbed']]);
}

console.log('hotkeys: ok');
