// SPDX-License-Identifier: GPL-3.0-or-later
//! Rules, Areas and windows, Shortcuts and About keep a value the session could not write, until
//! its retry is answered or the setting changes elsewhere. A list of rules stays as saved.

use std::cell::RefCell;
use std::rc::Rc;

use rstest::rstest;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_settings::FloatingBundle;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::about_state::AboutPageState;
use tessera_ui::preferences::pages::areas_state::AreasPageState;
use tessera_ui::preferences::pages::driver::{PageEffect, PreferencesPage};
use tessera_ui::preferences::pages::rules::RulesPageState;
use tessera_ui::preferences::pages::shortcuts::ShortcutsPageState;
use tessera_ui::preferences::{
    ChangeFailure, OpenWindows, PreferencesChange, PreferencesModel, RulesState,
    WorkspaceLayoutRow, capture,
};
use tessera_ui::toolkit::component::TreeNode;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui_test_support::{assert_eq, assert_ne};

type Answer = Result<(), ChangeFailure>;

fn not_saved() -> Answer {
    Err(ChangeFailure::NotSaved {
        message: "disk full".to_owned(),
        detail: "no space left".to_owned(),
    })
}

fn rule(app: &str) -> FloatingBundle {
    FloatingBundle {
        bundle_id: app.to_owned(),
        window_titles: Vec::new(),
        enabled: true,
        open_in_main: false,
        sticky: false,
        open_fullscreen: false,
        float_placement: None,
    }
}

fn model() -> PreferencesModel {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.floating.applications = vec![rule("org.one"), rule("org.two")];
    model.floating.float_small_windows = true;
    model.general.follow_space_thrown_windows = false;
    model.general.workspace_auto_back_and_forth = false;
    model.selected_layout = LayoutId::ALL[0];
    model.workspace_layout_rows = [(0, "Work"), (1, "Dev")]
        .map(|(workspace, name)| WorkspaceLayoutRow {
            workspace,
            name: name.to_owned(),
            layout: LayoutId::ALL[0],
        })
        .to_vec();
    model
}

#[derive(Clone, Copy, Debug)]
enum Shown {
    Rules,
    Areas,
    Shortcuts,
    About,
}

/// A page over the model the session holds, which a test edits.
struct Bench {
    held: Rc<RefCell<PreferencesModel>>,
    page: Box<dyn PreferencesPage>,
}

impl Bench {
    fn open(shown: Shown, model: PreferencesModel) -> Self {
        let held = Rc::new(RefCell::new(model));
        let read = {
            let held = Rc::clone(&held);
            move || held.borrow().clone()
        };
        let words = Rc::new(Localizer::with_locale("en"));
        let window = NodeId::root(Surface::Preferences).child("window");
        let content = window.child("content");
        let nothing = || OpenWindows::Listed(Vec::new());
        let mut page: Box<dyn PreferencesPage> = match shown {
            Shown::Rules => {
                let state = RulesState::new(read(), words, Rc::new(nothing), None);
                Box::new(RulesPageState::new(window, state, Box::new(read)))
            }
            Shown::Areas => Box::new(AreasPageState::new(
                content,
                Box::new(move || (read(), nothing())),
            )),
            Shown::Shortcuts => Box::new(ShortcutsPageState::new(content, words, Box::new(read))),
            Shown::About => Box::new(AboutPageState::new(content, Rc::new(read), words)),
        };
        page.reveal("debug.show-info");
        Self { held, page }
    }

    /// The control whose id ends with `end`, as the page draws it.
    fn control(&self, end: &str) -> TreeNode {
        let mut nodes = self.page.tree().nodes();
        nodes
            .find(|node| node.id.to_string().ends_with(end))
            .unwrap_or_else(|| panic!("no {end}"))
            .clone()
    }

    /// The reader's `input` on the control, and the change it asks for.
    fn ask(&mut self, end: &str, input: Edit) -> PreferencesChange {
        let node = self.control(end).id;
        let effects = self.page.handle_event(&node, input).expect("a control");
        let asked = effects.into_iter().find_map(|effect| match effect {
            PageEffect::Submit(change) => Some(change),
            _ => None,
        });
        asked.expect("a change")
    }

    /// The session answers `change`, which it holds from then on when it took it.
    fn answer(&mut self, change: &PreferencesChange, answer: &Answer) {
        if answer.is_ok() {
            capture::keep(&mut self.held.borrow_mut(), change);
        }
        self.page.change_answered(change, answer);
    }

    fn change_elsewhere(&mut self, change: impl Fn(&mut PreferencesModel)) {
        change(&mut self.held.borrow_mut());
        self.page.session_changed();
    }
}

/// The control as a page opened on `model` draws it.
fn drawn(shown: Shown, model: PreferencesModel, end: &str) -> TreeNode {
    Bench::open(shown, model).control(end)
}

#[rstest]
#[case::default_for_other_windows(Shown::Rules, "mode/option:float", Edit::Toggle(true))]
#[case::small_windows(Shown::Rules, "small-windows/switch", Edit::Toggle(false))]
#[case::limit_of_small_windows(Shown::Rules, "small-windows/threshold", Edit::Number(321))]
#[case::one_rule(
    Shown::Rules,
    "rules.floating-1.enabled#0/controls/enabled",
    Edit::Toggle(false)
)]
#[case::follow_a_moved_window(
    Shown::Areas,
    "row:workspaces.follow-thrown/control",
    Edit::Toggle(true)
)]
#[case::back_and_forth(
    Shown::Areas,
    "row:workspaces.auto-back-and-forth/control",
    Edit::Toggle(true)
)]
#[case::layout_of_an_area(Shown::Areas, "card:1/layout", Edit::Choice(1))]
#[case::shortcut(
    Shown::Shortcuts,
    "row:focus-main/controls/recorder",
    Edit::Text("<Control><Alt>F9".to_owned())
)]
#[case::base_combination(Shown::Shortcuts, "group:3/keys/key:control", Edit::Toggle(true))]
#[case::debug_information(Shown::About, "control:debug.show-info", Edit::Toggle(true))]
fn a_value_that_is_not_saved_stays_until_it_is_settled(
    #[case] shown: Shown,
    #[case] end: &str,
    #[case] input: Edit,
) {
    let mut page = Bench::open(shown, model());
    let before = page.control(end);
    let change = page.ask(end, input.clone());
    let mut saved = model();
    capture::keep(&mut saved, &change);
    let wanted = drawn(shown, saved.clone(), end);
    assert_ne!(wanted, before, "the input gives another value");

    page.answer(&change, &not_saved());
    assert_eq!(page.control(end), wanted, "the value given stays");
    page.page.session_changed();
    assert_eq!(
        page.control(end),
        wanted,
        "a reading of the same file keeps it"
    );
    page.answer(&change, &not_saved());
    assert_eq!(page.control(end), wanted, "a failed retry keeps it");

    let refused = Err(ChangeFailure::Rejected("no".to_owned()));
    page.answer(&change, &refused);
    assert_eq!(page.control(end), before, "a refused retry ends it");

    let change = page.ask(end, input.clone());
    page.answer(&change, &not_saved());
    page.answer(&change, &Ok(()));
    assert_eq!(page.control(end), wanted, "a retry that succeeds saves it");
    page.change_elsewhere(|held| *held = model());
    assert_eq!(page.control(end), before, "nothing is kept after it");

    let change = page.ask(end, input);
    page.answer(&change, &not_saved());
    page.change_elsewhere(|held| *held = saved.clone());
    page.change_elsewhere(|held| *held = model());
    assert_eq!(page.control(end), before, "a change elsewhere ends it");
}

/// A change names a rule by its place, so an unsaved switch never lands on the rule that takes it.
#[test]
fn an_unsaved_switch_of_a_rule_does_not_move_to_another_rule() {
    let mut page = Bench::open(Shown::Rules, model());
    let first = "rules.floating-0.enabled#0/controls/enabled";
    let change = page.ask(first, Edit::Toggle(false));
    page.answer(&change, &not_saved());

    page.change_elsewhere(|held| {
        held.floating.applications.remove(0);
    });

    let mut left = model();
    left.floating.applications.remove(0);
    assert_eq!(page.control(first), drawn(Shown::Rules, left, first));
}

#[test]
fn a_rule_that_could_not_be_removed_stays_in_the_list() {
    let mut page = Bench::open(Shown::Rules, model());
    let list = page.control("exceptions/list");

    let change = page.ask("rules.floating-0.enabled#0/controls/remove", Edit::Press);
    page.answer(&change, &not_saved());

    assert_eq!(page.control("exceptions/list"), list);
}
