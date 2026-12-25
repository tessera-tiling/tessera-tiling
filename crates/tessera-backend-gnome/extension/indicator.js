// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (c) 2026 Tessera contributors. This file is licensed under the GNU General Public
// License, version 2 or (at your option) any later version; see LICENSE in this directory.
/**
 * The panel indicator. The daemon sends the tray menu it already built and localized; this draws it in
 * the top bar and reports the entry the user picked. It holds no text and no menu logic of its own, runs
 * nothing the daemon sent, and draws only the closed set of entry kinds below.
 *
 * `host` is the extension's session: `current(connection, payload)` (the session of a payload that carries its
 * epoch, else a stale-epoch refusal and null), `refuse(connection, reason)`, `send(connection, frame)` and
 * `emitTo(connection, event, payload)`.
 */

import Clutter from 'gi://Clutter';
import Cogl from 'gi://Cogl';
import GLib from 'gi://GLib';
import St from 'gi://St';

import { POLICY } from './policy.js';

const INDICATOR_ROLE = 'tessera-indicator';
const MAX_INDICATOR_ITEMS = POLICY.indicator.max_items; // entries, submenu entries included
const MAX_INDICATOR_DEPTH = POLICY.indicator.max_depth; // menu and one submenu
const MAX_INDICATOR_TEXT = POLICY.indicator.max_text; // characters of a label, hint or tooltip
const INDICATOR_IMAGE_WIDTH = POLICY.indicator.image_width; // pixels of the panel icon and of a layout thumbnail
const INDICATOR_IMAGE_HEIGHT = POLICY.indicator.image_height;
const INDICATOR_IMAGE_BYTES = POLICY.indicator.image_bytes; // raw RGBA
const INDICATOR_KINDS = new Set(POLICY.indicator.kinds);

// Raw straight-alpha RGBA, never an image file: the Shell's image loaders are not involved.
function validIndicatorImage(bytes) {
    return Array.isArray(bytes) && (bytes.length === 0 || bytes.length === INDICATOR_IMAGE_BYTES) &&
        bytes.every(b => Number.isInteger(b) && b >= 0 && b <= 255);
}

function validIndicatorText(text) {
    return typeof text === 'string' && [...text].length <= MAX_INDICATOR_TEXT;
}

function validIndicatorItems(items, depth, counter) {
    if (!Array.isArray(items)) return false;
    if (items.length > 0 && depth > MAX_INDICATOR_DEPTH) return false;
    for (const item of items) {
        if (!item || typeof item !== 'object' || ++counter.n > MAX_INDICATOR_ITEMS) return false;
        if (!Number.isInteger(item.id) || item.id < 0 || item.id > 0xffffffff || !INDICATOR_KINDS.has(item.kind)) return false;
        if (!validIndicatorText(item.label ?? '')) return false;
        if (item.shortcut != null && !validIndicatorText(item.shortcut)) return false;
        if (item.attention != null && !validIndicatorText(item.attention)) return false;
        if (item.accessible_name != null && !validIndicatorText(item.accessible_name)) return false;
        if (item.thumbnail_rgba !== undefined && !validIndicatorImage(item.thumbnail_rgba)) return false;
        if (!validIndicatorItems(item.children ?? [], depth + 1, counter)) return false;
    }
    return true;
}

function validIndicator(indicator) {
    return !!indicator && typeof indicator === 'object' && Number.isInteger(indicator.seq) && indicator.seq >= 0 &&
        validIndicatorText(indicator.tooltip) && validIndicatorText(indicator.button_name) && validIndicatorImage(indicator.icon_rgba) &&
        (indicator.attention == null || validIndicatorText(indicator.attention)) &&
        typeof indicator.organizing === 'boolean' &&
        validIndicatorItems(indicator.items, 1, { n: 0 });
}

// The pixels as a widget of their own size; Clutter wants them premultiplied.
function indicatorImage(rgba) {
    const pixels = Uint8Array.from(rgba);
    for (let i = 0; i < pixels.length; i += 4) {
        const alpha = pixels[i + 3] / 255;
        for (let c = 0; c < 3; c++) pixels[i + c] = Math.round(pixels[i + c] * alpha);
    }
    const content = St.ImageContent.new_with_preferred_size(INDICATOR_IMAGE_WIDTH, INDICATOR_IMAGE_HEIGHT);
    const args = [GLib.Bytes.new(pixels), Cogl.PixelFormat.RGBA_8888_PRE,
        INDICATOR_IMAGE_WIDTH, INDICATOR_IMAGE_HEIGHT, INDICATOR_IMAGE_WIDTH * 4];
    try {
        content.set_bytes(...args);
    } catch (e) {
        // Newer Shells (46+) take the Cogl context first; an older one never throws here.
        if (!(e instanceof TypeError)) throw e;
        content.set_bytes(global.stage.context.get_backend().get_cogl_context(), ...args);
    }
    return new St.Widget({
        style_class: 'tessera-indicator-image',
        content,
        content_gravity: Clutter.ContentGravity.RESIZE_ASPECT,
        width: INDICATOR_IMAGE_WIDTH,
        height: INDICATOR_IMAGE_HEIGHT,
        y_align: Clutter.ActorAlign.CENTER,
    });
}

export class PanelIndicator {
    constructor(host) {
        this._host = host;
        this._ui = null; // { Main, PanelMenu, PopupMenu } once loaded
        this._button = null;
        this._icon = null;
        this._owner = null; // the connection whose menu is in the panel
    }

    // Loads the Shell's panel modules; until they are there nothing is announced.
    load() {
        return Promise.all([
            import('resource:///org/gnome/shell/ui/main.js'),
            import('resource:///org/gnome/shell/ui/panelMenu.js'),
            import('resource:///org/gnome/shell/ui/popupMenu.js'),
        ]).then(([Main, PanelMenu, PopupMenu]) => { this._ui = { Main, PanelMenu, PopupMenu }; }, () => {});
    }

    get available() {
        return this._ui !== null && typeof this._ui.Main?.panel?.addToStatusArea === 'function';
    }

    // The icon never outlives the controller that drew it: the daemon's own fallback takes over at once.
    release(connection) {
        if (this._owner === connection) this.destroy();
    }

    destroy() {
        this._button?.destroy();
        this._button = null;
        this._box = null;
        this._icon = null;
        this._owner = null;
    }

    // Draws the daemon's menu in the panel, or redraws it in place. Answered by `indicator_published`.
    handlePublish(connection, payload) {
        const state = this._host.current(connection, payload);
        if (!state) return;
        if (!this.available) {
            this._host.refuse(connection, POLICY.reasons.indicator_unavailable);
            return;
        }
        if (!validIndicator(payload.indicator)) {
            this._host.refuse(connection, POLICY.reasons.indicator_malformed);
            return;
        }
        try {
            this._show(payload.indicator, (publish_seq, id) =>
                this._host.emitTo(connection, 'indicator_activated', { publish_seq, id }));
        } catch (e) {
            logError(e, 'Tessera indicator');
            this.destroy();
            this._host.refuse(connection, POLICY.reasons.indicator_failed);
            return;
        }
        this._owner = connection;
        this._host.send(connection, {
            type: 'indicator_published',
            payload: { epoch: state.epoch, operation_id: payload.operation_id, seq: payload.indicator.seq }
        });
    }

    handleRemove(connection, payload) {
        const state = this._host.current(connection, payload);
        if (!state) return;
        this.destroy();
        this._host.send(connection, {
            type: 'indicator_removed',
            payload: { epoch: state.epoch, operation_id: payload.operation_id }
        });
    }

    // Draws `indicator` in place (one icon, ever); `onPick(publish_seq, id)` hears the picked entry.
    _show(indicator, onPick) {
        const { Main, PanelMenu } = this._ui;
        if (!this._button) {
            this._button = new PanelMenu.Button(0.5, indicator.button_name, false);
            Main.panel.addToStatusArea(INDICATOR_ROLE, this._button);
        }
        // No pixels (a layout the thumbnail cannot draw): the theme's symbolic icon, never a blank one.
        this._box?.destroy();
        this._icon = indicator.icon_rgba.length
            ? indicatorImage(indicator.icon_rgba)
            : new St.Icon({ icon_name: POLICY.indicator.fallback_icon, style_class: 'system-status-icon' });
        // A panel button lays out one child: the icon and its warning sign share a box.
        this._box = new St.BoxLayout({ style_class: 'panel-status-indicators-box' });
        this._box.add_child(this._icon);
        const attentionIcon = POLICY.indicator.attention_icon[Boolean(indicator.attention)];
        if (attentionIcon) {
            this._box.add_child(new St.Icon({ icon_name: attentionIcon, style_class: 'system-status-icon' }));
        }
        this._button.add_child(this._box);
        this._icon.accessible_name = indicator.tooltip;
        this._button.accessible_name = indicator.button_name;
        this._icon.opacity = POLICY.indicator.organizing_opacity[indicator.organizing];
        this._button.menu.removeAll();
        for (const item of indicator.items) this._add(this._button.menu, item, indicator.seq, onPick);
    }

    _add(menu, item, seq, onPick) {
        const { Ornament, PopupMenuItem, PopupSeparatorMenuItem, PopupSubMenuMenuItem } = this._ui.PopupMenu;
        if (item.kind === 'separator') {
            menu.addMenuItem(new PopupSeparatorMenuItem());
            return;
        }
        const label = item.label ?? '';
        let entry;
        if (item.kind === 'submenu') {
            entry = new PopupSubMenuMenuItem(label);
            for (const child of item.children ?? []) this._add(entry.menu, child, seq, onPick);
        } else {
            entry = new PopupMenuItem(label);
            if (item.kind === 'check') entry.setOrnament(item.checked ? Ornament.CHECK : Ornament.NONE);
            if (item.kind === 'radio') entry.setOrnament(item.checked ? Ornament.DOT : Ornament.NONE);
            entry.connect('activate', () => onPick(seq, item.id));
        }
        if (item.kind === 'header' || item.enabled === false) entry.setSensitive(false);
        if (item.thumbnail_rgba?.length) entry.insert_child_below(indicatorImage(item.thumbnail_rgba), entry.label);
        if (item.shortcut) {
            entry.add_child(new St.Label({
                text: item.shortcut,
                style_class: 'tessera-indicator-hint',
                style: `padding-left: ${POLICY.indicator.hint_padding_px}px;`,
                opacity: POLICY.indicator.hint_opacity,
                y_align: Clutter.ActorAlign.CENTER,
            }));
        }
        const attentionIcon = POLICY.indicator.attention_icon[Boolean(item.attention)];
        if (attentionIcon) {
            entry.add_child(new St.Icon({ icon_name: attentionIcon, style_class: 'popup-menu-icon' }));
            if (item.accessible_name) entry.accessible_name = item.accessible_name;
        }
        menu.addMenuItem(entry);
    }
}
