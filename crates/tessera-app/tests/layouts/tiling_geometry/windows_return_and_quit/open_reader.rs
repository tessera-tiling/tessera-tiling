// SPDX-License-Identifier: GPL-3.0-or-later
//! Another program reads the files of Tessera. Windows then refuses to replace them; the other
//! systems replace an open file.
use super::*;

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdout, Command as Program, Stdio};
use std::time::Instant;

use tessera_config::monitor_arrangements::{self, Archive};
use tessera_config::{AppConfig, load_config, save_config, write_session};
use tessera_core::saved_session::{SESSION_FORMAT_VERSION, SavedSession, SessionName};

/// Another process that has `path` open.
struct Reader(Child, BufReader<ChildStdout>);

impl Reader {
    fn open(path: &Path) -> Self {
        let file = path.display();
        let mut program = if cfg!(windows) {
            let script = format!(
                "$f = [IO.File]::Open('{file}', 'Open', 'Read', 'Read'); 'ready'; \
                 [void][Console]::In.ReadLine(); 'soon'; Start-Sleep -Milliseconds 150; $f.Close()"
            );
            let mut shell = Program::new("powershell.exe");
            shell.args(["-NoProfile", "-NonInteractive", "-Command", &script]);
            shell
        } else {
            let script =
                format!("exec 3<'{file}'; echo ready; read -r line; echo soon; sleep 0.15");
            let mut shell = Program::new("sh");
            shell.args(["-c", &script]);
            shell
        };
        let mut child = program
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let answers = BufReader::new(child.stdout.take().unwrap());
        let mut reader = Self(child, answers);
        reader.expect("ready");
        reader
    }

    fn expect(&mut self, answer: &str) {
        let mut line = String::new();
        self.1.read_line(&mut line).unwrap();
        assert_eq!(line.trim(), answer);
    }

    /// Returns once the program got the order: a busy computer can wake it up later than the half
    /// second that a save waits.
    fn close_soon(&mut self) {
        writeln!(self.0.stdin.as_mut().unwrap()).unwrap();
        self.expect("soon");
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
        if cfg!(windows) {
            let now = [read(&places), read(&f.config)];
            assert_eq!(now, before, "both saves are refused");
        }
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
    if closes || !cfg!(windows) {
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
fn a_quit_ends_and_leaves_whole_files_when_another_program_reads_on() {
    quit_while_files_are_read(false);
}

fn session(saved_at_unix: u64) -> SavedSession {
    SavedSession {
        version: SESSION_FORMAT_VERSION,
        name: SessionName::new("desk").unwrap(),
        saved_at_unix,
        entries: Vec::new(),
    }
}

/// Every file with its first content, and the save that changes it.
type Save = fn(&Path) -> bool;
const FILES: [(&str, Save); 3] = [
    ("tessera.yml", |dir| {
        let path = dir.join("tessera.yml");
        let (mut config, _) = load_config(&path).unwrap_or_else(|_| (AppConfig::default(), vec![]));
        config.window_margin_size += 1;
        save_config(&path, &config).is_ok()
    }),
    ("desk.json", |dir| {
        let next = std::fs::metadata(dir.join("desk.json")).map_or(1, |_| 2);
        write_session(dir, &session(next)).is_ok()
    }),
    ("places.json", |dir| {
        let path = dir.join("places.json");
        let mut places = monitor_arrangements::load(&path).unwrap_or_else(|_| Archive::default());
        let id = WindowId::new(places.entries.len() as u64 + 1);
        let frame = rect(0, 0, 10, 10);
        places.entries.insert(id, ("App".into(), frame));
        monitor_arrangements::save(&path, &places).is_ok()
    }),
];

/// The files that lose the change of a save which meets a program that closes the file soon.
#[test]
fn a_save_waits_for_a_program_that_soon_closes_the_file() {
    let mut lost = Vec::new();
    for (name, save) in FILES {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(name);
        assert!(save(dir.path()), "{name}: the first save");
        let before = std::fs::read(&path).unwrap();
        let mut reader = Reader::open(&path);
        reader.close_soon();
        if !save(dir.path()) || std::fs::read(&path).unwrap() == before {
            lost.push(name);
        }
    }
    assert!(lost.is_empty(), "{lost:?}");
}

#[test]
fn a_save_beside_a_program_that_reads_on_leaves_one_whole_file() {
    for (name, save) in FILES {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(name);
        assert!(save(dir.path()), "{name}: the first save");
        let before = std::fs::read(&path).unwrap();
        let reader = Reader::open(&path);
        assert_eq!(save(dir.path()), !cfg!(windows), "{name}");
        drop(reader);
        let same = std::fs::read(&path).unwrap() == before;
        assert_eq!(same, cfg!(windows), "{name}");
        let files = std::fs::read_dir(dir.path()).unwrap().count();
        assert_eq!(files, 1, "{name}: no temporary file stays");
    }
}
