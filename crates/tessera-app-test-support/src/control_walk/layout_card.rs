// SPDX-License-Identifier: GPL-3.0-or-later
//! Native layout cards share a real settings session on a private two-monitor desk.

use super::{Bench, Desk, desk::Running};
use std::{cell::RefCell, rc::Rc};
use tessera_core::layout::LayoutId;
use tessera_ui::preferences::edit::{ControlId, Edit};
use tessera_ui::preferences::pages::layouts::{self, RATIO_PRESETS};
use tessera_ui::toolkit::component::NodeKind;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::{ArrangementChoice, Platform, PreferencesChange, PreferencesModel, SectionId};

struct Session {
    bench: Bench,
    desk: Running,
    names: CardNames,
}

/// The native accessibility labels, including the monitor-dependent Use action.
#[derive(Clone)]
pub struct CardNames {
    pub use_layout: String,
    pub move_layout: String,
    pub remove: String,
    pub size: String,
    pub count: String,
    pub sample: String,
    pub step: String,
}

/// The session lives as long as the native window's callbacks.
#[derive(Clone)]
pub struct LayoutCard(Rc<RefCell<Session>>);

impl LayoutCard {
    pub fn open(platform: Platform) -> Self {
        let mut desk = Desk::public(
            "layouts: [wide, tall, column]\nactive-layout: tall\nwindow-resize-step: 5.0\n",
            platform,
        );
        desk.arrangement = ArrangementChoice::IndependentPerOutput;
        let desk = desk.set_up();
        let mut bench = Bench::open(&desk, SectionId::Layouts);
        assert_eq!(bench.model().selected_layout, LayoutId::Tall);
        assert_eq!(
            bench.model().layout_output,
            Some(crate::harness::output_id(&bench.app.borrow(), "A").raw())
        );
        let names = check_controls(&mut bench);
        Self(Rc::new(RefCell::new(Session { bench, desk, names })))
    }

    pub fn model(&self) -> PreferencesModel {
        self.0.borrow().bench.model()
    }

    pub fn names(&self) -> CardNames {
        self.0.borrow().names.clone()
    }

    pub fn saved(&self) -> Vec<u8> {
        self.0.borrow().bench.saved()
    }

    /// Apply exactly the native request. Reopen the file independently after delayed writes.
    pub fn apply(&self, change: &PreferencesChange) -> PreferencesModel {
        let mut session = self.0.borrow_mut();
        let before = session.bench.saved();
        let frames = session.desk.frames();
        session.bench.pick_elsewhere(change.clone());
        assert_ne!(
            session.bench.saved(),
            before,
            "{change:?} did not write settings"
        );
        if let PreferencesChange::OnOutput { change, .. } = change
            && let PreferencesChange::SetMainPaneCount(_) = **change
        {
            assert_ne!(session.desk.frames(), frames, "{change:?} moved no window");
        }
        let live = session.bench.model();
        let saved = Bench::open(&session.desk, SectionId::Layouts).model();
        for model in [&live, &saved] {
            assert_eq!(model.layout_output, live.layout_output);
            match change {
                PreferencesChange::OnOutput { output, change }
                    if Some(*output) == live.layout_output =>
                {
                    match **change {
                        PreferencesChange::SelectLayout(id) => {
                            assert_eq!(model.selected_layout, id)
                        }
                        PreferencesChange::SetMainPaneCount(n) => {
                            assert_eq!(model.main_pane_count, n)
                        }
                        PreferencesChange::SetMainPaneRatio(n) => {
                            assert_eq!(model.main_pane_ratio_percent, n)
                        }
                        ref other => panic!("unexpected monitor edit {other:?}"),
                    }
                }
                PreferencesChange::SetLayoutCycle(ids) => {
                    assert_eq!(&model.layouts.active_cycle, ids)
                }
                PreferencesChange::SetWindowResizeStep(n) => {
                    assert_eq!(model.layouts.window_resize_step, *n)
                }
                other => panic!("unexpected card edit {other:?}"),
            }
        }
        live
    }
}

/// Include the conditional Use button by inspecting a second, inactive card.
fn check_controls(bench: &mut Bench) -> CardNames {
    let page = layouts::page_id(
        &NodeId::root(Surface::Preferences)
            .child("window")
            .child("content"),
    );
    let card = layouts::detail_id(&page);
    let knobs = card.child("main-area");
    let use_id = card.child("head").child("use-row").child("use");
    let mut expected = vec![
        card.child("prev-bar").child("sample-windows"),
        use_id.clone(),
        knobs.keyed("row", ControlId::MainPaneCount.id()),
        knobs.keyed("row", ControlId::MainPaneRatio.id()),
        layouts::move_id(&page),
        layouts::remove_id(&page),
    ];
    expected
        .extend(RATIO_PRESETS.map(|n| knobs.child("ratio-presets").keyed("chip", n.to_string())));
    let tree = bench.tree();
    let step = tree
        .nodes()
        .find(|n| {
            n.id.is_under(&card)
                && n.kind == NodeKind::Number
                && n.id.key("row") == Some(ControlId::ResizeInterval.id())
        })
        .expect("resize step");
    expected.push(step.id.clone());
    bench.edit(&(
        layouts::gallery_id(&page).keyed("card", LayoutId::Wide.key()),
        Edit::Press,
    ));
    let inactive = bench.tree();
    let mut declared = Vec::new();
    for node in tree.nodes().chain(inactive.nodes()) {
        if node.id.is_under(&card)
            && !matches!(node.kind, NodeKind::Card | NodeKind::ListRow)
            && !matches!(
                node.kind,
                NodeKind::Group
                    | NodeKind::Info
                    | NodeKind::Note
                    | NodeKind::Preview
                    | NodeKind::Separator
            )
            && !declared.contains(&node.id)
        {
            declared.push(node.id.clone());
        }
    }
    declared.sort();
    expected.sort();
    assert_eq!(
        declared, expected,
        "cover every detail control in each native test"
    );
    let localizer = tessera_i18n::Localizer::with_locale("en");
    let name = |id: &NodeId| {
        let node = tree
            .get(id)
            .or_else(|| inactive.get(id))
            .expect("declared control");
        node.accessible_name
            .as_ref()
            .or(node.text.as_ref())
            .expect("named control")
            .resolve(&localizer)
    };
    CardNames {
        use_layout: name(&use_id),
        move_layout: name(&layouts::move_id(&page)),
        remove: name(&layouts::remove_id(&page)),
        size: name(&knobs.keyed("row", ControlId::MainPaneRatio.id())),
        count: name(&knobs.keyed("row", ControlId::MainPaneCount.id())),
        sample: name(&card.child("prev-bar").child("sample-windows")),
        step: name(&step.id),
    }
}
