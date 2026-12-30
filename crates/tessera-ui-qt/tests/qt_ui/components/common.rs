// SPDX-License-Identifier: GPL-3.0-or-later
use crate::support;
use crate::support::fixtures::{
    OpenWindow, Probe, QmlProbe, ScriptedPicker, Sent, State, diagnostic_summary,
};
use std::cell::RefCell;
use std::rc::Rc;
use tessera_settings::FloatingBundle;
use tessera_ui::ChangeFailure;
use tessera_ui::preferences::{
    DiagnosticRow, DiagnosticSummary, OpenWindowRow, OpenWindows, PreferencesChange,
    PreferencesModel, RulesState,
};
use tessera_ui::view_model::UiModel;
use tessera_ui_qt::platform::bridge;
use tessera_ui_qt::platform::shim::Root;
use tessera_ui_qt::preferences::window::Services;
pub(super) fn assert_spacing_pixels(open: &OpenWindow) {
    use tessera_ui::preferences::pages::previews::{spacing_of, spacing_preview};
    use tessera_ui::preview::artwork::Playback;
    use tessera_ui::toolkit::id::{NodeId, Surface};
    let image = "appearance-spacing-artwork";
    assert!(support::until(|| open
        .root
        .text_of(image, "settled")
        .as_deref()
        == Some("true")));
    assert!(support::until(|| open
        .root
        .text_of(image, "status")
        .as_deref()
        == Some("Ready")));
    let drawn = open.app().drawn();
    let dark = open.text(image, "schemeDark") == "true";
    let node = spacing_preview(
        &NodeId::root(Surface::Preferences),
        spacing_of(&UiModel::for_locale("en").preferences),
        &drawn,
    );
    let frame = node.preview.unwrap();
    let (w, h) = tessera_ui::preview::extent(&frame, &drawn);
    let width = open.number(image, "width").round() as u32;
    let height = open.number(image, "height").round() as u32;
    let expected = frame
        .artwork(&drawn, dark, false, w, h, Playback::Still)
        .unwrap()
        .raster(width, height)
        .unwrap();
    let plan = tessera_ui::preferences::pages::previews::picture_plan_settled(&frame, &drawn, w, h)
        .expect("spacing plan");
    assert_eq!(
        plan.windows.len(),
        3,
        "the spacing picture contains three windows"
    );
    let uniform = |x: usize, y: usize| {
        if x == 0 || y == 0 || x + 1 >= expected.width || y + 1 >= expected.height {
            return false;
        }
        let pixel = |x: usize, y: usize| &expected.rgba[(y * expected.width + x) * 4..][..4];
        let center = pixel(x, y);
        (y - 1..=y + 1).all(|yy| {
            (x - 1..=x + 1).all(|xx| (0..4).all(|i| pixel(xx, yy)[i].abs_diff(center[i]) <= 8))
        })
    };
    let mut positions = Vec::new();
    for window in &plan.windows {
        let rect = window.body.rect;
        let x = |v: f64| ((plan.fit.left + v * plan.fit.scale) / w * f64::from(width)) as usize;
        let y = |v: f64| ((plan.fit.top + v * plan.fit.scale) / h * f64::from(height)) as usize;
        let target = (x(rect.x + rect.width * 0.5), y(rect.y + rect.height * 0.5));
        let (px, py) = (y(rect.y)..y(rect.y + rect.height))
            .flat_map(|py| (x(rect.x)..x(rect.x + rect.width)).map(move |px| (px, py)))
            .filter(|&(px, py)| {
                uniform(px, py) && expected.rgba[(py * expected.width + px) * 4 + 3] > 240
            })
            .min_by_key(|&(px, py)| px.abs_diff(target.0).pow(2) + py.abs_diff(target.1).pow(2))
            .expect("uniform window interior");
        positions.push((px as f64 / f64::from(width), py as f64 / f64::from(height)));
    }
    let gap = (1..100)
        .flat_map(|y| (1..100).map(move |x| (f64::from(x) / 100.0, f64::from(y) / 100.0)))
        .find(|&(x, y)| {
            uniform(
                (x * f64::from(width)) as usize,
                (y * f64::from(height)) as usize,
            ) && plan.windows.iter().all(|window| {
                let rect = window.body.rect;
                let (px, py) = (x * w, y * h);
                let left = plan.fit.left + rect.x * plan.fit.scale;
                let top = plan.fit.top + rect.y * plan.fit.scale;
                px < left - 2.0
                    || px > left + rect.width * plan.fit.scale + 2.0
                    || py < top - 2.0
                    || py > top + rect.height * plan.fit.scale + 2.0
            })
        })
        .expect("a gap between or around windows");
    positions.push(gap);
    for &(x, y) in &positions {
        let px = (x * f64::from(width)) as usize;
        let py = (y * f64::from(height)) as usize;
        let rgba = &expected.rgba[(py * expected.width + px) * 4..][..4];
        let alpha = u16::from(rgba[3]);
        let want = [
            rgba[3],
            (u16::from(rgba[0]) * alpha / 255) as u8,
            (u16::from(rgba[1]) * alpha / 255) as u8,
            (u16::from(rgba[2]) * alpha / 255) as u8,
        ];
        let got = open
            .root
            .item_pixel(image, px as f64, py as f64)
            .expect("spacing artwork paints");
        assert!(
            (0..4).all(|i| got[i].abs_diff(want[i]) <= 12),
            "({px}, {py}): {got:?} != {want:?}"
        );
    }
}

/// An open window of `app`, not placed on any area.
pub(super) fn opening(app: &str, instance: &str, title: Option<&str>) -> OpenWindowRow {
    OpenWindowRow {
        identity: tessera_core::model::ApplicationIdentity::from_wm_class(app),
        app_name: None,
        size: None,
        app: app.to_owned(),
        instance: instance.to_owned(),
        title: title.map(str::to_owned),
        placement: None,
        workspace: None,
    }
}

/// What the session behind the rules page holds and offers.
pub(super) struct Session {
    pub(super) apps: &'static [&'static str],
    pub(super) refuse: Option<&'static str>,
    /// How many changes the session accepts before it refuses.
    pub(super) accept: usize,
    /// How many changes the session refuses at most, counted from the first.
    pub(super) until: usize,
    /// The language of the window.
    pub(super) locale: &'static str,
    pub(super) windows: OpenWindows,
    pub(super) picker: Option<Rc<ScriptedPicker>>,
    /// The saved title pattern of the first rule, when it has one.
    pub(super) title: Option<String>,
    /// The workspace rules the session holds, application and area.
    pub(super) assignments: &'static [(&'static str, u32)],
    /// The window titles of the first workspace rule: it has one row for each.
    pub(super) area_titles: &'static [&'static str],
    /// Whether the session cannot open windows on an area.
    pub(super) no_areas: bool,
}

impl Session {
    /// A session whose configuration floats the applications `apps`, lists no open window
    /// and cannot pick by click.
    pub(super) fn with(apps: &'static [&'static str]) -> Self {
        Self {
            apps,
            refuse: None,
            accept: 0,
            until: usize::MAX,
            locale: "en",
            windows: OpenWindows::Unsupported,
            picker: None,
            title: None,
            assignments: &[],
            area_titles: &[],
            no_areas: false,
        }
    }

    /// The first rule saves the title pattern `pattern`.
    pub(super) fn titled(mut self, pattern: &str) -> Self {
        self.title = Some(pattern.to_owned());
        self
    }

    /// The session also holds the workspace rules `rules`: application and area.
    pub(super) fn assigned(mut self, rules: &'static [(&'static str, u32)]) -> Self {
        self.assignments = rules;
        self
    }

    /// The first workspace rule names the window titles `titles`.
    pub(super) fn first_area_titles(mut self, titles: &'static [&'static str]) -> Self {
        self.area_titles = titles;
        self
    }

    /// The session cannot open windows on an area.
    pub(super) fn without_areas(mut self) -> Self {
        self.no_areas = true;
        self
    }

    pub(super) fn refusing(mut self, reason: &'static str) -> Self {
        self.refuse = Some(reason);
        self
    }

    pub(super) fn locale(mut self, locale: &'static str) -> Self {
        self.locale = locale;
        self
    }

    /// The session accepts `changes` changes, then refuses the rest.
    pub(super) fn refusing_after(mut self, changes: usize, reason: &'static str) -> Self {
        self.accept = changes;
        self.refuse = Some(reason);
        self
    }

    /// The session refuses the first `changes` changes, then accepts the rest.
    pub(super) fn refusing_first(mut self, changes: usize, reason: &'static str) -> Self {
        self.refuse = Some(reason);
        self.until = changes;
        self
    }

    pub(super) fn windows(mut self, windows: OpenWindows) -> Self {
        self.windows = windows;
        self
    }

    pub(super) fn picker(mut self, picker: &Rc<ScriptedPicker>) -> Self {
        self.picker = Some(Rc::clone(picker));
        self
    }

    /// Opens the page as the runtime opens a window: state first, then the QML file, in a window
    /// that floats notices like the preferences window (`tests/qml/RulesToast.qml`). The editor
    /// is a dialog and "Rule removed." with its Undo is a toast, and a popup needs a window to
    /// open in. The probe file is only read while the page loads.
    pub(super) fn open(self) -> Rules {
        let probe = QmlProbe::write_file(
            "RulesToast.qml",
            include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/tests/qml/RulesToast.qml"
            )),
        );
        self.open_at(&probe.url)
    }

    /// Opens the QML file at `url`, which is the rules page or wraps it.
    pub(super) fn open_at(self, url: &str) -> Rules {
        let refuse = self.refuse;
        let accept = self.accept;
        let windows = self.windows;
        let title = self.title;
        let assignments = self.assignments;
        let area_titles = self.area_titles;
        let no_areas = self.no_areas;
        let until = self.until;
        let mut model = UiModel::for_locale(self.locale).preferences;
        model.floating.applications = self
            .apps
            .iter()
            .map(|app| FloatingBundle {
                bundle_id: (*app).to_owned(),
                window_titles: title.iter().cloned().collect(),
                enabled: true,
                open_in_main: false,
                sticky: false,
                open_fullscreen: false,
                float_placement: None,
            })
            .collect();
        model.workspace_assignment_rows = assignments
            .iter()
            .enumerate()
            .map(
                |(index, (app, area))| tessera_ui::preferences::WorkspaceAssignmentRow {
                    id: (*app).to_owned(),
                    window_titles: if index == 0 {
                        area_titles
                            .iter()
                            .map(|title| (*title).to_owned())
                            .collect()
                    } else {
                        Vec::new()
                    },
                    destination: tessera_core::rules::RuleDestination::named(
                        tessera_core::model::WorkspaceId::new(*area),
                    ),
                    enabled: true,
                },
            )
            .collect();
        if no_areas {
            model.general.workspace_assignments_unsupported = Some("no areas".to_owned());
        }
        let window = OpenWindow::builder()
            .locale(self.locale)
            .model(model)
            .windows(windows)
            .follow(|model, change| {
                // What the session does with an accepted move: the workspace rules change places.
                if let PreferencesChange::MoveWorkspaceAssignment { index, to } = change
                    && *index < model.workspace_assignment_rows.len()
                    && *to < model.workspace_assignment_rows.len()
                {
                    let row = model.workspace_assignment_rows.remove(*index);
                    model.workspace_assignment_rows.insert(*to, row);
                }
            })
            .judge(move |_, seen| match refuse {
                Some(reason) if (accept..until).contains(&seen) => {
                    Err(ChangeFailure::Rejected(reason.to_owned()))
                }
                _ => Ok(()),
            })
            .picker_opt(self.picker.as_ref())
            .open_at(url);
        Rules {
            state: window.state,
            root: window.root,
            sent: window.sent,
            held: window.held,
        }
    }
}

/// The rules page loaded on its own: the state, the root and what its edits sent.
pub(super) struct Rules {
    pub(super) state: Rc<State>,
    pub(super) root: Root,
    pub(super) sent: Sent,
    /// The model the session holds: a test that replaces it and announces a refresh does what
    /// the runtime does when the application's rules change elsewhere.
    pub(super) held: Rc<RefCell<PreferencesModel>>,
}

impl Probe for Rules {
    fn root(&self) -> &Root {
        &self.root
    }
}

impl Rules {
    pub(super) fn visible(&self, object: &str) -> bool {
        self.text(object, "visible") == "true"
    }

    pub(super) fn exists(&self, object: &str) -> bool {
        self.root.type_of(object).is_some()
    }

    pub(super) fn click(&self, object: &str) {
        assert!(
            self.root.emit(object, "clicked"),
            "{object} cannot be clicked"
        );
        support::settle();
    }

    pub(super) fn set(&self, object: &str, property: &str, value: &str) {
        assert!(
            self.root.set_text(object, property, value),
            "{object}.{property} cannot be set"
        );
        support::settle();
    }

    /// Chooses the `index`th open window in the editor's window box.
    pub(super) fn pick_window(&self, index: i32) {
        assert!(
            self.root.emit_int("rules-window-pick", "activated", index),
            "the window box cannot be activated"
        );
        support::settle();
    }

    /// The tree the page draws, as the controller hands it to QML.
    pub(super) fn data(&self) -> serde_json::Value {
        serde_json::from_str(&self.text("rules-controller", "data")).expect("the page data")
    }

    /// The node of the page tree whose id ends with `suffix`, `None` when the tree has none.
    pub(super) fn node(&self, suffix: &str) -> Option<serde_json::Value> {
        fn walk(node: &serde_json::Value, suffix: &str) -> Option<serde_json::Value> {
            if node["id"].as_str().is_some_and(|id| id.ends_with(suffix)) {
                return Some(node.clone());
            }
            node["children"]
                .as_array()?
                .iter()
                .find_map(|child| walk(child, suffix))
        }
        let data = self.data();
        walk(&data["tree"], suffix).or_else(|| walk(&data["dialog"], suffix))
    }

    /// The verdict's glyph is the picture of its node, in the brand ink the core declares for
    /// it, and not the colour of the box.
    pub(super) fn assert_verdict_glyph(&self) {
        let key = self.painted_symbol("rules-verdict-glyph");
        let node = self
            .node("/test/verdict/glyph")
            .expect("the verdict glyph node");
        assert_eq!(node["symbolArt"]["key"].as_u64(), Some(key));
        let dark = self.text("rules-verdict-glyph", "dark") == "true";
        let brand = tessera_ui::brand::brand(dark).brand;
        let art = self.symbol("rules-verdict-glyph", "source").1;
        assert!(
            art.rgba
                .as_chunks::<4>()
                .0
                .contains(&[brand.0, brand.1, brand.2, 255]),
            "the glyph is not painted in the brand ink"
        );
        assert_ne!(
            self.text("rules-verdict-fill", "color").to_lowercase(),
            brand.hex().to_lowercase()
        );
    }

    /// The text of the node ending `suffix`, as the peer realized it.
    pub(super) fn node_text(&self, suffix: &str) -> String {
        let node = self
            .node(suffix)
            .unwrap_or_else(|| panic!("no node {suffix}"));
        plain(node["text"].as_str().unwrap_or_default())
    }

    /// The texts of the options of the pop-up node ending `suffix`, and the one chosen.
    pub(super) fn options(&self, suffix: &str) -> (Vec<String>, Option<u64>) {
        let node = self
            .node(suffix)
            .unwrap_or_else(|| panic!("no node {suffix}"));
        let texts = node["options"]
            .as_array()
            .unwrap()
            .iter()
            .map(|option| plain(option["text"].as_str().unwrap()))
            .collect();
        (texts, node["selected"].as_u64())
    }

    /// The rule rows of the page, in the order the lists show them: (list, row key).
    pub(super) fn rule_rows(&self) -> Vec<(String, String)> {
        let mut rows = Vec::new();
        for list in ["areas", "exceptions"] {
            let Some(node) = self.node(&format!("/{list}")) else {
                continue;
            };
            for row in node["children"].as_array().unwrap() {
                if row["name"] == "list" {
                    for row in row["children"].as_array().unwrap() {
                        if row["name"] == "row" {
                            rows.push((list.to_owned(), row["key"].as_str().unwrap().to_owned()));
                        }
                    }
                }
            }
        }
        rows
    }

    /// A rules state over the session as the page has it now, the one the page draws.
    pub(super) fn rules(&self) -> RulesState {
        rules_state(&self.state)
    }

    pub(super) fn sent(&self) -> Vec<PreferencesChange> {
        self.sent.borrow().clone()
    }
}

/// A rules state over the session `state` reads: the same model and language the page draws.
pub(super) fn rules_state(state: &Rc<State>) -> RulesState {
    let (model, _) = state.areas_snapshot();
    RulesState::new(
        model,
        state.localizer(),
        Rc::clone(&state.services().open_windows),
        None,
    )
}

/// `text` without the Unicode isolation marks Fluent puts around placeables.
pub(super) fn plain(text: &str) -> String {
    text.chars()
        .filter(|c| !matches!(c, '\u{2068}' | '\u{2069}'))
        .collect()
}

/// A session with two windows of Firefox and one of the terminal.
pub(super) fn firefox_session(apps: &'static [&'static str]) -> Session {
    Session::with(apps).windows(OpenWindows::Listed(vec![
        opening("org.mozilla.firefox", "navigator", Some("Mozilla Firefox")),
        opening("org.mozilla.firefox", "navigator", Some("Docs - Firefox")),
        opening("org.gnome.Terminal", "", Some("Terminal")),
    ]))
}

/// A model whose floating rules are one per application of `apps`, in order.
pub(super) fn floating_model(apps: &[&str]) -> PreferencesModel {
    let mut model = UiModel::for_locale("en").preferences;
    model.floating.applications = apps
        .iter()
        .map(|app| FloatingBundle {
            bundle_id: (*app).to_owned(),
            window_titles: Vec::new(),
            enabled: true,
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        })
        .collect();
    model
}

/// The rules page on `model` and the open `windows`, and the services a new state is built on.
pub(super) fn rules_page_on(model: PreferencesModel, windows: OpenWindows) -> (Rules, Services) {
    let probe = QmlProbe::write_file(
        "RulesToast.qml",
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/qml/RulesToast.qml"
        )),
    );
    let window = OpenWindow::builder()
        .locale("en")
        .model(model)
        .windows(windows)
        .open_at(&probe.url);
    (
        Rules {
            state: window.state,
            root: window.root,
            sent: window.sent,
            held: window.held,
        },
        window.services,
    )
}

/// The gallery and the About page, which the engine loads on their own like the rules page.
pub(super) const GALLERY_URL: &str =
    "qrc:/qt/qml/app/tesseratiling/tessera/qml/LayoutGalleryPanel.qml";

pub(super) const ABOUT_URL: &str = "qrc:/qt/qml/app/tesseratiling/tessera/qml/AboutPanel.qml";

/// `Image.Ready`, as the status property reads back as text.
pub(super) const IMAGE_READY: &str = "Ready";

/// `QAccessible::Heading` (https://doc.qt.io/qt-6/qaccessible.html#Role-enum), the role a
/// reader announces as a heading.
pub(super) const ACCESSIBLE_HEADING: i32 = 0x414;

/// The SVG a preview `source` carries. Qt writes the URL back in its own spelling (it
/// leaves some characters decoded), so the SVG is compared, not the spelling.
pub(super) fn svg_of(source: &str) -> String {
    let body = source
        .strip_prefix("data:image/svg+xml;utf8,")
        .unwrap_or_else(|| panic!("not an svg data uri: {source}"));
    percent_encoding::percent_decode_str(body)
        .decode_utf8()
        .expect("utf-8")
        .into_owned()
}

/// A rich panel loaded on its own over a snapshot the test can change, as the application's
/// snapshot changes while the window is open.
pub(super) struct Panel {
    pub(super) state: Rc<State>,
    pub(super) root: Root,
    pub(super) snapshot: Rc<RefCell<PreferencesModel>>,
    pub(super) changes: Rc<RefCell<Vec<tessera_ui::preferences::PreferencesChange>>>,
}

impl Probe for Panel {
    fn root(&self) -> &Root {
        &self.root
    }
}

impl Panel {
    pub(super) fn visible(&self, object: &str) -> bool {
        self.text(object, "visible") == "true"
    }

    pub(super) fn exists(&self, object: &str) -> bool {
        self.root.type_of(object).is_some()
    }

    pub(super) fn click(&self, object: &str) {
        assert!(
            self.root.emit(object, "clicked"),
            "{object} cannot be clicked"
        );
        support::settle();
    }

    /// What the runtime does when the application's snapshot changed: announces a refresh.
    pub(super) fn refresh(&self) {
        bridge::announce(bridge::Announcement::Refresh);
        support::settle();
    }

    pub(super) fn change(&self, edit: impl FnOnce(&mut PreferencesModel)) {
        edit(&mut self.snapshot.borrow_mut());
    }
}

pub(super) fn open_panel(url: &str, model: PreferencesModel) -> Panel {
    let window = OpenWindow::builder()
        .model(model)
        // The application applies the changes of the Layouts page as it is asked for them.
        .follow(apply_layouts_change)
        .open_at(url);
    Panel {
        state: window.state,
        root: window.root,
        snapshot: window.held,
        changes: window.sent,
    }
}

/// A model whose second layout is the default and whose cycle holds two layouts, so the
/// gallery has entries with each mark and with none.
pub(super) fn gallery_model() -> PreferencesModel {
    let mut model = UiModel::for_locale("en").preferences;
    model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    let ids: Vec<_> = model.layouts.available().iter().map(|e| e.id).collect();
    model.selected_layout = ids[1];
    model.layouts.active_cycle = vec![ids[0], ids[1]];
    model.main_pane_count = 2;
    model.main_pane_ratio_percent = 70;
    model.general.window_margins = true;
    model.general.window_margin_size = 24;
    model
}

pub(super) fn a_summary(
    model: &PreferencesModel,
    windows: usize,
    warnings: Vec<DiagnosticRow>,
) -> DiagnosticSummary {
    DiagnosticSummary {
        config_warnings: warnings,
        ..diagnostic_summary(model, windows)
    }
}

pub(super) fn at(page: &Rules, object: &str, property: &str) -> f64 {
    page.text(object, property)
        .parse()
        .unwrap_or_else(|_| panic!("{object}.{property} is not a number"))
}

/// What the session does with an accepted change of the Layouts page.
pub(super) fn apply_layouts_change(model: &mut PreferencesModel, change: &PreferencesChange) {
    match change {
        PreferencesChange::SetArrangement(choice) => model.arrangement = *choice,
        PreferencesChange::SelectLayout(layout) => model.selected_layout = *layout,
        PreferencesChange::SetLayoutCycle(cycle) => model.layouts.active_cycle.clone_from(cycle),
        PreferencesChange::SetMainPaneCount(count) => model.main_pane_count = *count,
        PreferencesChange::SetMainPaneRatio(ratio) => model.main_pane_ratio_percent = *ratio,
        PreferencesChange::SetPerWorkspaceLayouts(on) => model.per_workspace_layouts = *on,
        _ => {}
    }
}

/// The appearance the platform theme publishes while a test reads it: the light one and the
/// dark one. Each holds the theme pinned, so the window follows it live.
#[derive(Clone, Copy, Debug)]
pub(super) enum Scheme {
    Light,
    Dark,
}

impl Scheme {
    pub(super) const BOTH: [Self; 2] = [Self::Light, Self::Dark];

    /// Holds the theme on this appearance for as long as the returned guard lives.
    pub(super) fn pin(self) -> crate::support::fixtures::PinnedScheme {
        crate::support::fixtures::PinnedScheme::new(matches!(self, Self::Dark))
    }
}
