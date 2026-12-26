// SPDX-License-Identifier: GPL-3.0-or-later
// Runs a released extension unmodified against fake Shell objects and prints, as a JSON array, every
// frame it writes: the refusal of this build's protocol version, then the answers and events of a
// session in its own version (`TESSERA_PROTOCOL_VERSION`). tests/js_released.rs decodes them with the
// daemon's own types.
// Usage: node released.mjs <path/to/extension.js> <protocol version of this build>
import { FakeConnection, installShell, nextSessionEpoch, tick } from './fake_gi.mjs';

const [, , extension, current] = process.argv;
const gnome = installShell();
// The panel of the Shell, as far as an indicator needs it: what was drawn is kept.
class Actor {
    constructor(props = {}) { Object.assign(this, props); this.children = []; }
    add_child(child) { this.children.push(child); }
    insert_child_below(child) { this.children.push(child); }
    connect() { return 1; }
    destroy() {}
}
class Menu {
    items = [];
    addMenuItem(item) { this.items.push(item); }
    removeAll() { this.items = []; }
}
class Item extends Actor {
    constructor(label) { super(); this.label = new gnome.gi.St.Label({ text: label }); }
    setOrnament() {}
    setSensitive() {}
}
let drawn = null;
Object.assign(gnome.gi, {
    St: { BoxLayout: class extends Actor {}, Icon: class extends Actor {}, Label: class extends Actor {}, Widget: class extends Actor {} },
    Clutter: { ActorAlign: { CENTER: 'center' }, ContentGravity: { RESIZE_ASPECT: 'resize-aspect' } },
});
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
await gnome.load(extension, src => src
    .replaceAll("import('resource:///org/gnome/shell/ui/main.js')", 'Promise.resolve(globalThis.__ui.Main)')
    .replace("import('resource:///org/gnome/shell/ui/panelMenu.js')", 'Promise.resolve(globalThis.__ui.PanelMenu)')
    .replace("import('resource:///org/gnome/shell/ui/popupMenu.js')", 'Promise.resolve(globalThis.__ui.PopupMenu)'));
const monitor = { get_connector: () => 'DP-1' };
Object.assign(gnome.display, {
    get_n_monitors: () => 1,
    get_monitor_geometry: () => ({ x: 0, y: 0, width: 1920, height: 1080 }),
    get_monitor_scale: () => 1,
});
Object.assign(gnome.monitors, {
    get_monitors: () => [monitor],
    get_logical_monitors: () => [{ get_number: () => 0, get_monitors: () => [monitor] }],
});
const movable = w => {
    let frame = { x: 0, y: 0, width: 10, height: 10 };
    w.get_frame_rect = () => ({ ...frame });
    w.move_resize_frame = (_userOp, x, y, width, height) => { frame = { x, y, width, height }; };
};

const h = await gnome.boot();
h.conn.close();
h.conn.input.push(new Uint8Array(0));
await tick();
const refused = new FakeConnection();
gnome.incoming(refused);
refused.send({ op: 'handshake', payload: { protocol_version: Number(current), session_epoch: nextSessionEpoch() } });
await tick();

const s = await gnome.boot({}, movable);
const ask = async (op, payload = {}) => {
    s.conn.send({ op, payload: { epoch: s.epoch, ...payload } });
    await tick();
};
// A question of a later build: the released extension leaves it unanswered and answers the rest.
await ask('request_snapshot_page', { page_index: 0, include_titles: false, of_a_later_release: true });
await ask('request_workspaces');
await ask('request_pointer');
await ask('request_inspection', { page_index: 0, include_titles: true });
// A field this build added to the menu: the released panel draws the menu all the same.
await ask('indicator_publish', {
    operation_id: 2,
    indicator: {
        seq: 1, button_name: 'Tessera', tooltip: 'Tessera', attention: 'Tiling paused', icon_rgba: [], organizing: false,
        items: [{ id: 0, kind: 'action', label: 'Open the file', enabled: true, checked: false }],
    },
});
if (drawn?.menu.items[0]?.label.text !== 'Open the file') throw new Error('the released panel drew no menu');
await ask('move_resize_window', { operation_id: 1, window_id: 7, frame: { x: 10, y: 20, width: 300, height: 200 } });
s.win.emit('position-changed');
await tick();

console.log(JSON.stringify([...refused.frames(), ...s.conn.frames()]));
