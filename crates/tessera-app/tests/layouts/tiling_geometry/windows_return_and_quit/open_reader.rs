// SPDX-License-Identifier: GPL-3.0-or-later
//! Another program reads the files of Tessera on Windows, which then refuses to replace them.
use super::*;

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, Command as Program, Stdio};
use std::time::Instant;

/// Another process that has `path` open.
struct Reader(Child);

impl Reader {
    fn open(path: &Path) -> Self {
        let script = format!(
            "$f = [IO.File]::Open('{}', 'Open', 'Read', 'Read'); 'ready'; \
             [void][Console]::In.ReadLine(); Start-Sleep -Milliseconds 150; $f.Close()",
            path.display()
        );
        let mut child = Program::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut line = String::new();
        BufReader::new(child.stdout.as_mut().unwrap())
            .read_line(&mut line)
            .unwrap();
        assert_eq!(line.trim(), "ready");
        Self(child)
    }

    fn close_soon(&mut self) {
        writeln!(self.0.stdin.as_mut().unwrap()).unwrap();
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A save is refused, and then the user quits Tessera. `closes`: the program closes the files
/// during the quit.
fn quit_while_files_are_read(closes: bool) {
    let (mut f, clock) = live("floating: ['*']\n", snapshot());
    let places = f.config.with_file_name("monitor-arrangements.json");
    let read = |path: &Path| std::fs::read_to_string(path).unwrap();
    let before = [read(&places), read(&f.config)];
    let mut readers = [Reader::open(&places), Reader::open(&f.config)];

    let (took, log) = capture_logs("warn", || {
        change(&mut f, |s| {
            s.windows[0].frame = rect(200, 300, 411, 300);
            s.windows[0].client = s.windows[0].frame;
        });
        run(&mut f, &clock, 6);
        let _ = f.handle(Input::Action("arrangement-independent-per-output".into()));
        assert_eq!(
            [read(&places), read(&f.config)],
            before,
            "both saves are refused"
        );
        if closes {
            readers.iter_mut().for_each(Reader::close_soon);
        }
        let started = Instant::now();
        let _ = f.handle(Input::Shutdown);
        started.elapsed()
    });
    // Windows ends a program five seconds after it asked it to quit.
    assert!(took < Duration::from_secs(4), "{took:?}");
    drop(readers);
    let after = [read(&places), read(&f.config)];
    if closes {
        let key = "independent-layouts-per-output: true";
        let kept = [after[0].contains("411"), after[1].contains(key)];
        assert_eq!(kept, [true; 2], "places and settings: {after:?}");
        let next = reopen(&f.config, &f.shared);
        let independent = tessera_core::ArrangementMode::IndependentPerOutput;
        assert_eq!(
            next.state().policy.arrangement,
            independent,
            "the next start"
        );
    } else {
        assert_eq!(after, before);
        assert!(log.contains("monitor-arrangements.json"), "{log}");
        let settings = f.config.file_name().unwrap().to_str().unwrap();
        assert!(log.contains(settings), "{log}");
    }
}

#[test]
fn a_quit_keeps_the_last_change_when_another_program_soon_closes_the_files() {
    quit_while_files_are_read(true);
}

#[test]
fn a_quit_ends_and_keeps_the_old_files_when_another_program_reads_on() {
    quit_while_files_are_read(false);
}
