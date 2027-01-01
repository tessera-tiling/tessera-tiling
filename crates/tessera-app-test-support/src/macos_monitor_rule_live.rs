// SPDX-License-Identifier: GPL-3.0-or-later
//! Observe a rule on test-owned macOS windows through the public AX backend.

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::path::Path;
use std::time::{Duration, Instant};

use tessera_app::wiring::{App, Input, preferences_model};
use tessera_backend::{OutputId, OutputInfo, Snapshot, WindowId, WindowInfo, output_storage_keys};
use tessera_backend_macos::client::{AxClient, SystemAxClient};
use tessera_backend_test_support::live_session::{exit_unrun, needs_disposable_desktop, unrun};
use tessera_backend_test_support::own_windows::{OwnWindows, beside_a_person};
use tessera_core::geometry::Rect;

use crate::undo_live::Desk;

const WAIT: Duration = Duration::from_secs(15);
const POLL: Duration = Duration::from_millis(50);
const QUIET: Duration = Duration::from_millis(400);
const ABSENT: &str = "port-tessera-monitor-rule-fixture-disconnected";

/// A rule puts a new window on each other physical monitor, whatever its scale or rotation. Every
/// window that this test did not open keeps its place. `UNRUN` with fewer than two physical monitors.
pub fn move_to_monitor() {
    run("macos_monitor_rule_live", true);
}

/// On a hosted Mac, prove the disconnected-monitor and unsupported-workspace fallback.
pub fn keep_source() {
    run("macos_monitor_rule_workspace_fallback_live", false);
}

fn snapshot(app: &App) -> Snapshot {
    app.backend().snapshot().expect("live AX inventory")
}

fn owned(app: &App, snapshot: Snapshot, pid: u32, title: &str) -> Option<WindowInfo> {
    snapshot.windows.into_iter().find(|window| {
        app.backend()
            .window_metadata(window.window)
            .ok()
            .flatten()
            .is_some_and(|metadata| metadata.pid == Some(pid) && metadata.title == title)
    })
}

fn run(name: &str, moves: bool) {
    needs_disposable_desktop(name);
    if !moves && std::env::var("GITHUB_ACTIONS").as_deref() != Ok("true") {
        unrun(name, "GitHub Actions", "only the hosted Mac runs this case");
    }
    let client = SystemAxClient::new();
    if !client.is_process_trusted() {
        unrun(
            name,
            "Accessibility trust",
            "the test never requests permission",
        );
    }
    let desk = Desk::live().expect("live macOS backend");
    let dir = tempfile::tempdir().expect("isolated test config");
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "tiling-enabled: false\n").unwrap();
    let (probe, diagnostics) = App::load_with_registry(path.clone(), "en", &desk.registry).unwrap();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let inventory = snapshot(&probe);
    let connected: Vec<_> = inventory
        .outputs
        .iter()
        .filter(|output| output.connected && output.frame.is_some())
        .map(|output| (output, probe.backend().output_handle(output)))
        .collect();
    let Some((source_index, (source, _))) = connected
        .iter()
        .enumerate()
        .find(|(_, (output, _))| output.primary)
    else {
        unrun(
            name,
            "a primary display",
            "the live AX inventory has no primary display",
        );
        return;
    };
    let keys = output_storage_keys(&connected);
    assert!(keys.iter().all(|key| key.key != ABSENT));
    let source = source.output;
    let targets: Vec<(&str, &OutputInfo)> = if moves {
        // A display that a program made has no numbers of an EDID.
        let physical = |output: &OutputInfo| output.identity.is_some();
        let others: Vec<_> = connected
            .iter()
            .zip(&keys)
            .filter(|((output, _), _)| output.output != source && physical(output))
            .map(|((output, _), key)| (key.key.as_str(), *output))
            .collect();
        if others.is_empty() || !physical(connected[source_index].0) {
            exit_unrun(
                name,
                "two physical monitors",
                "the live AX inventory has fewer",
            );
        }
        others
    } else {
        vec![(ABSENT, connected[source_index].0)]
    };
    drop(probe);
    let before = frames(&client);
    let result = catch_unwind(AssertUnwindSafe(|| {
        for (key, target) in targets {
            place(name, &desk, &path, key, source, target);
        }
    }));
    if moves {
        let after = frames(&client);
        let moved = before
            .iter()
            .filter(|(window, frame)| after.get(*window).is_some_and(|now| now != *frame))
            .count();
        if let Err(failure) = result {
            eprintln!("{name}: {moved} windows of other programs changed their place");
            resume_unwind(failure);
        }
        if moved > 0 {
            exit_unrun(
                name,
                "a desktop that nobody uses",
                &format!("{moved} windows of other programs changed their place during the run"),
            );
        }
        println!(
            "{name}: {} windows of other programs, none moved",
            before.len()
        );
    } else if let Err(failure) = result {
        resume_unwind(failure);
    }
}

fn frames(client: &SystemAxClient) -> HashMap<WindowId, Rect> {
    let windows = client.windows().expect("live AX inventory");
    windows
        .into_iter()
        .map(|window| (window.window_id, window.frame))
        .collect()
}

/// Opens a window on the display `source` and waits until the rule that names the monitor `key` has
/// put it on `target`. The rule of the [`ABSENT`] monitor also names a workspace, which macOS refuses.
fn place(name: &str, desk: &Desk, path: &Path, key: &str, source: OutputId, target: &OutputInfo) {
    let area = target.frame.expect("connected display frame");
    let target = target.output;
    let title = format!("TesseraMonitorRule{}-{}", std::process::id(), target.raw());
    let named = key == ABSENT;
    let workspace = if named { "    workspace: 1\n" } else { "" };
    let key = serde_json::to_string(key).unwrap();
    std::fs::write(path, format!("tiling-enabled: true\nfloat-small-windows: false\nlayouts: [tall]\nenables-layout-hud: false\n{}workspace-assignments:\n  - id: '*'\n    window-titles: ['^{title}$']\n{workspace}    monitor: {{key: {key}, name: 'Monitor rule target'}}\n", beside_a_person(&[&title]))).unwrap();

    let mut windows = OwnWindows::default();
    let (mut app, diagnostics) =
        App::load_with_registry(path.to_owned(), "en", &desk.registry).unwrap();
    // Not their text: it can hold the serial number of the monitor.
    assert!(diagnostics.is_empty(), "{} diagnostics", diagnostics.len());
    assert!(
        app.backend().window_workspace_move().is_err(),
        "named Space moves must stay unavailable"
    );
    app.handle(Input::Start).result.expect("start rule session");
    app.handle(Input::Tick)
        .result
        .expect("observe before the window opens");
    let pid = windows.open(&[&title]);
    let started = Instant::now();
    let initial = loop {
        if let Some(window) = owned(&app, snapshot(&app), pid, &title) {
            break window;
        }
        assert!(
            started.elapsed() < WAIT,
            "the test-owned window did not appear in the rule inventory; {}",
            crate::undo_live::mac_window_diagnostics(&mut windows, &SystemAxClient::new(), pid)
        );
        crate::undo_live::mac_poll(POLL);
    };
    assert_eq!(
        initial.output,
        Some(source),
        "the owned window starts on the primary display"
    );
    let mut settled = None;
    let mut changed = Instant::now();
    let started = Instant::now();
    loop {
        app.handle(Input::Tick).result.expect("apply the rule");
        let outsider = app.orders_view().into_iter().any(|order| {
            order.attempts > 0
                && app
                    .backend()
                    .window_metadata(order.window)
                    .ok()
                    .flatten()
                    .is_some_and(|metadata| metadata.pid != Some(pid))
        });
        assert!(!outsider, "the session moved a window of another program");
        let window = owned(&app, snapshot(&app), pid, &title);
        let observed = window
            .as_ref()
            .filter(|window| {
                window.output == Some(target)
                    && window.frame.intersection(area) == Some(window.frame)
            })
            .map(|window| window.frame);
        if settled != observed {
            settled = observed;
            changed = Instant::now();
        }
        let refused = preferences_model(&app)
            .debug
            .diagnostic_summary
            .is_some_and(|summary| {
                summary.workspace_assignment_diagnostics.iter().any(|row| {
                    row.message_id == tessera_i18n::ids::UI_DEBUG_RULE_WORKSPACE_UNAVAILABLE
                })
            });
        if let Some(frame) = settled.filter(|_| refused == named && changed.elapsed() >= QUIET) {
            println!(
                "{name}: settled frame={frame:?} source={source:?} target={target:?} area={area:?} named workspace refused={refused}"
            );
            break;
        }
        assert!(
            started.elapsed() < WAIT,
            "{name}: placement or workspace refusal did not settle: {window:?}"
        );
        crate::undo_live::mac_poll(POLL);
    }
    app.handle(Input::Shutdown)
        .result
        .expect("stop rule session");
}
