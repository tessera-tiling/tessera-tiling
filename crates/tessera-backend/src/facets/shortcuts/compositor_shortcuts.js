// SPDX-License-Identifier: GPL-3.0-or-later
// A normalized GNOME accelerator is mod+mod|key.
function gnomeRefusesTextKey(normalized, policy, protectedModifiers, nonTextKeys) {
    const [mods, key] = normalized.split('|');
    if (mods.split('+').some(modifier => protectedModifiers.has(modifier))) return false;
    const functionKey = /^f([1-9][0-9]*)$/.exec(key);
    return !(nonTextKeys.has(key)
        || (functionKey !== null && Number(functionKey[1]) <= policy.max_function_key)
        || key.startsWith(policy.non_text_prefix));
}
