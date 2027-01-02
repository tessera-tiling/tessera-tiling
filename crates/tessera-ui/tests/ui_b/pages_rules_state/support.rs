// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

/// Every change the session was asked for, in order.
pub(crate) type Asked = Rc<RefCell<Vec<PreferencesChange>>>;

pub(crate) fn window() -> NodeId {
    NodeId::root(Surface::Preferences).child("window")
}

pub(crate) fn content() -> NodeId {
    window().child("content")
}

pub(crate) fn dialog_id() -> NodeId {
    rule_editor::dialog_id(&window())
}

pub(crate) fn page() -> NodeId {
    rules::page_id(&content())
}

pub(crate) fn firefox() -> OpenWindowRow {
    OpenWindowRow {
        identity: tessera_core::model::ApplicationIdentity::from_wm_class("org.mozilla.firefox"),
        app: "org.mozilla.firefox".to_owned(),
        app_name: Some("Firefox".to_owned()),
        instance: "navigator".to_owned(),
        title: Some("Mozilla Firefox".to_owned()),
        size: None,
        placement: None,
        workspace: None,
    }
}

pub(crate) fn terminal() -> OpenWindowRow {
    OpenWindowRow {
        identity: tessera_core::model::ApplicationIdentity::from_wm_class("org.gnome.Terminal"),
        app: "org.gnome.Terminal".to_owned(),
        app_name: Some("Terminal".to_owned()),
        title: Some("zsh".to_owned()),
        ..firefox()
    }
}

/// A picker the tests drive by hand: the outcome arrives through `pick_ended`.
#[derive(Default)]
pub(crate) struct Picker {
    pub(crate) cancelled: Cell<bool>,
    pub(crate) refuse: Cell<bool>,
}

impl WindowPicker for Picker {
    fn begin(&self, _done: Box<dyn FnOnce(ClickPickOutcome)>) -> Result<(), PickStartError> {
        if self.refuse.get() {
            return Err(PickStartError::Unsupported);
        }
        Ok(())
    }

    fn cancel(&self) {
        self.cancelled.set(true);
    }
}

/// What a session of the rules page is built over.
pub(crate) struct Session {
    pub(crate) refusal: Option<&'static str>,
    pub(crate) windows: Vec<OpenWindowRow>,
    pub(crate) picker: Option<Rc<Picker>>,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            refusal: None,
            windows: vec![firefox(), terminal()],
            picker: None,
        }
    }
}

pub(crate) fn model() -> PreferencesModel {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.floating.is_blacklist = false;
    model.floating.applications = vec![
        FloatingBundle {
            bundle_id: "org.gnome.Calculator".to_owned(),
            window_titles: Vec::new(),
            enabled: true,
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        },
        FloatingBundle {
            bundle_id: "org.gimp.Gimp".to_owned(),
            window_titles: vec!["Inbox".to_owned(), "Notes".to_owned()],
            enabled: false,
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        },
    ];
    model.workspace_assignment_rows = ["org.mozilla.firefox", "org.slack.Slack"]
        .iter()
        .zip(0u32..)
        .map(|(id, workspace)| WorkspaceAssignmentRow {
            id: (*id).to_owned(),
            window_titles: Vec::new(),
            destination: tessera_core::rules::RuleDestination::named(
                tessera_core::model::WorkspaceId::new(workspace),
            ),
            enabled: true,
        })
        .collect();
    model.general.workspace_assignments_unsupported = None;
    model
}

impl Session {
    pub(crate) fn page(self) -> (Rig<RulesPageState>, Asked) {
        self.page_over(model())
    }

    pub(crate) fn page_over(self, model: PreferencesModel) -> (Rig<RulesPageState>, Asked) {
        let asked: Asked = Rc::default();
        let log = Rc::clone(&asked);
        let refusal = self.refusal;
        let windows = self.windows;
        let picker = self.picker.map(|picker| picker as Rc<dyn WindowPicker>);
        let state = RulesState::new(
            model.clone(),
            Rc::new(Localizer::with_locale("en")),
            Rc::new(move || OpenWindows::Listed(windows.clone())),
            picker,
        );
        let page = RulesPageState::new(window(), state, Box::new(move || model.clone()));
        let page = Rig::new(page, move |change| {
            log.borrow_mut().push(change);
            match refusal {
                Some(reason) => Err(ChangeFailure::Rejected(reason.to_owned())),
                None => Ok(()),
            }
        });
        (page, asked)
    }
}

pub(crate) fn page_state() -> (Rig<RulesPageState>, Asked) {
    Session::default().page()
}

pub(crate) fn node<'a>(tree: &'a Tree, id: &NodeId) -> &'a TreeNode {
    tree.get(id).unwrap_or_else(|| panic!("{id} is declared"))
}

pub(crate) fn missing(tree: &Tree, id: &NodeId) -> bool {
    tree.get(id).is_none()
}

pub(crate) fn dialog_node<'a>(state: &'a RulesPageState, id: &NodeId) -> &'a TreeNode {
    node(state.dialog().expect("the editor is open"), id)
}

/// The rows of the list `key` (`areas` or `exceptions`), in order.
pub(crate) fn rows(state: &RulesPageState, key: &'static str) -> Vec<NodeId> {
    node(state.tree(), &page().child(key).child("list"))
        .children
        .iter()
        .filter(|row| row.kind == NodeKind::ListRow)
        .map(|row| row.id.clone())
        .collect()
}

pub(crate) fn new_rule(state: &mut Rig<RulesPageState>) {
    state.on_event(&rules::new_id(&page()), Edit::Press);
}

pub(crate) fn type_app(state: &mut Rig<RulesPageState>, app: &str) {
    state.on_event(
        &dialog_id().child("when").child("app").child("entry"),
        Edit::Text(app.to_owned()),
    );
}

/// The request the effects ask the window for, if they ask for one.
pub(crate) fn request(effects: Vec<PageEffect>) -> Option<RulesRequest> {
    effects.into_iter().find_map(|effect| match effect {
        PageEffect::Rules(request) => Some(request),
        _ => None,
    })
}

/// The request the press asks the window for, if it asks for one.
pub(crate) fn press(state: &mut Rig<RulesPageState>, id: &NodeId) -> Option<RulesRequest> {
    request(state.on_event(id, Edit::Press))
}

pub(crate) fn save_id() -> NodeId {
    dialog_id().child("footer").child("save")
}

/// The sentence a row is named by, spelled out in small letters to look for a word in it.
pub(crate) fn card(state: &RulesPageState, id: &NodeId) -> String {
    format!("{:?}", node(state.tree(), id).accessible_name).to_lowercase()
}

/// Where the focus goes, which the tree must still offer.
pub(crate) fn focus_of(state: &RulesPageState) -> NodeId {
    let id = state
        .focus_return()
        .expect("the page names a control")
        .clone();
    assert!(state.tree().get(&id).is_some(), "{id} is in the tree");
    id
}

/// A page over a session the test changes on its own; `session_changed` reads it again.
pub(crate) fn live_page(
    start: PreferencesModel,
) -> (Rig<RulesPageState>, Rc<RefCell<PreferencesModel>>) {
    let session = Rc::new(RefCell::new(start.clone()));
    let held = Rc::clone(&session);
    let state = RulesState::new(
        start,
        Rc::new(Localizer::with_locale("en")),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
    );
    let page = RulesPageState::new(window(), state, Box::new(move || held.borrow().clone()));
    (Rig::new(page, |_| Ok(())), session)
}

/// What the session does on its own to its rules, with the words that say it.
pub(crate) type Change = (&'static str, fn(&mut PreferencesModel));

/// Opens the editor on the first rule of the list `key`.
pub(crate) fn edit_first(state: &mut Rig<RulesPageState>, key: &'static str) {
    let edit = rules::control_id(&rows(state, key)[0], "edit");
    press(state, &edit);
}

pub(crate) fn calculator() -> FloatingBundle {
    FloatingBundle {
        bundle_id: "org.gnome.Calculator".to_owned(),
        window_titles: Vec::new(),
        enabled: true,
        open_in_main: false,
        sticky: false,
        open_fullscreen: false,
        float_placement: None,
    }
}

/// The switch and the limit of the small-window rule, in the line the page gives them.
pub(crate) fn small_windows() -> (NodeId, NodeId) {
    rules::small_windows_controls(&content())
}

/// The rule fields a change of the small-window rule sends: `Some(limit)` when enabled and
/// `None` when disabled.
pub(crate) fn small_windows_rule(threshold: Option<u32>) -> PreferencesChange {
    let model = model();
    let small_window = threshold.map_or((false, model.floating.small_window_threshold), |limit| {
        (true, limit)
    });
    PreferencesChange::SetRules(tessera_ui::preferences::edit::floating_rule_fields(
        &model.floating,
        small_window,
    ))
}

pub(crate) fn model_floating_small_windows(on: bool) -> PreferencesModel {
    let mut model = model();
    model.floating.float_small_windows = on;
    model.floating.small_window_threshold = 420;
    model
}
