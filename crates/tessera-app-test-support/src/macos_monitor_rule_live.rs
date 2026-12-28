// SPDX-License-Identifier: GPL-3.0-or-later
//! Observe a rule on test-owned macOS windows through the public AX backend.

use std::time::{Duration, Instant};

use tessera_app::wiring::{App, Input, preferences_model};
use tessera_backend::{Snapshot, WindowInfo, output_storage_keys};
use tessera_backend_macos::client::{AxClient, SystemAxClient};
use tessera_backend_test_support::live_session::{needs_disposable_desktop, unrun};
use tessera_backend_test_support::own_windows::OwnWindows;

use crate::undo_live::Desk;

const WAIT: Duration = Duration::from_secs(15);
const POLL: Duration = Duration::from_millis(50);
const QUIET: Duration = Duration::from_millis(400);
const ABSENT: &str = "port-tessera-monitor-rule-fixture-disconnected";

/// On a hosted Mac, prove a real move, or report the missing second display as UNRUN.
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
    if std::env::var("GITHUB_ACTIONS").as_deref() != Ok("true") {
        unrun(name, "GitHub Actions", "only the hosted Mac runs this case");
    }
    if !SystemAxClient::new().is_process_trusted() {
        unrun(
            name,
            "Accessibility trust",
            "the test never requests permission",
        );
    }
    let desk = Desk::live().expect("live macOS backend");
    let dir = tempfile::tempdir().expect("isolated test config");
    let path = dir.path().join("tessera.yml");
    let title = format!("TesseraHostedRule{}", std::process::id());
    let base = format!(
        "tiling-enabled: true\nfloat-small-windows: false\nlayouts: [tall]\nenables-layout-hud: false\nfloating-is-blacklist: false\nfloating:\n  - id: '*'\n    window-titles: ['^{title}$']\n"
    );
    std::fs::write(&path, &base).unwrap();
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
    let (key, target) = if moves {
        let Some((index, (target, _))) = connected
            .iter()
            .enumerate()
            .find(|(index, _)| *index != source_index)
        else {
            unrun(
                name,
                "two connected displays",
                "the live AX inventory has only the primary display",
            );
            return;
        };
        (keys[index].key.as_str(), *target)
    } else {
        (ABSENT, *source)
    };
    let source = source.output;
    let area = target.frame.expect("connected display frame");
    let target = target.output;
    let key = serde_json::to_string(key).unwrap();
    drop(probe);
    std::fs::write(&path, format!("{base}workspace-assignments:\n  - id: '*'\n    window-titles: ['^{title}$']\n    workspace: 1\n    monitor: {{key: {key}, name: 'Hosted monitor rule target'}}\n")).unwrap();

    let mut windows = OwnWindows::default();
    let (mut app, diagnostics) = App::load_with_registry(path, "en", &desk.registry).unwrap();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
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
        if let Some(frame) = settled.filter(|_| refused && changed.elapsed() >= QUIET) {
            println!(
                "{name}: pid={pid} source={source:?} target={target:?} settled frame={frame:?}; named workspace unavailable"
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
