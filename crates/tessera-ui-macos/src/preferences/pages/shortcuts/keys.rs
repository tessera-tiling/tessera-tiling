// SPDX-License-Identifier: GPL-3.0-or-later
//! The key table for mapping AppKit key codes into [`ChordKey`].

use tessera_ui::preferences::chord::ChordKey;

/// Physical keys (ANSI positions) that name the same key in whatever layout:
/// digits, punctuation, the named keys and the function keys.
pub const KEYS: &[(u16, &str)] = &[
    (29, "0"),
    (18, "1"),
    (19, "2"),
    (20, "3"),
    (21, "4"),
    (23, "5"),
    (22, "6"),
    (26, "7"),
    (28, "8"),
    (25, "9"),
    (43, "comma"),
    (47, "period"),
    (27, "minus"),
    (24, "equal"),
    (33, "bracketleft"),
    (30, "bracketright"),
    (41, "semicolon"),
    (39, "apostrophe"),
    (44, "slash"),
    (42, "backslash"),
    (50, "grave"),
    (36, "Return"),
    (76, "Return"),
    (48, "Tab"),
    (49, "space"),
    (51, "BackSpace"),
    (53, "Escape"),
    (117, "Delete"),
    (114, "Insert"),
    (115, "Home"),
    (119, "End"),
    (116, "Page_Up"),
    (121, "Page_Down"),
    (123, "Left"),
    (124, "Right"),
    (125, "Down"),
    (126, "Up"),
    (122, "F1"),
    (120, "F2"),
    (99, "F3"),
    (118, "F4"),
    (96, "F5"),
    (97, "F6"),
    (98, "F7"),
    (100, "F8"),
    (101, "F9"),
    (109, "F10"),
    (103, "F11"),
    (111, "F12"),
    (105, "F13"),
    (107, "F14"),
    (113, "F15"),
    (106, "F16"),
    (64, "F17"),
    (79, "F18"),
    (80, "F19"),
    (90, "F20"),
];

/// The key of a press: a table key by its code, a letter by what the layout types for it;
/// `ChordKey::Other` (a key nobody names) when neither knows it.
pub fn chord_key(code: u16, typed: Option<char>) -> ChordKey {
    KEYS.iter()
        .find(|(known, _)| *known == code)
        .and_then(|(_, name)| ChordKey::from_name(name))
        .or_else(|| typed.and_then(ChordKey::from_char))
        .unwrap_or(ChordKey::Other)
}
