// SPDX-License-Identifier: GPL-3.0-or-later
// A boolean the compositor answered as a state fact: null when it was not read (never false).
function wireFact(value) {
    return typeof value === 'boolean' ? value : null;
}

// One window's state facts on the wire. Every fact is always sent, null only when it was not
// read; off-space is judged on the Rust side from the window's workspaces.
function wireState(facts) {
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
function wireLimitAxis(value, isMax, unlimitedFrom) {
    return isMax && (!(value > 0) || value >= unlimitedFrom) ? 0 : Math.max(0, Math.round(value));
}

// A size limit as `[width, height]`, or null when neither axis limits the window.
function wireSizeLimit(width, height, isMax, unlimitedFrom) {
    const w = wireLimitAxis(width, isMax, unlimitedFrom), h = wireLimitAxis(height, isMax, unlimitedFrom);
    return w === 0 && h === 0 ? null : [w, h];
}
