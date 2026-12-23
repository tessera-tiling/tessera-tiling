// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (c) 2026 Tessera contributors. This file is licensed under the GNU General Public
// License, version 2 or (at your option) any later version; see LICENSE in this directory.
/**
 * Global shortcuts. The extension grabs accelerators in the Shell's own process with
 * `Meta.Display.grab_accelerator` (what gnome-settings-daemon's media keys use over D-Bus, a route the
 * Shell restricts to its allow-list, so the in-process call is the extension's way), and lifts the
 * Shell's keybinding filter for each grab with `Main.wm.allowKeybinding`. No GSettings key is written
 * and no configuration of the user's is touched: a grab ends with the connection that asked for it.
 *
 * `host` is the extension's session: `current(connection, payload)` (the session of a payload that carries its
 * epoch, else a stale-epoch refusal and null), `session(connection)` (the live session or undefined),
 * `refuse(connection, reason)` and `send(connection, frame)`.
 */

import Gio from 'gi://Gio';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';

import { POLICY } from './policy.js';

const MAX_HOTKEYS = POLICY.hotkeys.max_hotkeys; // accelerators one register_hotkeys may carry
const MAX_GRABS = POLICY.hotkeys.max_grabs; // accelerators grabbed at once, all connections together: more are refused as `grabbed`
const HOTKEY_MODES = POLICY.hotkeys.modes; // Shell.ActionMode bits: see the policy
const MODIFIER_NAMES = POLICY.hotkeys.modifier_names;
const KEY_NAMES = POLICY.hotkeys.key_names;
const PROTECTED_MODIFIERS = new Set(POLICY.hotkeys.protected_modifiers);
// Settings that bind keys. Each is read, never written, to tell the user which binding already owns an accelerator.
const SYSTEM_BINDING_SCHEMAS = [
    'org.gnome.desktop.wm.keybindings',
    'org.gnome.shell.keybindings',
    'org.gnome.mutter.keybindings',
    'org.gnome.mutter.wayland.keybindings',
    'org.gnome.settings-daemon.plugins.media-keys',
];
const MEDIA_KEYS_SCHEMA = 'org.gnome.settings-daemon.plugins.media-keys';
const CUSTOM_BINDING_SCHEMA = 'org.gnome.settings-daemon.plugins.media-keys.custom-keybinding';

// `<Super><Shift>space` -> 'shift+super|space', the same string for every spelling of the same
// chord (modifier order and aliases, key case); null when it is not a modifiers-then-key accelerator.
export function normalizeAccelerator(accelerator) {
    if (typeof accelerator !== 'string') return null;
    const mods = new Set();
    let rest = accelerator.trim();
    for (let match = /^<([A-Za-z0-9_]+)>/.exec(rest); match; match = /^<([A-Za-z0-9_]+)>/.exec(rest)) {
        mods.add(MODIFIER_NAMES[match[1].toLowerCase()] ?? match[1].toLowerCase());
        rest = rest.slice(match[0].length);
    }
    if (rest === '' || /[<>\s]/.test(rest)) return null;
    const key = rest.toLowerCase();
    return `${[...mods].sort().join('+')}|${KEY_NAMES[key] ?? key}`;
}

// Keys that type nothing: the only ones a grab without Control, Alt or Super may take. A letter, digit,
// punctuation mark or space grabbed bare would let any process of this uid read what the user types.
const NON_TEXT_KEYS = new Set(POLICY.hotkeys.non_text_keysyms);
const HOTKEY_REFUSALS = POLICY.hotkeys.refusals;

// True for a normalized accelerator (`mods|key`) that carries no Control, Alt or Super and whose key types text.
// The F-keys up to POLICY.hotkeys.max_function_key and the media keys type nothing, and neither does anything in NON_TEXT_KEYS.
export function isUnmodifiedTextKey(normalized) {
    const [mods, key] = normalized.split('|');
    if (mods.split('+').some(modifier => PROTECTED_MODIFIERS.has(modifier))) return false;
    const functionKey = /^f([1-9][0-9]*)$/.exec(key);
    return !(NON_TEXT_KEYS.has(key)
        || (functionKey !== null && Number(functionKey[1]) <= POLICY.hotkeys.max_function_key)
        || key.startsWith(POLICY.hotkeys.non_text_prefix));
}

// Accelerator -> the binding that owns it ('<schema> <key>'), from the Shell's keybinding settings.
function systemBindings() {
    const owners = new Map();
    const add = (accelerator, owner) => {
        const key = normalizeAccelerator(accelerator);
        if (key !== null && !owners.has(key)) owners.set(key, owner);
    };
    const source = Gio.SettingsSchemaSource.get_default();
    for (const id of SYSTEM_BINDING_SCHEMAS) {
        try {
            const schema = source.lookup(id, true);
            if (!schema) continue;
            const settings = new Gio.Settings({ settings_schema: schema });
            for (const key of schema.list_keys()) {
                if (key === 'custom-keybindings' || schema.get_key(key).get_value_type().dup_string() !== 'as') continue;
                for (const accelerator of settings.get_strv(key)) add(accelerator, `${id} ${key}`);
            }
            if (id !== MEDIA_KEYS_SCHEMA) continue;
            for (const path of settings.get_strv('custom-keybindings')) {
                const custom = new Gio.Settings({ schema_id: CUSTOM_BINDING_SCHEMA, path });
                add(custom.get_string('binding'), `${CUSTOM_BINDING_SCHEMA} ${path}`);
            }
        } catch (e) {
            // A schema this Shell does not install, or one that cannot be read, owns nothing we can name.
        }
    }
    return owners;
}

// The accelerators grabbed for each connection, and the way back from the Shell's action number.
export class HotkeyGrabs {
    constructor(host) {
        this._host = host;
        this._grabs = new Map(); // Meta.KeyBindingAction number -> { connection, id, key }
        this._main = null;
        this._ready = null;
    }

    // Loads ui/main.js, the only way to reach `Main.wm.allowKeybinding`; without it nothing is announced.
    load() {
        this._ready = import('resource:///org/gnome/shell/ui/main.js')
            .then(main => { this._main = main; }, () => {});
        return this._ready;
    }

    ready() {
        return this._ready ?? Promise.resolve();
    }

    get available() {
        return typeof global.display.grab_accelerator === 'function'
            && typeof global.display.ungrab_accelerator === 'function'
            && typeof this._main?.wm?.allowKeybinding === 'function';
    }

    // Replaces what `connection` grabbed with `hotkeys`: { registered: [ids], collisions: [{ id, reason, owner? }] }.
    register(connection, hotkeys) {
        this.release(connection);
        const system = systemBindings();
        const registered = [];
        const collisions = [];
        for (const { id, accelerator } of hotkeys) {
            const key = normalizeAccelerator(accelerator);
            if (key !== null && isUnmodifiedTextKey(key)) {
                collisions.push({ id, reason: HOTKEY_REFUSALS.unmodified_text_key });
                continue;
            }
            const owner = key === null ? undefined : system.get(key);
            if (owner !== undefined) {
                collisions.push({ id, reason: HOTKEY_REFUSALS.occupied, owner });
                continue;
            }
            if (key === null || this._grabs.size >= MAX_GRABS || [...this._grabs.values()].some(grab => grab.key === key)) {
                collisions.push({ id, reason: HOTKEY_REFUSALS.grabbed });
                continue;
            }
            const flags = id === 'show-shortcuts' ? Meta.KeyBindingFlags.IGNORE_AUTOREPEAT : Meta.KeyBindingFlags.NONE;
            const action = global.display.grab_accelerator(accelerator, flags);
            if (action === Meta.KeyBindingAction.NONE) {
                collisions.push({ id, reason: HOTKEY_REFUSALS.grabbed });
                continue;
            }
            this._main.wm.allowKeybinding(Meta.external_binding_name_for_action(action), HOTKEY_MODES);
            this._grabs.set(action, { connection, id, key });
            registered.push(id);
        }
        return { registered, collisions };
    }

    // Lets go of every grab of `connection`; how many there were.
    release(connection) {
        let released = 0;
        for (const [action, grab] of [...this._grabs]) {
            if (grab.connection !== connection) continue;
            global.display.ungrab_accelerator(action);
            this._main.wm.allowKeybinding(Meta.external_binding_name_for_action(action), Shell.ActionMode.NONE);
            this._grabs.delete(action);
            released++;
        }
        return released;
    }

    // The grab behind a Shell action number, or undefined when it is not one of ours.
    grabFor(action) {
        return this._grabs.get(action);
    }

    // Replaces what this connection grabbed with `payload.hotkeys`; answers which ids are grabbed and
    // which are not, and why. Never a success the Shell did not give: a refused grab is a collision.
    // Every hotkey command is answered in kind, or with `refused`: the daemon waits for exactly one of them.
    async handleRegisterHotkeys(connection, payload) {
        const state = this._host.current(connection, payload);
        if (!state) return;
        const hotkeys = payload.hotkeys;
        const valid = Array.isArray(hotkeys) && hotkeys.length <= MAX_HOTKEYS && hotkeys.every(h =>
            h && Number.isInteger(h.id) && h.id >= 0 && h.id <= 0xffffffff && typeof h.accelerator === 'string');
        if (!valid) {
            this._host.refuse(connection, POLICY.reasons.hotkeys_malformed);
            return;
        }
        if (!this.available) await this.ready();
        if (!this._host.session(connection)) return; // dropped while the Shell module loaded
        if (!this.available) {
            this._host.refuse(connection, POLICY.reasons.hotkeys_unavailable);
            return;
        }
        const { registered, collisions } = this.register(connection, hotkeys);
        this._host.send(connection, {
            type: 'hotkeys_registered',
            payload: { epoch: state.epoch, operation_id: payload.operation_id, registered, collisions }
        });
    }

    handleUnregisterHotkeys(connection, payload) {
        const state = this._host.current(connection, payload);
        if (!state) return;
        const released = this.available ? this.release(connection) : 0;
        this._host.send(connection, {
            type: 'hotkeys_released',
            payload: { epoch: state.epoch, operation_id: payload.operation_id, released }
        });
    }
}
