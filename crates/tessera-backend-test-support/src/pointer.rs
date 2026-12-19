// SPDX-License-Identifier: GPL-3.0-or-later
//! A pointer moved through KWin's own EIS endpoint (`ei_pointer.py`, libei over the
//! compositor's `connectToEIS`): the compositor sees a plugged-in absolute pointer, so
//! `workspace.cursorPosChanged` and its click selector react exactly as for a user's hand.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdout, Command, Stdio};

pub struct Pointer {
    child: Child,
    lines: BufReader<ChildStdout>,
}

impl Pointer {
    pub fn start() -> Self {
        let mut child = Command::new("python3")
            .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/src/ei_pointer.py"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("python3 (python-gobject + libei) is part of the kwin-session image");
        let mut lines = BufReader::new(child.stdout.take().expect("piped"));
        let mut line = String::new();
        lines.read_line(&mut line).expect("the helper speaks");
        assert_eq!(line.trim(), "ready", "the EIS pointer device never resumed");
        Self { child, lines }
    }

    pub fn move_to(&mut self, x: i32, y: i32) {
        self.send(&format!("{x} {y}"));
    }

    /// Moves there, then presses and releases the left button.
    pub fn click_at(&mut self, x: i32, y: i32) {
        self.send(&format!("{x} {y} click"));
    }

    #[allow(dead_code)]
    pub fn press_at(&mut self, x: i32, y: i32) {
        self.send(&format!("{x} {y} press"));
    }

    #[allow(dead_code)]
    pub fn release_at(&mut self, x: i32, y: i32) {
        self.send(&format!("{x} {y} release"));
    }

    fn send(&mut self, line: &str) {
        let stdin = self.child.stdin.as_mut().expect("piped");
        writeln!(stdin, "{line}").expect("the helper listens");
        stdin.flush().expect("flushed");
        let mut answer = String::new();
        self.lines
            .read_line(&mut answer)
            .expect("the helper answers");
        assert_eq!(answer.trim(), "moved");
    }
}

impl Drop for Pointer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
