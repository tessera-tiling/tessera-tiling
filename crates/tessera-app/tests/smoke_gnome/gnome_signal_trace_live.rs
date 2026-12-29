// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

use std::process::Stdio;
use std::time::{Duration, Instant};

use crate::common;
use crate::live_harness;
use tessera_backend_gnome::doubles::gnome_live;

/// The live tests share one Shell and one controller slot: one at a time.
static SESSION: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn resize_trace_records_mutter_signal_before_reread() {
    if !common::test_env::require_profile("gnome_signal_trace_live", &["gnome-wayland"]) {
        return;
    }
    let _session = SESSION
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config");
    std::fs::create_dir_all(config.join("tessera")).unwrap();
    let _window = gnome_live::Client::spawn(&[], dir.path(), "tessera-signal-trace");
    let (mut observer, _) = gnome_live::connect_observer(&gnome_live::socket());
    let window = gnome_live::window_titled(&mut observer, "tessera-signal-trace");
    let before = window.frame;
    let id = window.window.raw();
    drop(observer);
    let log = std::fs::File::create(dir.path().join("tessera.log")).unwrap();
    let _controller = live_harness::Controller(
        live_harness::tessera(
            tessera_app_test_support::harness::cli::cli_test_binary()
                .to_str()
                .expect("UTF-8 executable path"),
            env!("CARGO_TARGET_TMPDIR"),
            &config,
        )
        .args(["--autostart", "--tiling-enabled", "--log"])
        .env("TESSERA_OPERATION_TRACE_DIR", dir.path())
        .env("TESSERA_OPERATION_TRACE_NAME", "signal")
        .stdout(Stdio::from(log.try_clone().unwrap()))
        .stderr(Stdio::from(log))
        .spawn()
        .unwrap(),
    );
    std::thread::sleep(Duration::from_secs(3));
    let _second_window = gnome_live::Client::spawn(&[], dir.path(), "tessera-signal-trace-second");
    let deadline = Instant::now() + Duration::from_secs(40);
    loop {
        let trace =
            std::fs::read_to_string(dir.path().join("trace-signal.ndjson")).unwrap_or_default();
        let rows: Vec<serde_json::Value> = trace
            .lines()
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect();
        for sent in rows
            .iter()
            .filter(|row| row["stage"] == "sent" && row["window"] == id)
        {
            let op = &sent["op_id"];
            let find = |stage: &str| {
                rows.iter()
                    .find(|row| &row["op_id"] == op && row["stage"] == stage)
            };
            if let (Some(event), Some(reread)) = (find("event"), find("reread")) {
                let frame = gnome_live::observed_frames(&gnome_live::socket(), &[id]).unwrap();
                if frame[0].width() == before.width() && frame[0].height() == before.height() {
                    continue;
                }
                let sent_us = sent["ts_us"].as_u64().unwrap();
                let event_us = event["ts_us"].as_u64().unwrap();
                let reread_us = reread["ts_us"].as_u64().unwrap();
                eprintln!("resize trace: {sent}\n{event}\n{reread}");
                assert!(sent_us < event_us, "signal predates dispatch");
                assert!(event_us < reread_us, "reread predates the signal");
                return;
            }
        }
        assert!(
            Instant::now() < deadline,
            "no completed resize trace: {trace}\nlog: {}",
            std::fs::read_to_string(dir.path().join("tessera.log")).unwrap_or_default()
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn trace_rows(dir: &std::path::Path) -> Vec<serde_json::Value> {
    std::fs::read_to_string(dir.join("trace-multi.ndjson"))
        .unwrap_or_default()
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect()
}

/// Every dispatched operation has its `final` row and the trail stopped growing for a second.
fn settled_rows(dir: &std::path::Path) -> Vec<serde_json::Value> {
    let deadline = Instant::now() + Duration::from_secs(40);
    loop {
        let rows = trace_rows(dir);
        let stage = |name: &str| rows.iter().filter(|row| row["stage"] == name).count();
        if stage("sent") > 0 && stage("sent") == stage("final") {
            std::thread::sleep(Duration::from_secs(1));
            if trace_rows(dir).len() == rows.len() {
                return rows;
            }
        }
        assert!(
            Instant::now() < deadline,
            "operations never settled: {rows:?}"
        );
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// The `(width, height)` of a `WIDTHxHEIGHT+X+Y` frame as the trail writes it.
fn frame_size(frame: &serde_json::Value) -> Option<(u32, u32)> {
    let (width, rest) = frame.as_str()?.split_once('x')?;
    let height: String = rest.chars().take_while(char::is_ascii_digit).collect();
    Some((width.parse().ok()?, height.parse().ok()?))
}

fn median(mut values: Vec<u64>) -> Option<u64> {
    values.sort_unstable();
    values.get(values.len() / 2).copied()
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn multi_operation_trace_dates_every_resize() {
    if !common::test_env::require_profile("gnome_signal_trace_live", &["gnome-wayland"]) {
        return;
    }
    let _session = SESSION
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config");
    std::fs::create_dir_all(config.join("tessera")).unwrap();
    let log = std::fs::File::create(dir.path().join("tessera.log")).unwrap();
    let _controller = live_harness::Controller(
        live_harness::tessera(
            tessera_app_test_support::harness::cli::cli_test_binary()
                .to_str()
                .expect("UTF-8 executable path"),
            env!("CARGO_TARGET_TMPDIR"),
            &config,
        )
        .args(["--autostart", "--tiling-enabled", "--log"])
        .env("TESSERA_OPERATION_TRACE_DIR", dir.path())
        .env("TESSERA_OPERATION_TRACE_NAME", "multi")
        .stdout(Stdio::from(log.try_clone().unwrap()))
        .stderr(Stdio::from(log))
        .spawn()
        .unwrap(),
    );
    std::thread::sleep(Duration::from_secs(3));

    let mut windows: Vec<Option<gnome_live::Client>> = Vec::new();
    let mut opened = 0;
    let mut open = |windows: &mut Vec<Option<gnome_live::Client>>, count: usize| {
        for _ in 0..count {
            let title = format!("tessera-multi-{opened}");
            opened += 1;
            windows.push(Some(gnome_live::Client::spawn(&[], dir.path(), &title)));
            let (mut observer, _) = gnome_live::connect_observer(&gnome_live::socket());
            gnome_live::window_titled(&mut observer, &title);
            std::thread::sleep(Duration::from_millis(500));
        }
    };
    let mut next_layout = 0;
    let mut cycle = |times: usize| {
        for _ in 0..times {
            // An explicit selection, not `cycle-layout`. `select-<layout>-layout` toggles: asked for the
            // layout in force it goes back to the previous one. The daemon refuses (geometry-refused) a layout
            // that cannot hold the tiled windows, each live client keeping a 400x300 minimum: `tall`,
            // `wide` and `grid` stop holding them once a window is added under an overlapping layout, and
            // the toggle can land on one of those. A refusal moves on to the next layout, and `maximized`
            // overlaps its windows, so it always takes. The control port answers EAGAIN mid-relayout: ask
            // again.
            const LAYOUTS: [&str; 4] = ["tall", "wide", "grid", "maximized"];
            let end = Instant::now() + Duration::from_secs(30);
            let mut refused = 0;
            loop {
                let action = format!("select-{}-layout", LAYOUTS[next_layout % LAYOUTS.len()]);
                let out = live_harness::tessera(
                    tessera_app_test_support::harness::cli::cli_test_binary()
                        .to_str()
                        .expect("UTF-8 executable path"),
                    env!("CARGO_TARGET_TMPDIR"),
                    &config,
                )
                .args(["do", &action, "--json"])
                .output()
                .unwrap();
                let said = String::from_utf8_lossy(&out.stderr).into_owned();
                if out.status.success() {
                    next_layout += 1;
                    break;
                }
                // The report names the error by its catalog id, then a colon and the detail.
                let report: serde_json::Value =
                    serde_json::from_slice(&out.stdout).unwrap_or_default();
                let error = report["error"]
                    .as_str()
                    .and_then(|text| text.split(':').next());
                let no_room = tessera_i18n::ids::ERROR_APP_COMMAND_GEOMETRY_REFUSED.as_str();
                if error == Some(no_room) && refused < LAYOUTS.len() {
                    eprintln!("{action} refused, the windows do not fit: {said}");
                    next_layout += 1;
                    refused += 1;
                    continue;
                }
                assert!(
                    Instant::now() < end,
                    "tessera do {action}: {} {said}\nlog: {}",
                    out.status,
                    std::fs::read_to_string(dir.path().join("tessera.log")).unwrap_or_default()
                );
                std::thread::sleep(Duration::from_millis(500));
            }
            std::thread::sleep(Duration::from_millis(1500));
        }
    };

    open(&mut windows, 10);
    cycle(3);
    open(&mut windows, 3);
    cycle(3);
    for slot in windows.iter_mut().step_by(3).take(4) {
        drop(slot.take());
    }
    cycle(2);
    open(&mut windows, 4);
    cycle(2);
    let rows = settled_rows(dir.path());
    windows.clear();

    // Kind from the effective size against the window's previous one: the trail names none.
    let mut last_size = std::collections::HashMap::new();
    let mut last_frame = std::collections::HashMap::new();
    let mut table: std::collections::BTreeMap<&str, (usize, Vec<u64>, Vec<u64>)> =
        std::collections::BTreeMap::new();
    for sent in rows.iter().filter(|row| row["stage"] == "sent") {
        let op = &sent["op_id"];
        let find = |stage: &str| {
            rows.iter()
                .find(|row| &row["op_id"] == op && row["stage"] == stage)
        };
        let ts = |row: Option<&serde_json::Value>| row.and_then(|row| row["ts_us"].as_u64());
        let sent_us = ts(Some(sent)).unwrap();
        let (event, reread) = (ts(find("event")), ts(find("reread")));
        let window = sent["window"].as_u64().unwrap();
        let size = find("reread")
            .or_else(|| find("final"))
            .and_then(|row| frame_size(&row["effective"]));
        let previous = size.and_then(|size| last_size.insert(window, size));
        let effective = find("reread")
            .or_else(|| find("final"))
            .map(|row| row["effective"].clone());
        // A window's first placement has no earlier frame in the trail: it counts as a change.
        let changed =
            effective.is_some_and(|now| last_frame.insert(window, now.clone()) != Some(now));
        let kind = match (size, previous) {
            (None, _) => "ended",
            (Some(_), None) => "place",
            (Some(now), Some(before)) if now != before => "resize",
            _ => "move",
        };
        // Mutter dates only a signal that reached the requested frame: a clamped or unchanged one is answered
        // by the extension's fallback timer, undated. A move or place the Shell had already committed at the
        // read needs no signal and is undated too (stamped at the drain, after the reread); a resize waits on the
        // client's commit, so its signal is dated.
        let reached = find("reread").is_some_and(|row| row["effective"] == row["requested"]);
        if kind == "resize" && changed && reached {
            let event =
                event.unwrap_or_else(|| panic!("{kind} {op} changed the frame but has no event"));
            let reread = reread.unwrap_or_else(|| panic!("{op} has an event but no reread"));
            let chain: Vec<_> = rows.iter().filter(|row| &row["op_id"] == op).collect();
            assert!(sent_us <= event, "{op}: event predates dispatch: {chain:?}");
            assert!(
                event < reread,
                "{op}: reread {reread} not after event {event}: {chain:?}"
            );
        }
        match kind {
            "resize" => assert!(event.is_some(), "resize {op} has no event"),
            "move" => assert!(
                reread.is_some_and(|r| sent_us <= r),
                "move {op} has no reread"
            ),
            _ => {}
        }
        let entry = table.entry(kind).or_default();
        entry.0 += 1;
        // Undated rows (event stamped at the daemon's drain, after the reread) stay out of the timing medians.
        if let (Some(event), Some(reread)) = (event, reread)
            && let (Some(to_event), Some(to_reread)) =
                (event.checked_sub(sent_us), reread.checked_sub(event))
        {
            entry.1.push(to_event);
            entry.2.push(to_reread);
        }
    }
    eprintln!("kind count with-event median-sent->event_us median-event->reread_us");
    for (kind, (count, to_event, to_reread)) in &table {
        eprintln!(
            "{kind} {count} {} {:?} {:?}",
            to_event.len(),
            median(to_event.clone()),
            median(to_reread.clone())
        );
    }
    assert!(
        table.get("resize").is_some_and(|(count, ..)| *count > 0),
        "no resize in the trail: {table:?}"
    );
}
