// Snapshot and inspection: loads the shipped extension.js unmodified against fake Shell objects and checks
// the snapshot pages, the monitor geometry and window outputs, the inspection and the window titles.
// Usage: node ops_geometry.mjs <path/to/extension.js>; exits non-zero on the first failed assertion.
import assert from 'node:assert/strict';
import { tick, only, installShell, SHELL_MAJOR } from './fake_gi.mjs';

const gnome = installShell();
await gnome.load(process.argv[2]);
const { boot, state, display, manager, monitors, workspaces, makeWindow } = gnome;

// request_snapshot_page: 300 windows are cut into 256 + 44 and the page index is echoed.
{
    const h = await boot({}, () => { state.windows = Array.from({ length: 300 }, (_, i) => makeWindow(i + 1)); });
    const page = async page_index => {
        const before = h.conn.frames().filter(f => f.type === 'snapshot_page').length;
        h.conn.send({ op: 'request_snapshot_page', payload: { epoch: h.epoch, page_index } });
        await tick();
        const pages = h.conn.frames().filter(f => f.type === 'snapshot_page');
        assert.equal(pages.length, before + 1, 'one snapshot_page per request');
        return pages.at(-1).payload;
    };
    const p0 = await page(0);
    assert.deepEqual([p0.page_index, p0.total_pages, p0.windows.length], [0, 2, 256]);
    const p1 = await page(1);
    assert.deepEqual([p1.page_index, p1.total_pages, p1.windows.length], [1, 2, 44]);
    assert.equal(p1.windows[0].id, 257);
    assert.equal((await page(2)).windows.length, 0, 'a page past the end is empty');
}

// snapshot_page names each window's parent by id: a child listed on page 0 before its parent on
// page 1 keeps the parent's id, and so does a child whose parent page is never requested or whose
// parent is not listed at all (never 'none'). A transient whose parent has no id is said so.
{
    const many = Array.from({ length: 300 }, (_, i) => makeWindow(i + 1));
    const ghost = makeWindow(9999); // a parent no page lists
    many[0].parent = many[299]; // listed on page 1
    many[1].parent = ghost;
    many[2].parent = { get_id: () => 0 };
    const h = await boot({}, () => { state.windows = many; });
    const page = async page_index => {
        h.conn.send({ op: 'request_snapshot_page', payload: { epoch: h.epoch, page_index } });
        await tick();
        return h.conn.frames().filter(f => f.type === 'snapshot_page').at(-1).payload;
    };
    const p0 = await page(0);
    assert.deepEqual(p0.windows.slice(0, 4).map(w => w.parent),
        [{ id: 300 }, { id: 9999 }, 'transient_without_identity', 'none']);
    assert.deepEqual(Object.keys(p0.windows[0].state).sort(),
        ['fixed_size', 'fullscreen', 'iconic', 'maximized', 'modal', 'sticky'], 'every fact is sent');
    const p1 = await page(1);
    assert.deepEqual([p1.windows.at(-1).id, p1.windows.at(-1).parent], [300, 'none']);
}

// A fact the Shell cannot read is null, never false; a parent it cannot answer is 'unknown'.
{
    const odd = Object.assign(makeWindow(1), {
        is_fullscreen: () => { throw new Error('gone'); },
        get_transient_for: () => { throw new Error('gone'); },
    });
    Object.defineProperty(odd, 'maximized_vertically', { get: () => undefined });
    const h = await boot({}, () => { state.windows = [odd]; });
    h.conn.send({ op: 'request_snapshot_page', payload: { epoch: h.epoch, page_index: 0 } });
    await tick();
    const [win] = h.conn.frames().find(f => f.type === 'snapshot_page').payload.windows;
    assert.deepEqual([win.state.fullscreen, win.state.maximized, win.state.iconic, win.parent], [null, null, false, 'unknown']);
}

// A snapshot request of another epoch is refused, not answered.
{
    const h = await boot();
    const before = h.conn.frames().length;
    h.conn.send({ op: 'request_snapshot_page', payload: { epoch: h.epoch + 1, page_index: 0 } });
    await tick();
    assert.deepEqual(h.conn.frames().slice(before).map(f => [f.type, f.payload.reason]), [['refused', 'Stale epoch']]);
}

// request_snapshot_page lists only NORMAL windows (per core tileability policy).
{
    const typed = [[1, 0], [2, 2], [3, 3], [4, 1], [5, 9], [6, 4]].map(([id, type]) => Object.assign(makeWindow(id), { type, attached: id === 4 }));
    const h = await boot({}, () => { state.windows = typed; });
    state.focus = typed[1];
    h.conn.send({ op: 'request_snapshot_page', payload: { epoch: h.epoch, page_index: 0 } });
    await tick();
    const page = h.conn.frames().find(f => f.type === 'snapshot_page').payload;
    assert.deepEqual(page.windows.map(w => w.id), [1]);
    assert.deepEqual(page.windows.map(w => w.state.modal), [false]);
    assert.equal(page.focused_window, null, 'a focused DESKTOP window is not a managed one');
}

// snapshot_page names each workspace by a key that stays with it when its index moves.
{
    const h = await boot();
    const ask = async (include_workspace_keys = true) => {
        h.conn.send({ op: 'request_snapshot_page', payload: { epoch: h.epoch, page_index: 0, include_workspace_keys } });
        await tick();
        return h.conn.frames().filter(f => f.type === 'snapshot_page').at(-1).payload.workspace_keys;
    };
    assert.equal(await ask(null), undefined, 'an older daemon does not ask');
    const before = await ask();
    assert.equal(new Set(before).size, 3, 'each workspace has its own key');
    const [removed] = workspaces.splice(1, 1);
    assert.deepEqual(await ask(), [before[0], before[2]]);
    workspaces.splice(1, 0, removed);
}
// snapshot_page reports connector, primary, work area, exact rational scale,
// and each window's output connector.
{
    const dummyMonitors = [
        { get_connector: () => 'DP-1', is_primary: () => true },
        { get_connector: () => 'HDMI-1', is_primary: () => false },
    ];
    display.get_n_monitors = () => 2;
    display.get_monitor_geometry = i => (i === 0 ? { x: 0, y: 0, width: 1920, height: 1080 } : { x: 1920, y: 0, width: 1280, height: 720 });
    display.get_monitor_scale = i => (i === 0 ? 1 : 1.5);
    monitors.get_monitors = () => dummyMonitors;
    monitors.get_logical_monitors = () => dummyMonitors.map((monitor, i) => ({
        get_number: () => i,
        get_monitors: () => [monitor],
    }));
    const activeWs = {
        index: () => 0,
        get_work_area_for_monitor: i => (i === 0 ? { x: 0, y: 32, width: 1920, height: 1048 } : { x: 1920, y: 0, width: 1280, height: 720 }),
    };
    manager.get_active_workspace = () => activeWs;
    workspaces[0].get_work_area_for_monitor = activeWs.get_work_area_for_monitor;
    // Mutter's DisplayConfig.GetCurrentState: DP-1 reports its millimetres, HDMI-1 none.
    gnome.displayConfig.monitors = [
        [['DP-1', 'DEL', 'U2720Q', '1'], [], { 'width-mm': 597, 'height-mm': 336, 'is-builtin': false }],
        [['HDMI-1', 'ACR', 'X', '2'], [], {}],
    ];
    gnome.displayConfig.calls = 0;

    const w1 = makeWindow(1);
    w1.clientRect = { x: 1, y: 2, width: 8, height: 7 };
    w1.get_workspace = () => null;
    w1.get_monitor = () => 0;
    Object.assign(w1, { shadow: 20, get_min_size: () => [true, 440, 340], get_max_size: () => [true, 840, 2147483647] });
    const w2 = makeWindow(2);
    Object.assign(w2, { shadow: -5, get_min_size: () => [true, 400, 300], get_max_size: () => [true, 800, 0] });
    w2.get_monitor = () => 1;

    const h = await boot({ onlyOnPrimary: true }, () => { state.windows = [w1, w2]; });
    h.conn.send({ op: 'request_snapshot_page', payload: { epoch: h.epoch, page_index: 0, include_workspace_spans: true } });
    await tick();
    const page = h.conn.frames().find(f => f.type === 'snapshot_page').payload;

    // A limit is one of the frame: without a shadow the window draws, with the borders of the Shell.
    assert.deepEqual(page.windows.map(w => [w.min_size, w.max_size]), [[[400, 300], [800, 0]], [[410, 310], [810, 0]]]);
    assert.equal(page.outputs.length, 2);
    assert.deepEqual(page.outputs[0], {
        connector: 'DP-1',
        geometry: { x: 0, y: 0, width: 1920, height: 1080 },
        work_area: { x: 0, y: 32, width: 1920, height: 1048 },
        scale: 1,
        primary: true,
        spans_workspaces: false,
        size_mm: [597, 336],
        identity: ['DEL', 'U2720Q', '1'],
    });
    assert.deepEqual(page.outputs[1], {
        connector: 'HDMI-1',
        geometry: { x: 1920, y: 0, width: 1280, height: 720 },
        work_area: { x: 1920, y: 0, width: 1280, height: 720 },
        scale: 1.5,
        primary: false,
        spans_workspaces: true,
        size_mm: null,
        identity: ['ACR', 'X', '2'],
    });
    assert.equal(gnome.displayConfig.calls, 1, 'one asynchronous GetCurrentState read at enable');
    assert.equal(gnome.displayConfig.syncCalls, 0, 'never a synchronous call into the Shell\'s own bus service');
    // A monitor change reads the sizes again and announces the outputs once the answer lands.
    gnome.displayConfig.monitors = [[['DP-1', 'DEL', 'U2720Q', '1'], [], { 'width-mm': 600, 'height-mm': 340 }]];
    const before = h.conn.frames().filter(f => f.event === 'outputs_changed').length;
    monitors.emit('monitors-changed');
    await tick();
    assert.ok(h.conn.frames().filter(f => f.event === 'outputs_changed').length >= before + 2, 'announced at the change and when the sizes land');
    h.conn.send({ op: 'request_snapshot_page', payload: { epoch: h.epoch, page_index: 0 } });
    await tick();
    const again = h.conn.frames().filter(f => f.type === 'snapshot_page').at(-1).payload;
    assert.deepEqual(again.outputs[0].size_mm, [600, 340]);
    assert.equal(again.outputs[1].size_mm, null);
    // A failed read leaves no size: unknown, never a stale or default value.
    gnome.displayConfig.fail = true;
    monitors.emit('monitors-changed');
    await tick();
    h.conn.send({ op: 'request_snapshot_page', payload: { epoch: h.epoch, page_index: 0 } });
    await tick();
    const failed = h.conn.frames().filter(f => f.type === 'snapshot_page').at(-1).payload;
    assert.equal(failed.outputs[0].size_mm, null);
    gnome.displayConfig.fail = false;
    gnome.displayConfig.monitors = [];
    assert.equal(page.windows[0].output, 'DP-1');
    assert.deepEqual(page.windows[0].client_rect, { x: 1, y: 2, width: 8, height: 7 });
    assert.equal(page.windows[1].output, 'HDMI-1');
    assert.equal(page.windows[0].workspace, null);
}
// Missing connector identity stays unknown; provider must not fabricate a monitor name.
{
    display.get_n_monitors = () => 1;
    display.get_monitor_geometry = () => ({ x: 0, y: 0, width: 100, height: 80 });
    display.get_monitor_scale = () => 1;
    display.get_primary_monitor = undefined;
    const monitor = { get_connector: () => null };
    monitors.get_monitors = () => [monitor];
    monitors.get_logical_monitors = () => [{ get_number: () => 0, get_monitors: () => [monitor] }];
    const h = await boot();
    h.conn.send({ op: 'request_snapshot_page', payload: { epoch: h.epoch, page_index: 0 } });
    await tick();
    const page = h.conn.frames().find(f => f.type === 'snapshot_page').payload;
    assert.equal(page.outputs.length, 1);
    assert.equal(page.outputs[0].connector, null);
    assert.equal(page.outputs[0].primary, true);
    assert.deepEqual(page.outputs[0].geometry, { x: 0, y: 0, width: 100, height: 80 });
}
// P1 review check: disconnected physical monitor and reversed logical/physical order
{
    // 3 physical monitors: eDP-1 (connected), HDMI-1 (disconnected), DP-1 (connected)
    const physMonitors = [
        { get_connector: () => 'eDP-1', is_primary: () => false },
        { get_connector: () => 'HDMI-1', is_primary: () => false },
        { get_connector: () => 'DP-1', is_primary: () => true },
    ];
    // 2 logical monitors in reversed order: logical 0 is DP-1 (phys 2), logical 1 is eDP-1 (phys 0)
    const logicalMonitors = [
        { get_number: () => 0, get_monitors: () => [physMonitors[2]] },
        { get_number: () => 1, get_monitors: () => [physMonitors[0]] },
    ];
    display.get_n_monitors = () => 2;
    display.get_primary_monitor = () => 0; // logical 0 is primary (DP-1)
    display.get_monitor_geometry = i => (i === 0 ? { x: 0, y: 0, width: 3840, height: 2160 } : { x: 3840, y: 0, width: 2880, height: 1920 });
    display.get_monitor_scale = i => (i === 0 ? Math.fround(80 / 23) : Math.fround(960 / 349));
    monitors.get_monitors = () => physMonitors;
    monitors.get_logical_monitors = () => logicalMonitors;

    const activeWs = {
        index: () => 0,
        get_work_area_for_monitor: i => (i === 0 ? { x: 0, y: 32, width: 2560, height: 1408 } : { x: 2560, y: 0, width: 1920, height: 1080 }),
    };
    manager.get_active_workspace = () => activeWs;
    workspaces[0].get_work_area_for_monitor = activeWs.get_work_area_for_monitor;

    const w1 = makeWindow(1);
    w1.get_monitor = () => 0; // on logical 0 (DP-1)
    const w2 = makeWindow(2);
    w2.get_monitor = () => 1; // on logical 1 (eDP-1)

    const h = await boot({}, () => { state.windows = [w1, w2]; });
    h.conn.send({ op: 'request_snapshot_page', payload: { epoch: h.epoch, page_index: 0 } });
    await tick();
    const page = h.conn.frames().find(f => f.type === 'snapshot_page').payload;

    assert.equal(page.outputs.length, 2);
    assert.equal(page.outputs[0].connector, 'DP-1', 'logical 0 must map to DP-1, not eDP-1');
    assert.equal(page.outputs[0].primary, true);
    assert.equal(page.outputs[0].scale, Math.fround(80 / 23), 'the raw Mutter scale, unrounded');
    assert.equal(page.outputs[1].connector, 'eDP-1', 'logical 1 must map to eDP-1, not HDMI-1');
    assert.equal(page.outputs[1].primary, false);
    assert.equal(page.outputs[1].scale, Math.fround(960 / 349));
    assert.equal(page.windows[0].output, 'DP-1');
    assert.equal(page.windows[1].output, 'eDP-1');
}

// request_inspection lists every client whatever its type, with class, pid, type and transience,
// leaves override-redirect windows out and carries the monitors and workspaces on page 0 only.
{
    const typed = [[1, 0], [2, 2], [3, 3], [4, 1], [5, 9], [6, 4]].map(([id, type]) => Object.assign(makeWindow(id), {
        type,
        get_pid: () => 100 + id,
        get_wm_class_instance: () => `inst${id}`,
        get_transient_for: () => (id === 4 ? makeWindow(1) : null),
        allows_resize: () => id !== 3,
    }));
    typed[5].is_override_redirect = () => true;
    const h = await boot({}, () => { state.windows = typed; });
    state.focus = typed[1];
    h.conn.send({ op: 'request_inspection', payload: { epoch: h.epoch, page_index: 0, include_titles: true } });
    await tick();
    const page = h.conn.frames().find(f => f.type === 'inspection').payload;
    assert.deepEqual(page.windows.map(w => w.id), [1, 2, 3, 4, 5], 'every client, not only the tileable ones');
    assert.deepEqual(page.windows.map(w => w.window_type), ['normal', 'desktop', 'dock', 'dialog', 'modal_dialog']);
    assert.deepEqual(page.windows.map(w => w.pid), [101, 102, 103, 104, 105]);
    assert.deepEqual(page.windows.map(w => w.parent), ['none', 'none', 'none', { id: 1 }, 'none']);
    assert.deepEqual(page.windows.map(w => w.state.fixed_size), [false, false, true, false, false]);
    assert.deepEqual(page.windows[0], {
        id: 1, frame: { x: 0, y: 0, width: 10, height: 10 }, workspace: 0,
        state: { iconic: false, fullscreen: false, modal: false, sticky: false, fixed_size: false, maximized: false },
        title: 'w1', wm_class: 'fake', wm_instance: 'inst1', window_type: 'normal', parent: 'none', pid: 101,
    });
    assert.equal(page.focused_window, 2, 'the focused window is reported even when it is not tileable');
    assert.equal(page.active_workspace, 0);
    assert.equal(page.workspaces.length, 3);
    assert.equal(page.shell, `GNOME Shell (Mutter ${SHELL_MAJOR}.1)`);
    assert.equal(page.epoch, h.epoch);
}
// Mutter's allows_resize() is false for every full-screen window: that is not a fixed size, so the
// fact is unknown and the window is not taken for a fixed-size one (and listed as unmanaged).
{
    const windows = [1, 2].map(id => Object.assign(makeWindow(id), {
        full: true, get_pid: () => 100 + id, get_wm_class_instance: () => 'i', allows_resize: () => false,
    }));
    windows[1].full = false;
    const h = await boot({}, () => { state.windows = windows; });
    h.conn.send({ op: 'request_inspection', payload: { epoch: h.epoch, page_index: 0, include_titles: false } });
    await tick();
    const page = h.conn.frames().find(f => f.type === 'inspection').payload;
    assert.deepEqual(page.windows.map(w => [w.state.fullscreen, w.state.fixed_size]), [[true, null], [false, true]]);
}
// Only MODAL_DIALOG is modal; attachment alone is not a modality signal.
{
    const typed = [[1, 0, false], [2, 1, false], [3, 9, false], [4, 1, true]].map(([id, type, attached]) => Object.assign(makeWindow(id), {
        type, attached, get_pid: () => 100 + id, get_wm_class_instance: () => 'i', get_transient_for: () => null, allows_resize: () => true,
    }));
    const h = await boot({}, () => { state.windows = typed; });
    h.conn.send({ op: 'request_inspection', payload: { epoch: h.epoch, page_index: 0, include_titles: false } });
    await tick();
    const page = h.conn.frames().find(f => f.type === 'inspection').payload;
    assert.deepEqual(page.windows.map(w => w.state.modal), [false, false, true, false]);
}
{
    const many = Array.from({ length: 300 }, (_, i) => makeWindow(i + 1));
    const h = await boot({}, () => { state.windows = many; });
    const page = async page_index => {
        h.conn.send({ op: 'request_inspection', payload: { epoch: h.epoch, page_index } });
        await tick();
        return h.conn.frames().filter(f => f.type === 'inspection').at(-1).payload;
    };
    const p0 = await page(0);
    assert.deepEqual([p0.page_index, p0.total_pages, p0.windows.length], [0, 2, 256]);
    const p1 = await page(1);
    assert.deepEqual([p1.page_index, p1.total_pages, p1.windows.length], [1, 2, 44]);
    assert.deepEqual([p1.outputs, p1.workspaces, p1.shell], [[], [], null], 'only page 0 carries the session facts');
}

// Window titles travel only when the request asks for them: snapshot and inspection both.
{
    const h = await boot();
    const ask = async (op, payload) => {
        h.conn.send({ op, payload: { epoch: h.epoch, page_index: 0, ...payload } });
        await tick();
        return h.conn.frames().at(-1).payload.windows.map(w => w.title);
    };
    assert.deepEqual(await ask('request_snapshot_page', {}), [null], 'no title unless asked');
    assert.deepEqual(await ask('request_snapshot_page', { include_titles: false }), [null]);
    assert.deepEqual(await ask('request_snapshot_page', { include_titles: 'yes' }), [null], 'only a literal true asks');
    assert.deepEqual(await ask('request_snapshot_page', { include_titles: true }), ['w7']);
    assert.deepEqual(await ask('request_inspection', {}), [null]);
    assert.deepEqual(await ask('request_inspection', { include_titles: true }), ['w7']);
}
// An older Tessera refuses a page with a field it does not know, so it gets `spans_workspaces` only when it asks.
{
    const h = await boot();
    for (const [payload, sent] of [[{}, false], [{ include_workspace_spans: 'yes' }, false], [{ include_workspace_spans: true }, true]]) {
        h.conn.send({ op: 'request_snapshot_page', payload: { epoch: h.epoch, page_index: 0, ...payload } });
        await tick();
        assert.ok(h.conn.frames().at(-1).payload.outputs.every(output => 'spans_workspaces' in output === sent));
    }
    h.conn.send({ op: 'request_inspection', payload: { epoch: h.epoch, page_index: 0 } });
    await tick();
    assert.ok(h.conn.frames().at(-1).payload.outputs.every(output => !('spans_workspaces' in output)));
}

gnome.done('ops_geometry');
