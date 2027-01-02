// SPDX-License-Identifier: GPL-3.0-or-later
//! Rules, Areas and windows, Shortcuts and About keep a value the session could not write, until
//! its retry is answered or the setting changes elsewhere, and the window offers that retry for as
//! long. A list of rules stays as saved.

use std::cell::RefCell;
use std::rc::Rc;

use rstest::rstest;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_settings::FloatingBundle;
use tessera_ui::SectionId;
use tessera_ui::preferences::edit::{ControlId, Edit};
use tessera_ui::preferences::pages::about_state::AboutPageState;
use tessera_ui::preferences::pages::areas_state::AreasPageState;
use tessera_ui::preferences::pages::driver::{PageEffect, PreferencesPage};
use tessera_ui::preferences::pages::notices::state::NoticesState;
use tessera_ui::preferences::pages::page_set::PageSet;
use tessera_ui::preferences::pages::rules::RulesPageState;
use tessera_ui::preferences::pages::shortcuts::ShortcutsPageState;
use tessera_ui::preferences::window_controller::{WindowCommand, WindowController, WindowInput};
use tessera_ui::preferences::{
    ChangeFailure, OpenWindows, PreferencesChange, PreferencesModel, RulesState, SessionTerms,
    WindowSession, WorkspaceLayoutRow, capture,
};
use tessera_ui::toolkit::component::{NodeKind, NodeState, TreeNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::profile::Profile;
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
    page.change_elsewhere(|held| held.general.screen_padding.left = 17);
    assert_eq!(page.control(end), wanted, "another setting keeps the edit");
    page.answer(&change, &not_saved());
    assert_eq!(page.control(end), wanted, "a failed retry keeps it");

    let refused = Err(ChangeFailure::Rejected("no".to_owned()));
    page.answer(&change, &refused);
    assert_eq!(page.control(end), before, "a refused retry ends it");
    assert_eq!(page.held.borrow().general.screen_padding.left, 17);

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

struct Plain;

impl Profile for Plain {
    type Role = NodeKind;
    const FEW_OPTIONS: usize = usize::MAX;

    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }

    fn role(kind: NodeKind) -> NodeKind {
        kind
    }

    fn sidebar_role() -> NodeKind {
        NodeKind::Sidebar
    }
}

/// The whole window over a session whose file can be full.
struct Window {
    held: Rc<RefCell<PreferencesModel>>,
    window: WindowController,
    /// The answer the session gives, and the changes it was asked for.
    answer: Answer,
    keep_on_failure: bool,
    asked: Vec<PreferencesChange>,
}

const RULE: &str = "/controls/enabled";
const RETRY: &str = "banner:save-failed/action";

impl Window {
    fn open(model: PreferencesModel) -> Self {
        let held = Rc::new(RefCell::new(model));
        let read = Rc::clone(&held);
        let words = Rc::new(Localizer::with_locale("en"));
        let root = NodeId::root(Surface::Preferences).child("window");
        let content = root.child("content");
        let session = WindowSession::new(
            Rc::clone(&words),
            Rc::new(|_| Ok(())),
            Rc::new(move || read.borrow().clone()),
            NoticesState::new(root.clone(), content.clone(), true, false),
        );
        let window =
            WindowController::sharing(session.shared_notices(), SessionTerms::default(), words)
                .with_pages(Box::new(PageSet::<Plain>::new(session, root, content)));
        let mut opened = Self {
            held,
            window,
            answer: Ok(()),
            keep_on_failure: false,
            asked: Vec::new(),
        };
        opened.input(WindowInput::Open { page: None });
        opened.input(WindowInput::SectionPicked(SectionId::Rules));
        opened
    }

    /// Model a setting already in force while its write is pending.
    fn fail_write(&mut self) {
        self.answer = not_saved();
        self.keep_on_failure = true;
    }

    /// The window takes `input` and the session answers what follows.
    fn input(&mut self, input: WindowInput) {
        let mut commands = Vec::new();
        self.window.handle(input, &mut commands);
        for command in commands {
            if let WindowCommand::Submit(change) = command {
                self.asked.push(change.clone());
                if self.answer.is_ok() {
                    capture::keep(&mut self.held.borrow_mut(), &change);
                } else if self.keep_on_failure {
                    let mut model = self.held.borrow_mut();
                    capture::keep(&mut model, &change);
                    model.debug.last_write_failure = Some("disk full".into());
                }
                self.input(WindowInput::ChangeAnswered(change, self.answer.clone()));
            }
        }
    }

    fn nodes(&self, end: &str) -> Vec<TreeNode> {
        let page = self.window.finished_page().expect("a page");
        let ends = page
            .nodes()
            .filter(|node| node.id.to_string().ends_with(end));
        ends.cloned().collect()
    }

    /// The reader's `input` on the control number `place` of those whose id ends with `end`.
    fn edit(&mut self, end: &str, place: usize, input: Edit) {
        let node = self.nodes(end)[place].id.clone();
        self.input(WindowInput::Edit(node, input));
    }

    fn rules_on(&self) -> Vec<bool> {
        let on = |node: &TreeNode| node.state == NodeState::Checked(true);
        self.nodes(RULE).iter().map(on).collect()
    }

    fn offers_the_retry(&self) -> bool {
        !self.nodes(RETRY).is_empty()
    }
}

#[test]
fn the_band_asks_again_for_every_value_that_is_not_saved() {
    let mut window = Window::open(model());
    window.answer = not_saved();
    window.edit(RULE, 0, Edit::Toggle(false));
    window.edit("mode/option:float", 0, Edit::Toggle(true));
    window.answer = Ok(());
    window.edit(RULE, 1, Edit::Toggle(false));
    assert!(
        window.offers_the_retry(),
        "another rule was saved, not the first"
    );

    window.asked.clear();
    window.edit(RETRY, 0, Edit::Press);

    assert_eq!(window.asked.len(), 2, "{:?}", window.asked);
    assert!(!window.offers_the_retry());
    assert_eq!(window.rules_on(), [false, false]);
    let held = window.held.borrow();
    assert!(!held.floating.applications[0].enabled);
}

#[test]
fn a_change_of_a_rule_that_is_gone_is_not_asked_again() {
    let mut window = Window::open(model());
    window.answer = not_saved();
    window.edit(RULE, 0, Edit::Toggle(false));
    window.answer = Ok(());

    window.edit("/controls/remove", 0, Edit::Press);

    assert!(
        !window.offers_the_retry(),
        "the place names another rule now"
    );
    window.input(WindowInput::ModelChanged);
    assert_eq!(window.rules_on(), [true]);
}

#[test]
fn a_retry_saves_the_current_rules_without_replacing_them() {
    let mut window = Window::open(model());
    window.fail_write();
    window.edit("small-windows/switch", 0, Edit::Toggle(false));
    let later = rule("org.three");
    window.held.borrow_mut().floating.applications.push(later);
    window.answer = Ok(());
    window.input(WindowInput::ModelChanged);

    window.asked.clear();
    window.edit(RETRY, 0, Edit::Press);

    assert_eq!(window.asked, [PreferencesChange::SaveNow]);
    let held = window.held.borrow();
    assert!(!held.floating.float_small_windows);
    assert_eq!(held.floating.applications.len(), 3);
    assert!(!window.offers_the_retry());
}

#[test]
fn the_rows_of_one_rule_keep_one_value() {
    let mut two_titles = model();
    two_titles.floating.applications[0].window_titles = vec!["^A$".to_owned(), "^B$".to_owned()];
    let mut window = Window::open(two_titles);
    window.answer = not_saved();
    window.edit(RULE, 0, Edit::Toggle(false));
    assert_eq!(window.rules_on(), [false, false, true]);

    window.answer = Ok(());
    window.edit(RULE, 1, Edit::Toggle(true));
    window.input(WindowInput::ModelChanged);

    assert_eq!(window.rules_on(), [true; 3]);
    assert!(!window.offers_the_retry());
}

#[test]
fn a_page_the_reader_left_hears_that_its_value_was_refused() {
    let mut window = Window::open(model());
    window.answer = not_saved();
    window.edit(RULE, 0, Edit::Toggle(false));
    window.input(WindowInput::SectionPicked(SectionId::Session));
    window.answer = Err(ChangeFailure::Rejected("no".to_owned()));

    window.edit(RETRY, 0, Edit::Press);
    window.input(WindowInput::SectionPicked(SectionId::Rules));

    assert_eq!(window.rules_on(), [true, true]);
}

#[test]
fn a_window_that_opens_again_shows_and_offers_what_is_saved() {
    let mut window = Window::open(model());
    window.answer = not_saved();
    window.edit(RULE, 0, Edit::Toggle(false));

    window.input(WindowInput::Closed);
    window.input(WindowInput::Open { page: None });
    window.input(WindowInput::SectionPicked(SectionId::Rules));

    assert_eq!(window.rules_on(), [true, true]);
    assert!(!window.offers_the_retry());
}

#[test]
fn a_page_keeps_its_value_in_another_language() {
    let mut window = Window::open(model());
    window.answer = not_saved();
    window.edit(RULE, 0, Edit::Toggle(false));

    let german = Rc::new(Localizer::with_locale("de"));
    window.input(WindowInput::LanguageChanged(german));
    assert_eq!(window.rules_on(), [false, true], "the page shown");

    window.input(WindowInput::SectionPicked(SectionId::Session));
    let english = Rc::new(Localizer::with_locale("en"));
    window.input(WindowInput::LanguageChanged(english));
    window.input(WindowInput::SectionPicked(SectionId::Rules));
    assert_eq!(window.rules_on(), [false, true], "a page the reader left");
    assert!(window.offers_the_retry());
}

#[test]
fn a_retried_removal_does_not_move_the_next_retry_to_another_rule() {
    let mut three = model();
    three.floating.applications.push(rule("org.three"));
    let mut window = Window::open(three);
    window.answer = not_saved();
    window.edit("/controls/remove", 0, Edit::Press);
    window.edit(RULE, 1, Edit::Toggle(false));
    window.answer = Ok(());

    window.edit(RETRY, 0, Edit::Press);

    let held = window.held.borrow().floating.applications.clone();
    assert_eq!(held, [rule("org.two"), rule("org.three")]);
    assert!(!window.offers_the_retry());
}

/// The window on "Spacing", with one distance for each side of the screen.
fn on_the_sides() -> Window {
    let mut saved = model();
    saved.general.screen_padding = tessera_ui::preferences::Margins {
        top: 1,
        right: 2,
        bottom: 0,
        left: 0,
    };
    let mut window = Window::open(saved);
    window.input(WindowInput::SectionPicked(SectionId::Spacing));
    window
}

fn give_side(window: &mut Window, side: ControlId, value: u32) {
    let page = window.window.finished_page().expect("a page");
    let node = page
        .nodes()
        .find(|node| node.kind == NodeKind::Number && node.id.key("row") == Some(side.id()));
    let node = node.expect("the side").id.clone();
    window.input(WindowInput::Edit(node, Edit::Number(value)));
}

#[test]
fn every_padding_side_that_is_not_saved_is_in_the_retry() {
    let mut window = on_the_sides();
    window.fail_write();
    give_side(&mut window, ControlId::PaddingTop, 10);
    give_side(&mut window, ControlId::PaddingLeft, 5);
    give_side(&mut window, ControlId::PaddingRight, 3);
    window.answer = Ok(());

    window.edit(RETRY, 0, Edit::Press);

    let held = window.held.borrow().general.screen_padding;
    assert_eq!(
        (held.top, held.right, held.bottom, held.left),
        (10, 3, 0, 5)
    );
}

/// One distance for the whole screen, as the switch for the sides gives it.
fn give_one_distance(window: &mut Window) {
    let content = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content");
    let node = tessera_ui::preferences::pages::spacing::sides_id(&content);
    window.input(WindowInput::Edit(node, Edit::Toggle(false)));
}

#[rstest]
#[case::the_side_last(true, (10, 1, 1, 1))]
#[case::the_side_first(false, (1, 1, 1, 1))]
fn the_retry_saves_the_distances_in_the_order_they_were_given(
    #[case] side_last: bool,
    #[case] wanted: (u32, u32, u32, u32),
) {
    let mut window = on_the_sides();
    window.fail_write();
    if !side_last {
        give_side(&mut window, ControlId::PaddingLeft, 10);
    }
    give_one_distance(&mut window);
    if side_last {
        give_side(&mut window, ControlId::PaddingTop, 10);
    }
    window.answer = Ok(());

    window.edit(RETRY, 0, Edit::Press);

    let held = window.held.borrow().general.screen_padding;
    assert_eq!((held.top, held.right, held.bottom, held.left), wanted);
    assert!(!window.offers_the_retry());
}

#[test]
fn the_retry_saves_the_margins_and_the_size_given_after_them() {
    let mut window = on_the_sides();
    window.held.borrow_mut().general.window_margins = false;
    window.input(WindowInput::ModelChanged);
    window.fail_write();
    let switch = format!("row:{}/control", ControlId::OuterMargins.id());
    window.edit(&switch, 0, Edit::Toggle(true));
    give_side(&mut window, ControlId::TilingGap, 21);
    window.answer = Ok(());

    window.edit(RETRY, 0, Edit::Press);

    let general = &window.held.borrow().general;
    assert_eq!(
        (general.window_margins, general.window_margin_size),
        (true, 21)
    );
}

#[test]
fn a_retried_side_does_not_undo_a_side_the_session_changed_meanwhile() {
    let mut window = on_the_sides();
    window.fail_write();
    give_side(&mut window, ControlId::PaddingTop, 10);
    window.answer = Ok(());
    window.held.borrow_mut().general.screen_padding.left = 7;
    window.input(WindowInput::ModelChanged);
    assert!(window.offers_the_retry(), "the top side is not saved yet");

    window.edit(RETRY, 0, Edit::Press);

    let held = window.held.borrow().general.screen_padding;
    assert_eq!(
        (held.top, held.right, held.bottom, held.left),
        (10, 2, 0, 7)
    );
    assert!(!window.offers_the_retry());
}

#[rstest]
#[case::draft(false)]
#[case::held(true)]
fn a_side_the_session_changed_meanwhile_is_not_asked_again(#[case] held: bool) {
    let mut window = on_the_sides();
    window.answer = not_saved();
    window.keep_on_failure = held;
    give_side(&mut window, ControlId::PaddingTop, 10);
    window.answer = Ok(());
    window.held.borrow_mut().general.screen_padding.top = 4;

    window.input(WindowInput::ModelChanged);

    assert!(!window.offers_the_retry());
}

#[test]
fn a_value_taken_back_with_escape_is_not_asked_again() {
    let mut window = on_the_sides();
    window.answer = not_saved();
    give_side(&mut window, ControlId::PaddingTop, 10);
    assert!(window.offers_the_retry());

    window.input(WindowInput::Escape);

    assert!(!window.offers_the_retry(), "the page shows the file again");
}

#[test]
fn a_refused_text_leaves_the_other_side_in_the_retry() {
    let mut window = on_the_sides();
    window.fail_write();
    give_side(&mut window, ControlId::PaddingLeft, 5);
    window.keep_on_failure = false; // The next edit is a page draft.
    give_side(&mut window, ControlId::PaddingTop, 10);
    let asked = window.asked.len();
    let top = format!("row:{}/control", ControlId::PaddingTop.id());
    window.edit(&top, 0, Edit::Text("99999".to_owned()));
    assert_eq!(window.asked.len(), asked, "the box refuses the text");
    window.input(WindowInput::Escape);
    window.answer = Ok(());

    window.edit(RETRY, 0, Edit::Press);

    let held = window.held.borrow().general.screen_padding;
    assert_eq!((held.top, held.right, held.bottom, held.left), (1, 2, 0, 5));
    assert!(!window.offers_the_retry());
}

/// Each switch and number of a page, one at a time; a number also with a text its box refuses
/// typed over it before Escape.
#[rstest]
fn no_value_of_a_page_is_asked_again_after_escape(
    #[values(SectionId::Layouts, SectionId::Spacing, SectionId::Mouse)] section: SectionId,
    #[values(None, Some("99999"))] refused: Option<&str>,
) {
    let open = || {
        let mut window = Window::open(model());
        window.input(WindowInput::SectionPicked(section));
        window.answer = not_saved();
        window
    };
    let controls = open().nodes("");
    let mut taken_back = 0;
    for control in controls.iter().filter(|control| control.enabled) {
        let input = match &control.state {
            NodeState::Checked(on) => Edit::Toggle(!on),
            NodeState::Number(number) if number.value < number.high => {
                Edit::Number(number.value + 1)
            }
            _ => continue,
        };
        let mut window = open();
        window.input(WindowInput::Edit(control.id.clone(), input));
        if !window.offers_the_retry() {
            continue;
        }

        if let (Some(text), NodeState::Number(_)) = (refused, &control.state) {
            let text = Edit::Text(text.to_owned());
            window.input(WindowInput::Edit(control.id.clone(), text));
        }
        window.input(WindowInput::Escape);

        let id = control.id.to_string();
        assert_eq!(
            window.nodes(&id),
            std::slice::from_ref(control),
            "the page shows the file"
        );
        assert!(!window.offers_the_retry(), "{id}");
        taken_back += 1;
    }
    assert!(taken_back > 0, "the page has a value that can fail");
}

#[test]
fn a_side_taken_back_with_escape_leaves_the_other_side_in_the_retry() {
    let mut window = on_the_sides();
    window.fail_write();
    give_side(&mut window, ControlId::PaddingTop, 10);
    window.keep_on_failure = false; // The next edit is a page draft.
    give_side(&mut window, ControlId::PaddingLeft, 5);
    window.input(WindowInput::Escape);
    window.answer = Ok(());

    window.edit(RETRY, 0, Edit::Press);

    let held = window.held.borrow().general.screen_padding;
    assert_eq!(
        (held.top, held.right, held.bottom, held.left),
        (10, 2, 0, 0)
    );
    assert!(!window.offers_the_retry());
}

#[test]
fn one_distance_taken_back_with_its_switch_is_not_asked_again() {
    let mut window = on_the_sides();
    window.answer = not_saved();
    give_one_distance(&mut window);
    assert!(window.offers_the_retry());

    let content = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content");
    let node = tessera_ui::preferences::pages::spacing::sides_id(&content);
    window.input(WindowInput::Edit(node, Edit::Toggle(true)));

    assert!(!window.offers_the_retry());
}

#[test]
fn a_size_is_not_asked_again_once_the_margins_are_off() {
    let mut window = on_the_sides();
    window.held.borrow_mut().general.window_margins = true;
    window.input(WindowInput::ModelChanged);
    window.answer = not_saved();
    give_side(&mut window, ControlId::TilingGap, 21);
    assert!(window.offers_the_retry());
    window.answer = Ok(());
    window.held.borrow_mut().general.window_margins = false;

    window.input(WindowInput::ModelChanged);

    assert!(!window.offers_the_retry(), "a size turns the margins on");
}

#[test]
fn the_retry_of_an_undo_that_is_not_saved_undoes_its_step() {
    let mut window = Window::open(model());
    window.edit(RULE, 0, Edit::Toggle(false));
    window.answer = not_saved();
    window.edit("mode/option:float", 0, Edit::Toggle(true));
    window.input(WindowInput::Undo);
    window.answer = Ok(());

    window.edit(RETRY, 0, Edit::Press);

    assert_eq!(window.rules_on(), [true, true]);
    assert!(!window.offers_the_retry());
    window.input(WindowInput::Undo);
    assert_eq!(window.rules_on(), [true, true], "the step is used up");
}

#[test]
fn an_answer_after_the_window_closed_is_not_offered_in_the_next_one() {
    let mut window = Window::open(model());
    let node = window.nodes(RULE)[0].id.clone();
    let mut commands = Vec::new();
    let edit = WindowInput::Edit(node, Edit::Toggle(false));
    window.window.handle(edit, &mut commands);
    let sent = commands.into_iter().find_map(|command| match command {
        WindowCommand::Submit(change) => Some(change),
        _ => None,
    });

    window.input(WindowInput::Closed);
    window.input(WindowInput::ChangeAnswered(
        sent.expect("a change"),
        not_saved(),
    ));
    window.input(WindowInput::Open { page: None });
    window.input(WindowInput::SectionPicked(SectionId::Rules));

    assert!(!window.offers_the_retry());
    assert_eq!(window.rules_on(), [true, true]);
}

#[test]
fn layout_suggestion_follows_the_monitor_without_disturbing_the_edit() {
    use tessera_core::layout::OutputClass;
    use tessera_ui::preferences::LayoutSuggestionRow;

    let mut window = Window::open(model());
    window.input(WindowInput::SectionPicked(SectionId::Layouts));
    let band = "banner:layout-suggestion";
    assert!(window.nodes(band).is_empty());
    let width = window
        .nodes("")
        .into_iter()
        .find(|node| {
            node.kind == NodeKind::Number && node.id.key("row") == Some("layouts.min-width")
        })
        .expect("minimum width")
        .id;
    window.input(WindowInput::Focused(width.clone()));
    window.input(WindowInput::Edit(width.clone(), Edit::Text("zz".into())));

    for output in ["DP-1", "DP-2"] {
        window.held.borrow_mut().layout_suggestions = vec![LayoutSuggestionRow {
            output: output.into(),
            name: output.into(),
            class: OutputClass::Portrait,
            width_mm: 340,
            measured: true,
            layout: Some(LayoutId::Row),
        }];
        window.input(WindowInput::ModelChanged);
        assert_eq!(window.nodes(band).len(), 1);
        let lines = window.nodes("banner:layout-suggestion/text/line:0");
        assert!(
            lines[0]
                .text
                .as_ref()
                .unwrap()
                .resolve(&Localizer::with_locale("en"))
                .contains(output)
        );
        assert_eq!(window.window.carried().focus.as_ref(), Some(&width));
        let page = window.window.finished_page().unwrap();
        let NodeState::Number(number) = &page.get(&width).unwrap().state else {
            panic!("minimum width is a number");
        };
        assert_eq!(number.draft.as_deref(), Some("zz"));
    }
    let pending = window.held.borrow().clone();
    window.held.borrow_mut().layout_suggestions.clear();
    window.input(WindowInput::ModelChanged);
    assert!(window.nodes(band).is_empty());

    let mut fresh = Window::open(pending);
    fresh.input(WindowInput::SectionPicked(SectionId::Layouts));
    assert_eq!(fresh.nodes(band).len(), 1);
}
