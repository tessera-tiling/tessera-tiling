// SPDX-License-Identifier: GPL-3.0-or-later
//! Run the rule controller against the real window manager, and read back its inventory.

use std::time::{Duration, Instant};

use tessera_app::wiring::{App, Input, preferences_model};
use tessera_backend::output_storage_keys;
use tessera_core::observed::WindowMembership;
use tessera_i18n::ids;

mod fixture;
use crate::undo_live::Desk;
use fixture::{
    assert_empty, launch, named, neighbors, open_live, sample, tick, wait_for_first_observation,
    wait_neighbors,
};

const TARGET: &str = "TesseraRuleTarget";
const NEIGHBORS: [&str; 2] = ["TesseraRuleNeighborOne", "TesseraRuleNeighborTwo"];
const POLL: Duration = Duration::from_millis(25);
const DEADLINE: Duration = Duration::from_secs(15);
const QUIET: Duration = Duration::from_millis(400);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Case {
    Disabled,
    Monitor,
    Combined,
    Disconnected,
    Maximized,
}

fn unavailable(app: &App, message: tessera_i18n::Message) -> bool {
    preferences_model(app)
        .debug
        .diagnostic_summary
        .is_some_and(|summary| {
            summary
                .workspace_assignment_diagnostics
                .iter()
                .any(|row| row.message_id == message)
        })
}

/// Check the disabled negative control and every monitor destination against one live backend.
/// The elapsed samples are inventory observations, not compositor paint counts.
pub fn exercise() {
    exercise_after_inventory(|_| true);
}

/// Run the scenario after the fixture's inventory prerequisite is visible to the backend.
pub fn exercise_after_inventory(is_ready: impl Fn(&tessera_backend::Snapshot) -> bool) {
    run(false, is_ready);
}

#[cfg(windows)]
pub fn exercise_mixed_scale() {
    run(true, |_| true);
}

fn run(require_mixed_scale: bool, is_ready: impl Fn(&tessera_backend::Snapshot) -> bool) {
    const BASE: &str = "tiling-enabled: true\nfloat-small-windows: false\nlayouts: [tall]\nenables-layout-hud: false\n";
    let desk = Desk::live().expect("live placement backend");
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("tessera.yml");
    std::fs::write(&config, BASE).unwrap();
    let probe = open_live(&config, &desk.registry);
    assert_empty(&probe);
    let started = Instant::now();
    let snapshot = loop {
        let snapshot = sample(&probe);
        if is_ready(&snapshot) {
            break snapshot;
        }
        assert!(
            started.elapsed() < DEADLINE,
            "live backend inventory is not ready"
        );
        std::thread::sleep(POLL);
    };
    eprintln!(
        "live backend workspace count: {}",
        snapshot.workspaces.len()
    );
    let connected: Vec<_> = snapshot
        .outputs
        .iter()
        .filter(|o| o.connected && o.frame.is_some())
        .map(|o| (o, probe.backend().output_handle(o)))
        .collect();
    let [a, b, ..] = connected.as_slice() else {
        crate::test_env::skip(
            "monitor_rule_live",
            "requires two connected monitors with frames",
        );
        return;
    };
    let keys = output_storage_keys(&connected);
    let source = a.0.output;
    let source_frame = a.0.frame.unwrap();
    let target = b.0.output;
    let target_frame = b.0.frame.unwrap();
    #[cfg(windows)]
    {
        let geometry = probe.backend().output_geometry().expect("monitor geometry");
        let scales = (geometry.scale(source).ok(), geometry.scale(target).ok());
        eprintln!("measured monitor scales: {scales:?}");
        if require_mixed_scale && !matches!(scales, (Some(first), Some(second)) if first != second)
        {
            crate::test_env::skip(
                "monitor_rule_live",
                "requires two Windows monitors with different measured scales",
            );
            return;
        }
    }
    let target_key = &keys[1].key;
    assert!(
        keys.iter()
            .all(|entry| entry.key != "port-tessera-rule-test-disconnected")
    );
    let mut named_workspace = snapshot
        .workspaces
        .iter()
        .copied()
        .find(|workspace| *workspace != snapshot.workspace);
    let workspace_move = probe.backend().window_workspace_move().is_ok();
    let spans = |output| {
        probe
            .backend()
            .output_geometry()
            .is_ok_and(|geometry| geometry.spans_workspaces(output))
    };
    let target_spans = spans(target);
    let source_spans = spans(source);
    drop(probe);
    let quote = |text: &str| serde_json::to_string(text).unwrap();
    let cases: &[Case] = if require_mixed_scale {
        &[Case::Monitor]
    } else {
        &[
            Case::Disabled,
            Case::Monitor,
            Case::Combined,
            Case::Disconnected,
            Case::Maximized,
        ]
    };
    for &case in cases {
        let uses_workspace = matches!(case, Case::Combined | Case::Disconnected);
        if uses_workspace && workspace_move && named_workspace.is_none() {
            crate::test_env::skip(
                "monitor_rule_live",
                "named-workspace case needs a second workspace",
            );
            continue;
        }
        let workspace = if uses_workspace {
            named_workspace.map_or(1, |id| id.raw()).to_string()
        } else {
            "current".into()
        };
        let key = if case == Case::Disconnected {
            "port-tessera-rule-test-disconnected"
        } else {
            target_key
        };
        std::fs::write(&config, format!("{BASE}workspace-assignments:\n  - id: '*'\n    window-titles: ['^{TARGET}$']\n    workspace: {workspace}\n    enabled: {}\n    monitor: {{key: {}, name: 'Rule target monitor'}}\n", case != Case::Disabled, quote(key))).unwrap();
        let fixtures = NEIGHBORS.map(|title| launch(title, source_frame, false));
        let mut app = open_live(&config, &desk.registry);
        app.handle(Input::Start).result.expect("start live tiling");
        let before = wait_neighbors(&mut app, source);
        if !uses_workspace && named_workspace.is_none() {
            let observed = sample(&app);
            named_workspace = observed
                .workspaces
                .iter()
                .copied()
                .find(|workspace| *workspace != observed.workspace);
        }
        let fixture = launch(TARGET, source_frame, case == Case::Maximized);
        let first = wait_for_first_observation(&app, TARGET, case == Case::Maximized);
        assert_eq!(
            first.output,
            Some(source),
            "{case:?}: fixture starts on the source monitor"
        );
        let expected_output = if matches!(case, Case::Monitor | Case::Combined) {
            target
        } else {
            source
        };
        let expected_area = if expected_output == target {
            target_frame
        } else {
            source_frame
        };
        let spans = if expected_output == target {
            target_spans
        } else {
            source_spans
        };
        let expected_workspace = (uses_workspace && workspace_move && !spans)
            .then_some(named_workspace)
            .flatten();
        let expected_diagnostic = if case == Case::Maximized {
            Some(ids::UI_DEBUG_RULE_MONITOR_UNAVAILABLE)
        } else if uses_workspace && !workspace_move {
            Some(ids::UI_DEBUG_RULE_WORKSPACE_UNAVAILABLE)
        } else if uses_workspace && spans {
            Some(ids::UI_DEBUG_WORKSPACE_ASSIGNMENT_WITHOUT_WORKSPACES)
        } else {
            None
        };
        let started = Instant::now();
        let mut source_seen = Duration::ZERO;
        let mut stable = None;
        let mut changed = Instant::now();
        loop {
            assert!(
                started.elapsed() < DEADLINE,
                "{case:?}: target did not settle; last observation {stable:?}"
            );
            tick(&mut app);
            let observed = sample(&app);
            let current =
                named(app.backend(), &observed, TARGET).expect("the test window is inventoried");
            if current.output == Some(source) && !current.state.off_space.is_known_true() {
                source_seen = started.elapsed();
            }
            if matches!(case, Case::Monitor | Case::Combined) {
                assert_eq!(
                    neighbors(&app, &observed, source),
                    Some(before),
                    "{case:?}: source neighbors changed"
                );
            }
            let landed = current.output == Some(expected_output)
                && expected_workspace
                    .is_none_or(|workspace| current.membership == WindowMembership::One(workspace))
                && expected_diagnostic.is_none_or(|reason| unavailable(&app, reason));
            let value = landed.then_some((current.frame, current.membership.clone()));
            if value != stable {
                stable = value;
                changed = Instant::now();
            } else if stable.is_some() && changed.elapsed() >= QUIET {
                let middle_x = i64::from(current.frame.x()) + i64::from(current.frame.width() / 2);
                let middle_y = i64::from(current.frame.y()) + i64::from(current.frame.height() / 2);
                assert!(
                    (i64::from(expected_area.x())
                        ..i64::from(expected_area.x()) + i64::from(expected_area.width()))
                        .contains(&middle_x)
                        && (i64::from(expected_area.y())
                            ..i64::from(expected_area.y()) + i64::from(expected_area.height()))
                            .contains(&middle_y),
                    "{case:?}: observed frame {:?} misses output {:?}",
                    current.frame,
                    expected_area
                );
                if case == Case::Disabled {
                    assert_ne!(
                        current.output,
                        Some(target),
                        "negative control would pass the enabled rule's output check"
                    );
                }
                eprintln!(
                    "{case:?}: settled output {:?}, frame {:?}, workspace {:?}; last source-visible inventory sample at {} ms",
                    current.output,
                    current.frame,
                    current.membership,
                    source_seen.as_millis()
                );
                break;
            }
            std::thread::sleep(POLL);
        }
        drop((fixture, fixtures, app));
        let clean = open_live(&config, &desk.registry);
        assert_empty(&clean);
    }
}
