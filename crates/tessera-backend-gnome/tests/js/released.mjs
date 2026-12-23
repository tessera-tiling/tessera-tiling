// SPDX-License-Identifier: GPL-3.0-or-later
// Runs a released extension unmodified against fake Shell objects and prints, as a JSON array, every
// frame it writes: the refusal of this build's protocol version, then the answers and events of a
// session in its own version (`TESSERA_PROTOCOL_VERSION`). tests/js_released.rs decodes them with the
// daemon's own types.
// Usage: node released.mjs <path/to/extension.js> <protocol version of this build>
import { FakeConnection, installShell, nextSessionEpoch, tick } from './fake_gi.mjs';

const [, , extension, current] = process.argv;
const gnome = installShell();
await gnome.load(extension);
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
await ask('move_resize_window', { operation_id: 1, window_id: 7, frame: { x: 10, y: 20, width: 300, height: 200 } });
s.win.emit('position-changed');
await tick();

console.log(JSON.stringify([...refused.frames(), ...s.conn.frames()]));
