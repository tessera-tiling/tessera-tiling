// SPDX-License-Identifier: GPL-3.0-or-later
//! A pointer and a keyboard driven through KWin's own EIS endpoint (`ei_input.py`, libei over
//! the compositor's `connectToEIS`): the compositor sees plugged-in devices, so
//! `workspace.cursorPosChanged`, its click selector and its global shortcuts react exactly as
//! for a user's hand.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdout, Command, Stdio};

/// One `ei_input.py` process: it lives, and its device with it, until dropped.
struct Helper {
    child: Child,
    lines: BufReader<ChildStdout>,
}

impl Helper {
    fn start(device: &str) -> Self {
        let mut child = Command::new("python3")
            .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/src/ei_input.py"))
            .arg(device)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("python3 (python-gobject + libei) is part of the kwin-session image");
        let mut lines = BufReader::new(child.stdout.take().expect("piped"));
        let mut line = String::new();
        lines.read_line(&mut line).expect("the helper speaks");
        assert_eq!(line.trim(), "ready", "the EIS {device} never resumed");
        Self { child, lines }
    }

    fn send(&mut self, line: &str) {
        let stdin = self.child.stdin.as_mut().expect("piped");
        writeln!(stdin, "{line}").expect("the helper listens");
        stdin.flush().expect("flushed");
        let mut answer = String::new();
        self.lines
            .read_line(&mut answer)
            .expect("the helper answers");
        assert_eq!(answer.trim(), "done");
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub struct Pointer(Helper);

impl Pointer {
    pub fn start() -> Self {
        Self(Helper::start("pointer"))
    }

    pub fn move_to(&mut self, x: i32, y: i32) {
        self.0.send(&format!("{x} {y}"));
    }

    /// Moves there, then presses and releases the left button.
    pub fn click_at(&mut self, x: i32, y: i32) {
        self.0.send(&format!("{x} {y} click"));
    }

    #[allow(dead_code)]
    pub fn press_at(&mut self, x: i32, y: i32) {
        self.0.send(&format!("{x} {y} press"));
    }

    #[allow(dead_code)]
    pub fn release_at(&mut self, x: i32, y: i32) {
        self.0.send(&format!("{x} {y} release"));
    }
}

/// A keyboard: the compositor reads each key code with its keymap in use.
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
