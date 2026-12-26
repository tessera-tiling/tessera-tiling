// Panel indicator: loads the shipped extension.js unmodified against fake Shell objects and checks
// that indicator_publish draws the daemon's menu (labels, ornaments, accelerator hints, layout
// thumbnails, submenus) in a PanelMenu button, that picking an entry reaches only the controller as
// indicator_activated, that a republication replaces the menu instead of adding a second icon, that the
// indicator ends with its controller (and with disable()), that every malformed publication is refused
// and draws nothing, and that nothing is announced when the Shell cannot draw.
// Usage: node indicator.mjs <path/to/extension.js>; exits non-zero on the first failed assertion.
import assert from 'node:assert/strict';
import { POLICY } from '../../extension/policy.js';
import { FakeConnection, PROTOCOL_VERSION, installShell, nextSessionEpoch, tick } from './fake_gi.mjs';

const gnome = installShell();
const { gi } = gnome;

// What the Shell's UI modules offer: just enough to record what the extension builds.
class Actor {
    constructor(props = {}) { Object.assign(this, props); this.children = []; this.handlers = {}; this.destroyed = false; }
    add_child(child) { child.parent = this; this.children.push(child); }
    insert_child_below(child, sibling) { this.children.splice(this.children.indexOf(sibling), 0, child); }
    connect(name, fn) { this.handlers[name] = fn; return 1; }
    destroy() {
        this.destroyed = true;
        this.parent?.children.splice(this.parent.children.indexOf(this), 1);
        this.onDestroy?.();
    }
}
gi.St = {
    BoxLayout: class extends Actor {},
    Icon: class extends Actor {},
    Label: class extends Actor {},
    Widget: class extends Actor {},
    ImageContent: {
        // Records what set_bytes was given: the extension must hand over raw pixels, not an image file.
        new_with_preferred_size: (width, height) => ({
            width, height,
            // GNOME 46+ takes the Cogl context first and throws a TypeError for the old call shape.
            set_bytes(...args) {
                if (gi.St.ImageContent.needsContext !== (args.length === 6)) throw new TypeError('wrong argument count');
                if (args.length === 6) args.shift();
                const [bytes, format, w, h, stride] = args;
                Object.assign(this, { bytes, format, w, h, stride });
            },
        }),
    },
};
gi.St.ImageContent.needsContext = false;
gi.Cogl = { PixelFormat: { RGBA_8888_PRE: 'rgba-8888-pre' } };
gi.Clutter = { ActorAlign: { CENTER: 'center' }, ContentGravity: { RESIZE_ASPECT: 'resize-aspect' } };
gi.GLib.Bytes = { new: data => ({ data: [...data] }) };
class Menu {
    constructor() { this.items = []; }
    addMenuItem(item) { this.items.push(item); }
    removeAll() { this.items = []; }
}
class Item extends Actor {
    constructor(label) {
        super();
        this.label = new gi.St.Label({ text: label });
        this.children = [this.label];
    }
    setOrnament(ornament) { this.ornament = ornament; }
    setSensitive(sensitive) { this.sensitive = sensitive; }
}
const ui = {
    Main: { wm: { allowKeybinding() {} }, panel: { statusArea: {}, addToStatusArea(role, button) { this.statusArea[role] = button; button.onDestroy = () => { delete this.statusArea[role]; }; } } },
    PanelMenu: { Button: class extends Actor { constructor(alignment, name, dontCreateMenu) { super({ alignment, name, dontCreateMenu }); this.menu = new Menu(); } } },
    PopupMenu: {
        Ornament: { NONE: 0, DOT: 1, CHECK: 2, HIDDEN: 3 },
        PopupMenuItem: Item,
        PopupSeparatorMenuItem: class extends Actor { separator = true; },
        PopupSubMenuMenuItem: class extends Item { constructor(label) { super(label); this.menu = new Menu(); } },
    },
};
globalThis.__ui = ui;

const Extension = await gnome.load(
    process.argv[2],
    src => src
        .replace('export const POLICY =', 'export const POLICY = globalThis.__indicatorPolicy =')
        .replaceAll("import('resource:///org/gnome/shell/ui/main.js')", 'Promise.resolve(globalThis.__ui.Main)')
        .replace("import('resource:///org/gnome/shell/ui/panelMenu.js')", "(globalThis.__uiFails ? Promise.reject(new Error('no panel module')) : Promise.resolve(globalThis.__ui.PanelMenu))")
        .replace("import('resource:///org/gnome/shell/ui/popupMenu.js')", 'Promise.resolve(globalThis.__ui.PopupMenu)'),
);

async function boot({ panel = true } = {}) {
    gnome.resetTimers();
    ui.Main.panel.statusArea = {};
    globalThis.__uiFails = !panel;
    const ext = new Extension();
    ext.enable();
    const peer = () => {
        const conn = new FakeConnection();
        gnome.incoming(conn);
        return conn;
    };
    const handshake = async (conn, payload = {}) => {
        conn.send({ op: 'handshake', payload: { protocol_version: PROTOCOL_VERSION, session_epoch: nextSessionEpoch(), ...payload } });
        await tick();
        const ack = conn.frames().find(f => f.type === 'handshake_ack').payload;
        return {
            conn,
            ack,
            epoch: ack.session_epoch,
            frames: type => conn.frames().filter(f => f.type === type),
            events: () => conn.frames().filter(f => f.event === 'indicator_activated'),
            async command(op, payload, operation_id = 1) {
                conn.send({ op, payload: { epoch: ack.session_epoch, operation_id, ...payload } });
                await tick();
            },
        };
    };
    await tick();
    const first = await handshake(peer());
    return { ext, first, peer, handshake };
}

// Policy-sized image: pixel 0 is half-transparent white, the rest opaque teal.
const IMAGE_BYTES = POLICY.indicator.image_bytes;
const IMAGE = Array.from({ length: IMAGE_BYTES }, (_, i) => (i < 4 ? [255, 255, 255, 128][i] : [0x5f, 0xd6, 0xc8, 255][i % 4]));
// What St.ImageContent must receive: straight alpha premultiplied.
const PREMULTIPLIED = IMAGE.map((v, i) => (i < 3 ? Math.round(v * 128 / 255) : v));
const imageOf = actor => actor.content;
const item = (id, kind, label, more = {}) => ({ id, kind, label, enabled: true, checked: false, ...more });
const publication = (seq = 1, extra = {}) => ({
    seq,
    button_name: 'Painel Tessera',
    tooltip: 'Tessera: Organização ativa',
    icon_rgba: IMAGE,
    organizing: true,
    items: [
        item(0, 'header', 'Organização ativa', { enabled: false }),
        item(1, 'submenu', 'Layout', {
            children: [
                item(2, 'radio', 'Grade', { checked: true, shortcut: 'Super+Alt+G', thumbnail_rgba: IMAGE }),
                item(3, 'radio', 'Colunas', { thumbnail_rgba: IMAGE }),
            ],
        }),
        item(4, 'separator', ''),
        item(5, 'check', 'Organizar janelas', { checked: true, shortcut: 'Super+Alt+T' }),
        item(6, 'action', 'Preferências…', { attention: 'Falta permissão', accessible_name: 'Preferências… — falta permissão' }),
        item(7, 'action', 'Sair', { enabled: false }),
    ],
    ...extra,
});
const button = () => ui.Main.panel.statusArea['tessera-indicator'];
const hint = it => it.children.find(c => c.style_class === 'tessera-indicator-hint');

// Announced only when the Shell can draw: the three UI modules loaded.
{
    const h = await boot();
    assert.ok(h.first.ack.supported_operations.includes('indicator_publish'));
}
{
    const h = await boot({ panel: false });
    assert.ok(!h.first.ack.supported_operations.includes('indicator_publish'), 'no panel modules, nothing announced');
}
// An observer reads; it never draws, and the op is not even announced to it.
{
    const h = await boot();
    const observer = await h.handshake(h.peer(), { role: 'observer' });
    assert.ok(!observer.ack.supported_operations.includes('indicator_publish'));
    await observer.command('indicator_publish', { indicator: publication() });
    assert.equal(observer.frames('refused')[0].payload.reason, 'Observer is read-only');
    assert.equal(button(), undefined, 'an observer draws nothing');
}

{
    const saved = { ...globalThis.__indicatorPolicy.indicator.organizing_opacity };
    Object.assign(globalThis.__indicatorPolicy.indicator.organizing_opacity, { false: 81, true: 201 });
    const h = await boot();
    await h.first.command('indicator_publish', { indicator: publication() });
    assert.equal(button().children[0].children[0].opacity, 201);
    await h.first.command('indicator_publish', { indicator: publication(2, { organizing: false }) }, 2);
    assert.equal(button().children[0].children[0].opacity, 81);
    Object.assign(globalThis.__indicatorPolicy.indicator.organizing_opacity, saved);
}
{
    const values = globalThis.__indicatorPolicy.indicator.attention_icon;
    const saved = values.true;
    values.true = 'test-attention-symbolic';
    const h = await boot();
    await h.first.command('indicator_publish', { indicator: publication(1, { attention: 'reason' }) });
    assert.ok(button().menu.items[4].children.some(c => c.icon_name === 'test-attention-symbolic'));
    assert.equal(button().children[0].children[1].icon_name, 'test-attention-symbolic', 'the panel sign is the same');
    values.true = saved;
}

// publish: one button in the status area, the model rendered as given.
{
    const h = await boot();
    await h.first.command('indicator_publish', { indicator: publication(3) }, 9);
    const [answer, ...rest] = h.first.frames('indicator_published');
    assert.equal(rest.length, 0, 'one answer per command');
    assert.deepEqual(answer.payload, { epoch: h.first.epoch, operation_id: 9, seq: 3 });
    const b = button();
    assert.ok(b, 'the indicator is in the status area');
    assert.equal(b.dontCreateMenu, false);
    assert.equal(b.children.length, 1, 'a panel button lays out one child');
    const [icon, ...signs] = b.children[0].children;
    assert.deepEqual(signs, [], 'no reason, no warning sign');
    const panel = imageOf(icon);
    assert.deepEqual([panel.w, panel.h, panel.stride, panel.format], [30, 19, 120, 'rgba-8888-pre'], 'a 30x19 image');
    assert.deepEqual([icon.width, icon.height], [30, 19], 'drawn at its own size, not scaled');
    assert.deepEqual(panel.bytes.data, PREMULTIPLIED, 'the panel icon is the daemon pixels, premultiplied');
    assert.equal(icon.accessible_name, 'Tessera: Organização ativa');
    assert.equal(icon.opacity, 255);
    const items = b.menu.items;
    assert.equal(items.length, 6);
    assert.equal(items[0].label.text, 'Organização ativa');
    assert.equal(items[0].sensitive, false, 'a header is not clickable');
    assert.equal(items[1].label.text, 'Layout');
    const [grid, columns] = items[1].menu.items;
    assert.equal(grid.ornament, ui.PopupMenu.Ornament.DOT, 'the chosen layout has a dot');
    assert.equal(columns.ornament, ui.PopupMenu.Ornament.NONE);
    assert.equal(hint(grid).text, 'Super+Alt+G', 'the accelerator hint is drawn beside the label');
    assert.doesNotMatch(hint(grid).style, /color/, 'the hint takes the text colour of the Shell theme, light or dark');
    assert.equal(hint(grid).opacity, 178, 'the hint is weaker than the label and can be read');
    assert.equal(hint(grid).style, 'padding-left: 24px;', 'set apart from the label');
    assert.equal(hint(columns), undefined, 'no hint, no label');
    const thumb = grid.children.find(c => c.content);
    assert.deepEqual(imageOf(thumb).bytes.data, PREMULTIPLIED, 'the thumbnail is beside the label');
    assert.ok(grid.children.indexOf(thumb) < grid.children.indexOf(grid.label), 'and before it');
    assert.deepEqual([thumb.width, thumb.height], [30, 19]);
    assert.equal(items[2].separator, true);
    assert.equal(items[3].ornament, ui.PopupMenu.Ornament.CHECK);
    assert.equal(hint(items[3]).text, 'Super+Alt+T');
    assert.ok(items[4].children.some(c => c.icon_name === 'dialog-warning-symbolic'), 'attention is marked');
    assert.equal(items[4].accessible_name, 'Preferências… — falta permissão', 'and spoken as the daemon composed it');
    assert.equal(items[0].accessible_name, undefined, 'no reason, no composed name');
    assert.equal(b.accessible_name, 'Painel Tessera', 'the button is named by the payload');
    assert.equal(items[5].sensitive, false, 'a disabled entry is not clickable');
}

// Without pixels from the daemon the panel shows the theme's icon.
{
    const h = await boot();
    await h.first.command('indicator_publish', { indicator: publication(1, { icon_rgba: [] }) });
    assert.equal(button().children[0].children[0].icon_name, 'view-grid-symbolic');
}

// pick: the controller hears the entry and its publication, in the connection's event stream.
{
    const h = await boot();
    const bystander = h.peer();
    await h.first.command('indicator_publish', { indicator: publication(4) });
    button().menu.items[3].handlers.activate();
    await tick();
    button().menu.items[1].menu.items[1].handlers.activate();
    await tick();
    assert.deepEqual(h.first.events().map(f => [f.payload.publish_seq, f.payload.id]), [[4, 5], [4, 3]]);
    assert.equal(h.first.events()[0].payload.epoch, h.first.epoch);
    const seqs = h.first.conn.frames().filter(f => f.event).map(f => f.payload.seq);
    assert.deepEqual(seqs, seqs.map((_, i) => i + 1), 'activations share the connection seq stream');
    assert.deepEqual(bystander.frames(), [], 'nobody else hears it');
}

// republish: the same button, the new menu.
{
    const h = await boot();
    await h.first.command('indicator_publish', { indicator: publication(1) }, 1);
    const first = button();
    await h.first.command('indicator_publish', { indicator: publication(2, { items: [item(0, 'action', 'Só um')] }) }, 2);
    assert.equal(button(), first, 'never a second icon');
    assert.equal(Object.keys(ui.Main.panel.statusArea).length, 1);
    assert.deepEqual(first.menu.items.map(i => i.label.text), ['Só um']);
    assert.deepEqual(h.first.frames('indicator_published').map(f => f.payload.seq), [1, 2]);
    await h.first.command('indicator_publish', { indicator: publication(3, { organizing: false }) }, 3);
    assert.equal(first.children[0].children[0].opacity, 110, 'the icon is dimmed while windows are not organized');
}

// The reason the daemon gives for Tessera as a whole is a warning sign beside the icon, and it goes
// with the reason.
{
    const h = await boot();
    const shown = () => button().children[0].children.slice(1).map(c => c.icon_name);
    await h.first.command('indicator_publish', { indicator: publication(1, { attention: 'Tiling paused: error on line 2' }) }, 1);
    assert.deepEqual(shown(), ['dialog-warning-symbolic']);
    await h.first.command('indicator_publish', { indicator: publication(2) }, 2);
    assert.deepEqual(shown(), []);
    assert.equal(button().children.length, 1, 'the earlier box is gone');
}

// remove, controller loss and disable() all take the icon away.
{
    const h = await boot();
    await h.first.command('indicator_publish', { indicator: publication() });
    const drawn = button();
    await h.first.command('indicator_remove', {}, 2);
    assert.equal(h.first.frames('indicator_removed')[0].payload.operation_id, 2);
    assert.equal(drawn.destroyed, true);
    assert.equal(button(), undefined);
    await h.first.command('indicator_remove', {}, 3);
    assert.equal(h.first.frames('indicator_removed').length, 2, 'removing nothing is still answered');
}
{
    const h = await boot();
    await h.first.command('indicator_publish', { indicator: publication() });
    h.first.conn.input.push(new Uint8Array(0)); // EOF: the controller is gone
    await tick();
    assert.equal(button(), undefined, 'the dropped controller took its icon with it');
}
{
    const h = await boot();
    await h.first.command('indicator_publish', { indicator: publication() });
    const drawn = button();
    h.ext.disable();
    assert.equal(drawn.destroyed, true, 'disable() removes the icon');
    assert.equal(button(), undefined);
}

// Refusals: stale epoch and every limit; nothing is drawn, the previous menu stays.
// A Shell that wants the Cogl context first still gets the same pixels.
{
    gi.St.ImageContent.needsContext = true;
    const h = await boot();
    await h.first.command('indicator_publish', { indicator: publication(1) }, 1);
    assert.deepEqual(imageOf(button().children[0].children[0]).bytes.data, PREMULTIPLIED, 'drawn on a Shell that takes the context');
    gi.St.ImageContent.needsContext = false;
}

{
    const h = await boot();
    const entries = count => Array.from({ length: count }, (_, i) => item(i, 'action', 'x'));
    // `levels` menus deep: every level but the last is a submenu holding the next.
    const nested = levels => [levels === 1
        ? item(1, 'action', 'x')
        : item(levels, 'submenu', 'x', { children: nested(levels - 1) })];
    const many = entries(65);
    const deep = nested(3);
    const bad = [
        ['stale epoch', { epoch: h.first.epoch + 1, indicator: publication() }],
        ['too many entries', { indicator: publication(1, { items: many }) }],
        ['too deep', { indicator: publication(1, { items: deep }) }],
        ['an image of the wrong size', { indicator: publication(1, { icon_rgba: [1, 2, 3] }) }],
        ['an oversized image', { indicator: publication(1, { icon_rgba: IMAGE.concat([0]) }) }],
        ['a thumbnail of the wrong size', { indicator: publication(1, { items: [item(0, 'action', 'x', { thumbnail_rgba: [1, 2, 3, 4] })] }) }],
        ['a long label', { indicator: publication(1, { items: [item(0, 'action', 'x'.repeat(257))] }) }],
        ['a long reason', { indicator: publication(1, { attention: 'x'.repeat(257) }) }],
        ['an unknown kind', { indicator: publication(1, { items: [item(0, 'eval', 'x')] }) }],
        ['no items', { indicator: { seq: 1, button_name: 'b', tooltip: 't', icon_rgba: [], organizing: true } }],
        ['no indicator', {}],
    ];
    for (const [what, payload] of bad) {
        const before = h.first.frames('refused').length;
        await h.first.command('indicator_publish', payload);
        assert.equal(h.first.frames('refused').length, before + 1, `${what} is refused`);
        assert.equal(button(), undefined, `${what} draws nothing`);
    }
    assert.equal(h.first.frames('indicator_published').length, 0);

    // Each bound itself is drawn.
    const largest = [
        ['the most entries', entries(64)],
        ['the deepest menu', nested(2)],
        ['the longest label', [item(0, 'action', 'x'.repeat(256))]],
    ];
    for (const [what, items] of largest) {
        const before = h.first.frames('indicator_published').length;
        await h.first.command('indicator_publish', { indicator: publication(before + 1, { items }) });
        assert.equal(h.first.frames('indicator_published').length, before + 1, `${what} is drawn`);
    }
}

console.log('indicator.mjs ok');
