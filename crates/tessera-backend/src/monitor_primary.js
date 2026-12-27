// SPDX-License-Identifier: GPL-3.0-or-later
function selectPrimaryOutput(order, screens) {
    return order && order.length > 0 ? order[0] : (screens && screens.length > 0 ? screens[0] : null);
}
