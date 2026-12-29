// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

/// A click picker that answers with `outcome` (cancelled when none is set) and counts cancels.
pub(crate) struct MockPicker {
    pub(crate) outcome: RefCell<Option<ClickPickOutcome>>,
    pub(crate) cancels: Cell<u32>,
}

impl MockPicker {
    pub(crate) fn answering(outcome: ClickPickOutcome) -> Rc<Self> {
        Rc::new(Self {
            outcome: RefCell::new(Some(outcome)),
            cancels: Cell::new(0),
        })
    }
}

impl WindowPicker for MockPicker {
    fn begin(
        &self,
        done: Box<dyn FnOnce(ClickPickOutcome)>,
    ) -> Result<(), tessera_ui::PickStartError> {
        let outcome = self
            .outcome
            .borrow_mut()
            .take()
            .unwrap_or(ClickPickOutcome::Cancelled);
        done(outcome);
        Ok(())
    }

    fn cancel(&self) {
        self.cancels.set(self.cancels.get() + 1);
    }
}

/// The scene the gallery must draw for `layout`, built straight from the engine.
pub(crate) fn expected_svg(layout: LayoutId, model: &PreferencesModel, margins: Insets) -> String {
    let options = LayoutOptions {
        main_pane_count: model.main_pane_count as usize,
        main_pane_ratio: f64::from(model.main_pane_ratio_percent) / 100.0,
        margins,
    };
    let scene = build_scene(layout, &options).expect("every listed layout builds a scene");
    let plan = tessera_ui::preview::scene_plan_settled(
        &scene,
        &model.drawn,
        scene.area.width().into(),
        scene.area.height().into(),
    )
    .unwrap();
    plan.artwork(&model.drawn.light.preview).into_svg()
}

pub(crate) fn spacing_svg(edit: impl FnOnce(&mut PreferencesModel)) -> String {
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    edit(&mut model);
    LayoutsGallery::new(&model, &localizer).render_spacing_preview()
}

/// A rules state over `model` whose session records every change and refuses it while
/// `refusal` holds a reason.
pub(crate) fn recording_rules_over(
    model: PreferencesModel,
    localizer: Rc<Localizer>,
    open_windows: Rc<dyn Fn() -> OpenWindows>,
    click_picker: Option<Rc<dyn WindowPicker>>,
) -> (RulesRig, Sent, Refusal) {
    let sent = Sent::default();
    let refusal = Refusal::default();
    let (sink, gate) = (Rc::clone(&sent), Rc::clone(&refusal));
    let on_change = move |change: PreferencesChange| {
        if let Some(reason) = gate.borrow().clone() {
            return Err(ChangeFailure::Rejected(reason));
        }
        sink.borrow_mut().push(change);
        Ok::<(), ChangeFailure>(())
    };
    let rules = RulesState::new(model, localizer, open_windows, click_picker);
    let rules = RulesRig::new(rules, on_change);
    (rules, sent, refusal)
}

/// Why the session refuses changes right now, if it does.
pub(crate) type Refusal = Rc<RefCell<Option<String>>>;

pub(crate) fn apps(rules: &RulesState) -> Vec<String> {
    rules.rows().into_iter().map(|row| row.app).collect()
}

pub(crate) fn no_windows() -> Rc<dyn Fn() -> OpenWindows> {
    Rc::new(|| OpenWindows::Unsupported)
}

pub(crate) fn firefox() -> OpenWindowRow {
    OpenWindowRow {
        identity: tessera_core::model::ApplicationIdentity::from_wm_class("org.mozilla.firefox"),
        app_name: None,
        size: None,
        app: "org.mozilla.firefox".to_owned(),
        instance: "navigator".to_owned(),
        title: Some("Mozilla Firefox".to_owned()),
        placement: None,
        workspace: None,
    }
}

pub(crate) fn terminal() -> OpenWindowRow {
    OpenWindowRow {
        identity: tessera_core::model::ApplicationIdentity::from_wm_class("org.gnome.Terminal"),
        app_name: None,
        size: None,
        app: "org.gnome.Terminal".to_owned(),
        instance: String::new(),
        title: None,
        placement: None,
        workspace: None,
    }
}

/// The changes a session that accepts everything was asked to save, in order.
pub(crate) type Sent = Rc<RefCell<Vec<PreferencesChange>>>;

/// A rules state over an empty model whose session accepts every change and records it.
pub(crate) fn accepting_rules() -> (RulesRig, Sent) {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let model = PreferencesModel::new(&localizer);
    let sent = Sent::default();
    let sink = Rc::clone(&sent);
    let on_change = move |change: PreferencesChange| {
        sink.borrow_mut().push(change);
        Ok::<(), ChangeFailure>(())
    };
    let rules = RulesState::new(model, localizer, Rc::new(|| OpenWindows::Unsupported), None);
    let rules = RulesRig::new(rules, on_change);
    (rules, sent)
}

pub(crate) fn verdict_rules(edit: impl FnOnce(&mut PreferencesModel)) -> (RulesRig, Rc<Localizer>) {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let mut model = PreferencesModel::new(&localizer);
    edit(&mut model);
    let (rules, _sent, _refusal) =
        recording_rules_over(model, Rc::clone(&localizer), no_windows(), None);
    (rules, localizer)
}
