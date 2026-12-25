// SPDX-License-Identifier: GPL-3.0-or-later
//! A keyboard driven through KWin's own EIS endpoint, like [`crate::pointer`]: the compositor
//! reads each key code with its keymap in use, and its global shortcuts react as for a hand.

use crate::pointer::Helper;

pub struct Keyboard(Helper);

impl Keyboard {
    pub fn start() -> Self {
        Self(Helper::start("keyboard"))
    }

    /// Presses the evdev key `codes` in order and releases them in the reverse order.
    pub fn chord(&mut self, codes: &[u16]) {
        let codes: Vec<String> = codes.iter().map(u16::to_string).collect();
        self.0.send(&codes.join(" "));
    }
}
