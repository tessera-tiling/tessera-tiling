// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (c) 2026 Tessera contributors. This file is licensed under the GNU General Public
// License, version 2 or (at your option) any later version; see LICENSE in this directory.
/**
 * The DTO helpers this extension shares with the KWin script: they turn what the Shell read into
 * wire values (state facts, size limits).
 */

// BEGIN GENERATED PRELUDE: `tessera_backend_bridge::render_prelude_module()`. Never edited by hand:
// `print_extension_prelude` in `tests/js_ops.rs` prints the block.
// A boolean the compositor answered as a state fact: null when it was not read (never false).
export function wireFact(value) {
    return typeof value === 'boolean' ? value : null;
}

// One window's state facts on the wire. Every fact is always sent, null only when it was not
// read; off-space is judged on the Rust side from the window's workspaces.
export function wireState(facts) {
    return {
        iconic: facts.iconic,
        fullscreen: facts.fullscreen,
        modal: facts.modal,
        sticky: facts.sticky,
        fixed_size: facts.resizable === null ? null : !facts.resizable,
        maximized: facts.maximized
    };
}

// One axis of a minimum or maximum size. A maximum axis that is not positive or is at or above
// `unlimitedFrom` is "unlimited" and is sent as 0.
export function wireLimitAxis(value, isMax, unlimitedFrom) {
    return isMax && (!(value > 0) || value >= unlimitedFrom) ? 0 : Math.max(0, Math.round(value));
}

// A size limit as `[width, height]`, or null when neither axis limits the window.
export function wireSizeLimit(width, height, isMax, unlimitedFrom) {
    const w = wireLimitAxis(width, isMax, unlimitedFrom), h = wireLimitAxis(height, isMax, unlimitedFrom);
    return w === 0 && h === 0 ? null : [w, h];
}
// A normalized GNOME accelerator is mod+mod|key.
export function gnomeRefusesTextKey(normalized, policy, protectedModifiers, nonTextKeys) {
    const [mods, key] = normalized.split('|');
    if (mods.split('+').some(modifier => protectedModifiers.has(modifier))) return false;
    const functionKey = /^f([1-9][0-9]*)$/.exec(key);
    return !(nonTextKeys.has(key)
        || (functionKey !== null && Number(functionKey[1]) <= policy.max_function_key)
        || key.startsWith(policy.non_text_prefix));
}
// END GENERATED PRELUDE
