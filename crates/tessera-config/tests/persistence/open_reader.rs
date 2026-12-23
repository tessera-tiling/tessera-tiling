// SPDX-License-Identifier: GPL-3.0-or-later
//! Windows refuses to replace a file that another program reads, such as a virus scanner.
#![cfg(windows)]

use std::fs::{File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;
use std::time::{Duration, Instant};

use tessera_config::monitor_arrangements::{self, Archive};
use tessera_config::{AppConfig, load_config, save_config, write_session};
use tessera_core::saved_session::{SESSION_FORMAT_VERSION, SavedSession, SessionName};

const FILE_SHARE_READ: u32 = 1;
const FILE_SHARE_ALL: u32 = 7;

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
        let id = tessera_core::layout::WindowId::new(places.entries.len() as u64 + 1);
        let frame = tessera_core::geometry::Rect::new(0, 0, 10, 10).unwrap();
        places.entries.insert(id, ("App".into(), frame));
        monitor_arrangements::save(&path, &places).is_ok()
    }),
];

fn hold(path: &Path, share: u32) -> File {
    OpenOptions::new()
        .read(true)
        .share_mode(share)
        .open(path)
        .unwrap()
}

#[test]
fn a_save_waits_for_a_reader_that_soon_closes_the_file() {
    let mut lost = Vec::new();
    for share in [FILE_SHARE_READ, FILE_SHARE_ALL] {
        for (name, save) in FILES {
            let dir = tempfile::tempdir().unwrap();
            assert!(save(dir.path()), "{name}: the first save");
            let before = std::fs::read(dir.path().join(name)).unwrap();
            let reader = hold(&dir.path().join(name), share);
            let closes = std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(150));
                drop(reader);
            });
            let saved = save(dir.path());
            closes.join().unwrap();
            if !saved || std::fs::read(dir.path().join(name)).unwrap() == before {
                lost.push((name, share));
            }
        }
    }
    assert_eq!(lost, []);
}

#[test]
fn a_save_gives_up_on_a_reader_that_stays_and_keeps_the_old_file() {
    for (name, save) in FILES {
        let dir = tempfile::tempdir().unwrap();
        assert!(save(dir.path()), "{name}: the first save");
        let before = std::fs::read(dir.path().join(name)).unwrap();
        let reader = hold(&dir.path().join(name), FILE_SHARE_READ);
        let started = Instant::now();
        assert!(!save(dir.path()), "{name}");
        // Windows ends a program five seconds after it asked it to quit, and a quit saves up to
        // three files.
        assert!(started.elapsed() < Duration::from_millis(1500), "{name}");
        drop(reader);
        assert_eq!(
            std::fs::read(dir.path().join(name)).unwrap(),
            before,
            "{name}"
        );
        let files = std::fs::read_dir(dir.path()).unwrap().count();
        assert_eq!(files, 1, "{name}: no temporary file stays");
    }
}
