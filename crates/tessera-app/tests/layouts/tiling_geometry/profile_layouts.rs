// SPDX-License-Identifier: GPL-3.0-or-later
//! What the session remembers while a context profile sets layouts and spaces: the values of the
//! user, never those of the profile.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::common::*;
use rstest::rstest;
use tessera_app::control::{ControlJob, PendingOps};
use tessera_app_test_support::{FakeContextProfiles, FakeWallClock, assert_eq};
use tessera_backend::{BackendEvent, Snapshot};
use tessera_control::{AgentRequest, CONFIRM_DEADLINE, Request, Response};
use tessera_core::WorkspaceId;
use tessera_core::commands::{Command, REMEMBERED_LAYOUT_SAVE_DELAY};
use tessera_core::layout::LayoutId;
use tessera_core::model::SlotLayout;
use tessera_core::profiles::{Fact, LocalMinute, LocalTime, Weekday};
use tessera_ui::{PreferencesChange, uniform_margins};

const INDEPENDENT: &str = "layouts: [tall, wide, column]\nindependent-layouts-per-output: true\n";

/// A session on `config` with a profile that sets `set` from 18 to 23 h.
struct Evening {
    f: Fixture,
    clock: Arc<FakeWallClock>,
    timer: ManualClock,
}

impl Evening {
    fn new(config: &str, set: &str) -> Self {
        let profile = format!(
            "profiles:\n  - name: evening\n    when:\n      time: {{ days: [mon], from: \"18:00\", to: \"23:00\" }}\n    set: {set}\n"
        );
        let mut f = fixture_with(&format!("{config}{profile}"), Some(snapshot()));
        // The licence of a session that was opened again gives Pro when it is read, as a reload does.
        f.session = reopen(&f.config, &f.shared);
        // The desktop places every window as Tessera asks, so no window seems to refuse its size.
        *f.shared.apply_frames.lock().unwrap() = true;
        let timer = f.manual_clock();
        let clock = Arc::new(FakeWallClock::default());
        f.session
            .install_context_profiles(Box::new(FakeContextProfiles::new(clock.clone())));
        f.session.handle(Input::Start).result.unwrap();
        let mut evening = Self { f, clock, timer };
        evening.at(12);
        evening
    }

    fn at(&mut self, hour: u8) {
        self.clock.set(Fact::Known(LocalTime {
            day: Weekday::Mon,
            minute: LocalMinute::from_hm(hour, 0).unwrap(),
        }));
        self.f.tick();
        let expected = (18..23).contains(&hour).then_some("evening");
        let active = self.f.session.active_profile().map(|name| name.as_str());
        assert_eq!(active, expected);
    }

    fn shown(&self, output: &str) -> LayoutId {
        let output = output_id(&self.f.session, output);
        self.f.session.state().effective(Some(output)).layout()
    }

    /// The entry of `output` on the workspace shown.
    fn entry(&self, output: &str) -> SlotLayout {
        let output = output_id(&self.f.session, output);
        self.f.session.state().effective(Some(output))
    }

    /// Sends `request` as an agent does and returns how it ended.
    fn agent(&mut self, ops: &mut PendingOps, request: AgentRequest) -> Response {
        let (reply, mut answer) = tokio::sync::oneshot::channel();
        let job = ControlJob {
            number: None,
            request: Request::Agent(request),
            deadline: CONFIRM_DEADLINE,
            reply,
        };
        ops.submit(&mut self.f.session, &|_| true, job, Instant::now());
        self.f.tick();
        ops.evaluate(&self.f.session, Instant::now() + CONFIRM_DEADLINE);
        answer.try_recv().expect("the limit settles the request")
    }

    fn agent_picks(&mut self, ops: &mut PendingOps, output: &str, layout: LayoutId) {
        let command = Command::OnOutput {
            output: output_id(&self.f.session, output),
            command: Box::new(Command::SelectLayout(layout)),
        };
        let tool = "agent";
        self.agent(ops, AgentRequest::Mutate { tool, command });
    }

    fn pick(&mut self, output: &str, layout: LayoutId) {
        let output = output_id(&self.f.session, output);
        self.f
            .handle(Input::Command(Command::OnOutput {
                output,
                command: Box::new(Command::SelectLayout(layout)),
            }))
            .unwrap();
    }

    fn go_to(&mut self, workspace: u32) {
        let command = Command::SelectWorkspace(WorkspaceId::new(workspace));
        execute_confirmed(&mut self.f.session, &self.f.shared, command);
        self.f.tick();
        assert_eq!(self.f.session.state().workspace.raw(), workspace);
    }

    /// Each layout that the file has for the monitor `key` on `workspace` or on every one.
    fn in_file(&mut self, workspace: u32, key: &str) -> BTreeSet<&'static str> {
        self.wait(REMEMBERED_LAYOUT_SAVE_DELAY);
        let (config, _) = tessera_config::load_config(&self.f.config).unwrap();
        let of_workspace = config.workspace_output_layout_entries(workspace);
        let of_output = config.output_layout_entries();
        [of_workspace.get(key), of_output.get(key)]
            .into_iter()
            .flatten()
            .map(|entry| entry.layout.key())
            .collect()
    }

    fn wait(&mut self, time: Duration) {
        self.timer.advance(time);
        self.f.tick();
    }

    fn restart(&mut self) {
        self.f.session = reopen(&self.f.config, &self.f.shared);
        self.f.session.handle(Input::Start).result.unwrap();
    }

    /// Reports `inventory` and waits until the set of monitors counts as settled.
    fn monitors(&mut self, inventory: Snapshot) {
        *self.f.shared.inventory.lock().unwrap() = Some(inventory);
        let mut events = self.f.shared.events.lock().unwrap();
        events.push(BackendEvent::OutputsChanged);
        drop(events);
        self.f.tick();
        self.wait(Duration::from_secs(5));
        self.f.tick();
    }
}

#[rstest]
#[case::each_workspace_remembers("")]
#[case::one_layout_for_every_workspace("per-workspace-layouts: false\n")]
fn a_choice_on_another_monitor_leaves_the_users_layout_in_the_file(#[case] memory: &str) {
    let config = format!("{INDEPENDENT}{memory}tessera-output-layouts:\n  port-a: wide\n");
    let mut evening = Evening::new(&config, "{ output-layouts: { A: column } }");
    assert_eq!(evening.shown("A"), LayoutId::Wide);

    evening.at(19);
    assert_eq!(evening.shown("A"), LayoutId::Column);
    evening.pick("B", LayoutId::Row);
    assert_eq!(evening.shown("A"), LayoutId::Column);
    assert_eq!(evening.in_file(0, "port-a"), BTreeSet::from(["wide"]));
    assert_eq!(evening.in_file(0, "port-b"), BTreeSet::from(["row"]));

    evening.at(23);
    assert_eq!(evening.shown("A"), LayoutId::Wide);
    assert_eq!(evening.shown("B"), LayoutId::Row);
    assert_eq!(evening.in_file(0, "port-a"), BTreeSet::from(["wide"]));

    evening.restart();
    assert_eq!(evening.shown("A"), LayoutId::Wide);
    assert_eq!(evening.shown("B"), LayoutId::Row);
}

#[test]
fn a_choice_on_the_monitor_of_the_profile_wins_and_stays() {
    let config = format!("{INDEPENDENT}tessera-output-layouts:\n  port-a: wide\n");
    let mut evening = Evening::new(&config, "{ output-layouts: { A: column } }");
    evening.at(19);

    evening.pick("A", LayoutId::Row);
    assert_eq!(evening.shown("A"), LayoutId::Row);
    evening.at(23);
    assert_eq!(evening.shown("A"), LayoutId::Row);
    assert_eq!(evening.in_file(0, "port-a"), BTreeSet::from(["row"]));
}

#[test]
fn the_main_pane_of_a_profiles_layout_ends_with_the_profile() {
    let config = format!("{INDEPENDENT}tessera-output-layouts:\n  port-a: wide\n");
    let mut evening = Evening::new(&config, "{ output-layouts: { A: column } }");
    evening.at(19);

    let output = output_id(&evening.f.session, "A");
    evening
        .f
        .handle(Input::Command(Command::OnOutput {
            output,
            command: Box::new(Command::SetMainPaneRatio(0.7)),
        }))
        .unwrap();
    assert_eq!(evening.in_file(0, "port-a"), BTreeSet::from(["wide"]));
    evening.at(23);
    let entry = evening.f.session.state().effective(Some(output));
    assert_eq!(entry.layout(), LayoutId::Wide);
    assert_eq!(entry.options.main_pane_ratio, 0.5);
}

#[test]
fn every_workspace_shows_the_layout_of_the_profile_and_gets_its_own_back() {
    let config = format!("{INDEPENDENT}tessera-output-layouts:\n  port-a: wide\n");
    let mut evening = Evening::new(&config, "{ output-layouts: { A: column } }");
    evening.go_to(1);
    evening.pick("A", LayoutId::Row);
    evening.go_to(0);
    assert_eq!(evening.shown("A"), LayoutId::Wide);

    evening.at(19);
    for workspace in [1, 2, 0] {
        evening.go_to(workspace);
        assert_eq!(evening.shown("A"), LayoutId::Column, "{workspace}");
    }
    evening.pick("B", LayoutId::Row);
    assert!(!evening.in_file(0, "port-a").contains("column"));
    assert!(!evening.in_file(1, "port-a").contains("column"));

    evening.at(23);
    assert_eq!(evening.shown("A"), LayoutId::Wide);
    evening.go_to(1);
    assert_eq!(evening.shown("A"), LayoutId::Row);
}

#[rstest]
#[case::each_workspace_remembers("")]
#[case::one_layout_for_every_workspace("per-workspace-layouts: false\n")]
fn the_first_layout_of_a_profiles_cycle_is_not_remembered(#[case] memory: &str) {
    let mut evening = Evening::new(&format!("{INDEPENDENT}{memory}"), "{ layouts: [wide] }");
    evening.at(19);
    assert_eq!(evening.shown("A"), LayoutId::Wide);

    evening.pick("B", LayoutId::Row);
    assert!(!evening.in_file(0, "port-a").contains("wide"));
    evening.at(23);
    assert_eq!(evening.shown("A"), LayoutId::Tall);
    evening.restart();
    assert_eq!(evening.shown("A"), LayoutId::Tall);
}

#[test]
fn a_set_of_monitors_keeps_the_space_of_the_user() {
    let config = "window-margins: true\nwindow-margin-size: 6\n";
    let mut evening = Evening::new(config, "{ window-margin-size: 20 }");
    let mut alone = snapshot();
    alone.outputs.retain(|output| output.output != SCREEN_B);
    for window in &mut alone.windows {
        window.output = Some(SCREEN_A);
    }
    let space = |evening: &Evening| evening.f.session.config().window_margin_size;

    evening.at(19);
    evening.monitors(alone.clone());
    evening.monitors(snapshot());
    assert_eq!(space(&evening), 20);
    evening.at(23);
    assert_eq!(space(&evening), 6);

    evening.monitors(alone);
    assert_eq!(space(&evening), 6);
    evening.monitors(snapshot());
    assert_eq!(space(&evening), 6);
}

#[rstest]
#[case::a_save_works_under_the_profile(true)]
#[case::the_profile_ends_before_a_save_works(false)]
fn a_choice_whose_save_failed_outlives_a_profile(#[case] save_works_under_the_profile: bool) {
    let config = format!(
        "{INDEPENDENT}per-workspace-layouts: false\nwindow-margins: true\nwindow-margin-size: 5\ntessera-output-layouts:\n  port-a: tall\n"
    );
    let set = "{ window-margin-size: 20, output-layouts: { A: column } }";
    let mut evening = Evening::new(&config, set);
    let path = evening.f.config.clone();
    let text = std::fs::read_to_string(&path).unwrap();
    block_saves(&path);
    evening.pick("A", LayoutId::Wide);
    let margins = PreferencesChange::SetMargins(uniform_margins(true, 10));
    let answer = evening.f.handle(Input::Preferences(margins));
    answer.expect_err("no save works");
    let save_again = |evening: &mut Evening| {
        std::fs::remove_dir(&path).unwrap();
        std::fs::write(&path, &text).unwrap();
        evening.wait(Duration::from_secs(60));
        let (saved, _) = tessera_config::load_config(&path).unwrap();
        assert_eq!(saved.window_margin_size, 10);
        assert_eq!(saved.output_layouts().get("port-a"), Some(&LayoutId::Wide));
    };

    evening.at(19);
    assert_eq!(evening.shown("A"), LayoutId::Column);
    assert_eq!(evening.f.session.config().window_margin_size, 20);
    if save_works_under_the_profile {
        save_again(&mut evening);
        assert_eq!(evening.shown("A"), LayoutId::Column);
    }

    evening.at(23);
    assert_eq!(evening.shown("A"), LayoutId::Wide);
    assert_eq!(evening.f.session.config().window_margin_size, 10);
    if !save_works_under_the_profile {
        save_again(&mut evening);
    }
}

/// The choice wins until the profile switches, whatever is read again before that.
#[rstest]
#[case::a_new_monitor(true)]
#[case::an_edited_file(false)]
fn a_choice_over_a_profile_stays_until_the_next_switch(#[case] monitor: bool) {
    let config = format!("{INDEPENDENT}tessera-output-layouts:\n  port-a: wide\n");
    let mut evening = Evening::new(&config, "{ output-layouts: { A: column } }");
    evening.at(19);
    evening.go_to(1);
    evening.go_to(0);
    evening.pick("A", LayoutId::Row);
    assert_eq!(evening.in_file(0, "port-a"), BTreeSet::from(["row"]));

    if monitor {
        let mut three = snapshot();
        let mut third = three.outputs[1].clone();
        third.output = tessera_backend::OutputId::new(77);
        third.name = "C".into();
        third.frame = Some(rect(2000, 0, 1000, 800));
        three.outputs.push(third);
        three.screen = rect(0, 0, 3000, 800);
        evening.monitors(three);
        assert_eq!(evening.f.session.state().tiled_outputs().len(), 3);
    } else {
        evening.f.handle(Input::Reload).unwrap();
        evening.f.tick();
    }
    assert_eq!(evening.shown("A"), LayoutId::Row);
    evening.go_to(1);
    assert_eq!(evening.shown("A"), LayoutId::Column);
    evening.go_to(0);
    assert_eq!(evening.shown("A"), LayoutId::Row);

    evening.at(23);
    evening.at(19);
    assert_eq!(evening.shown("A"), LayoutId::Column);
    evening.at(23);
    assert_eq!(evening.shown("A"), LayoutId::Row);
}

#[test]
fn an_undo_under_a_profile_gives_the_file_the_layout_of_the_user() {
    let config = format!(
        "{INDEPENDENT}per-workspace-layouts: false\ntessera-output-layouts:\n  port-a: wide\n"
    );
    let mut evening = Evening::new(&config, "{ output-layouts: { A: column } }");
    let mut ops = PendingOps::default();
    evening.at(19);
    evening.agent_picks(&mut ops, "A", LayoutId::Grid);
    assert_eq!(evening.in_file(0, "port-a"), BTreeSet::from(["grid"]));

    evening.agent(&mut ops, AgentRequest::RestoreLastArrangement);
    assert_eq!(evening.shown("A"), LayoutId::Column);
    assert_eq!(evening.in_file(0, "port-a"), BTreeSet::from(["wide"]));
    evening.at(23);
    assert_eq!(evening.shown("A"), LayoutId::Wide);
    evening.restart();
    assert_eq!(evening.shown("A"), LayoutId::Wide);
}

/// The undo gives back the layout of the user, also when a profile began or ended in between.
#[rstest]
#[case::the_profile_ended(19, 23, LayoutId::Wide)]
#[case::the_profile_began(12, 19, LayoutId::Column)]
fn an_undo_across_a_switch_restores_only_the_user(
    #[case] action: u8,
    #[case] undo: u8,
    #[case] shown: LayoutId,
) {
    let config = format!("{INDEPENDENT}tessera-output-layouts:\n  port-a: wide\n");
    let mut evening = Evening::new(&config, "{ output-layouts: { A: column } }");
    let mut ops = PendingOps::default();
    evening.at(action);
    evening.agent_picks(&mut ops, "A", LayoutId::Grid);
    evening.at(undo);

    let answer = evening.agent(&mut ops, AgentRequest::RestoreLastArrangement);
    assert!(matches!(answer, Response::Mutation(..)), "{answer:?}");
    assert_eq!(evening.shown("A"), shown);
    assert_eq!(evening.entry("A").user().layout(), LayoutId::Wide);
    assert_eq!(evening.in_file(0, "port-a"), BTreeSet::from(["wide"]));
}

/// "Restore layouts" gives the user the same as without a profile, and the profile stays on top.
#[test]
fn the_reset_reaches_the_user_beneath_a_profile() {
    let config = format!("{INDEPENDENT}tessera-output-layouts:\n  port-a: wide\n");
    let after = |hour| {
        let mut evening = Evening::new(&config, "{ output-layouts: { A: column } }");
        let output = output_id(&evening.f.session, "A");
        let ratio = Command::OnOutput {
            output,
            command: Box::new(Command::SetMainPaneRatio(0.7)),
        };
        evening.f.handle(Input::Command(ratio)).unwrap();
        evening.at(hour);
        let reset = Input::Preferences(PreferencesChange::ResetLayouts);
        evening.f.handle(reset).unwrap();
        (evening.shown("A"), evening.entry("A").user().clone())
    };
    let (without, user) = after(12);
    assert_eq!(after(19), (LayoutId::Column, user.clone()));
    assert_eq!(without, user.layout());
}

#[test]
fn the_main_pane_of_a_set_of_monitors_goes_to_the_user() {
    let mut evening = Evening::new(
        "layouts: [tall, wide]\nper-workspace-layouts: false\n",
        "{ layouts: [wide] }",
    );
    let mut alone = snapshot();
    alone.outputs.retain(|output| output.output != SCREEN_B);
    for window in &mut alone.windows {
        window.output = Some(SCREEN_A);
    }
    let ratio = |evening: &mut Evening, ratio| {
        let command = Command::SetMainPaneRatio(ratio);
        evening.f.handle(Input::Command(command)).unwrap();
    };
    ratio(&mut evening, 0.6);
    evening.monitors(alone.clone());
    ratio(&mut evening, 0.7);
    evening.monitors(snapshot());
    evening.at(19);

    evening.monitors(alone);
    let entry = evening.f.session.state().effective(None);
    assert_eq!(entry.layout(), LayoutId::Wide);
    assert_eq!(entry.options.main_pane_ratio, 0.5);
    assert_eq!(entry.user().options.main_pane_ratio, 0.7);
}
