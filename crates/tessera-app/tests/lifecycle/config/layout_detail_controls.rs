// SPDX-License-Identifier: GPL-3.0-or-later
//! Every control of the layout card of the Layouts page, driven through the page itself: the
//! value the card shows after the session answered, the picture, the layout in force on the
//! monitor in focus, its windows and the file all follow the control.
#[allow(unused_imports)]
use crate::config::common;
use common::*;

use std::cell::RefCell;
use std::rc::Rc;

use rstest::rstest;
use tessera_app::wiring::preferences_model;
use tessera_config::load_config;
use tessera_core::ArrangementMode;
use tessera_core::geometry::Rect;
use tessera_core::layout::LayoutId;
use tessera_ui::preferences::ArrangementChoice;
use tessera_ui::preferences::PreferencesChange;
use tessera_ui::preferences::edit::{ControlId, Edit};
use tessera_ui::preferences::pages::driver::PageEffect;
use tessera_ui::preferences::pages::layouts::{self, detail_id, page_id};
use tessera_ui::preferences::pages::layouts_state::LayoutsPageState;
use tessera_ui::preferences::pages::previews::picture_plan_settled;
use tessera_ui::toolkit::component::{NodeKind, NodeState, TreeNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::view_model::PreferencesDraft;

/// Several monitors with layouts of their own, one with a ratio of its own, and stored splits.
const OWN_LAYOUTS: &str = "\
layouts: [column, tall, 3column-right, wide, middle-wide, grid, maximized, widescreen-tall, widescreen-tall-right, floating]
active-layout: column
float-small-windows: false
window-resize-step: 5.0
tessera-workspace-layouts:
  \"0\":
    layout: grid
    bsp-splits:
      \"A:column\": [319, 9940, 125]
      \"B:grid\": [500, 528, 472, 500]
    outputs:
      A:
        layout: column
        main-pane-ratio: 0.305
      B: wide
tessera-output-layouts:
  A: column
  B: wide
";

/// The windows of monitor A, the one in focus.
const WINDOWS: std::ops::RangeInclusive<u64> = 1..=4;

struct Plain;

impl Profile for Plain {
    type Role = NodeKind;
    const FEW_OPTIONS: usize = 3;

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

fn content() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
}

fn page() -> NodeId {
    page_id(&content())
}

fn card(layout: LayoutId) -> NodeId {
    layouts::gallery_id(&page()).keyed("card", layout.key())
}

fn use_button() -> NodeId {
    detail_id(&page())
        .child("head")
        .child("use-row")
        .child("use")
}

fn knobs() -> NodeId {
    detail_id(&page()).child("main-area")
}

fn control(control: ControlId) -> NodeId {
    knobs().keyed("row", control.id())
}

fn preset(percent: u32) -> NodeId {
    knobs()
        .child("ratio-presets")
        .keyed("chip", percent.to_string())
}

/// The number control of the resize step under `node`.
fn step_control(node: &TreeNode) -> Option<NodeId> {
    if node.kind == NodeKind::Number && node.id.key("row") == Some(ControlId::ResizeInterval.id()) {
        return Some(node.id.clone());
    }
    node.children.iter().find_map(step_control)
}

/// The Layouts page over a live session, wired as the Preferences window wires it.
struct Window {
    fx: Rc<RefCell<Fixture>>,
    clock: ManualClock,
    page: LayoutsPageState<Plain>,
}

impl Window {
    fn open(arrangement: ArrangementChoice) -> Self {
        let mut inventory = snapshot();
        inventory.windows = WINDOWS
            .map(|id| window(id, SCREEN_A, rect(10, 10, 600, 600)))
            .collect();
        inventory
            .windows
            .push(window(9, SCREEN_B, rect(1010, 10, 600, 600)));
        let mut fx = fixture_with(OWN_LAYOUTS, Some(inventory));
        *fx.shared.apply_frames.lock().unwrap() = true;
        apply_change(
            &mut fx.session,
            PreferencesChange::SetArrangement(arrangement),
        )
        .expect("the arrangement applies");
        let clock = fx.manual_clock();
        let fx = Rc::new(RefCell::new(fx));
        let read = Rc::clone(&fx);
        let page = LayoutsPageState::new(
            content(),
            Rc::new(tessera_i18n::Localizer::with_locale("en")),
            Box::new(move || {
                let mut draft = PreferencesDraft::for_locale("en");
                draft.model.preferences = preferences_model(&read.borrow().session);
                draft
            }),
        )
        .expect("the page builds");
        Self { fx, clock, page }
    }

    /// The user acts on `node`; every change the page asks for goes to the session, and the
    /// page hears the answer.
    fn act(&mut self, node: &NodeId, input: Edit) {
        assert!(
            self.node(node).is_some_and(|node| node.enabled),
            "{node:?} is offered"
        );
        for effect in self.page.on_event(node, input) {
            if let PageEffect::Submit(change) = effect {
                apply_change(&mut self.fx.borrow_mut().session, change.clone())
                    .unwrap_or_else(|error| panic!("{change:?}: {error:?}"));
                self.page.change_answered(&change, &Ok(()));
            }
        }
    }

    /// Shows the card of `layout` and puts it in use, unless it is already.
    fn put_in_use(&mut self, layout: LayoutId) {
        self.act(&card(layout), Edit::Press);
        if self.node(&use_button()).is_some() {
            self.act(&use_button(), Edit::Press);
        }
    }

    fn node(&self, id: &NodeId) -> Option<&TreeNode> {
        self.page.tree().get(id)
    }

    fn number(&self, id: &NodeId) -> u32 {
        match &self.node(id).expect("a number control").state {
            NodeState::Number(number) => number.value,
            other => panic!("{id:?} is a number, not {other:?}"),
        }
    }

    /// The presets shown as chosen.
    fn presets_on(&self) -> Vec<u32> {
        layouts::RATIO_PRESETS
            .into_iter()
            .filter(|percent| {
                self.node(&preset(*percent)).expect("a preset").state == NodeState::Checked(true)
            })
            .collect()
    }

    /// What the big picture of the card draws.
    fn picture(&self) -> impl PartialEq + std::fmt::Debug + use<> {
        let picture = &self.node(&detail_id(&page())).expect("the card").children[0];
        picture_plan_settled(
            picture.preview.as_ref().expect("a picture"),
            &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
            400.0,
            250.0,
        )
        .expect("the picture draws")
    }

    /// The layout in force on monitor A with its main pane, in the session.
    fn in_force(&self) -> (LayoutId, u32, usize) {
        let fx = self.fx.borrow();
        let own = fx.session.state().layouts()[&fx
            .session
            .state()
            .layout_slot(Some(output_id(&fx.session, "A")))]
            .clone();
        (
            own.layout(),
            (own.options.main_pane_ratio * 100.0).round() as u32,
            own.options.main_pane_count,
        )
    }

    /// The same, as the file keeps it.
    fn saved(&self) -> (LayoutId, u32, usize) {
        let mut fx = self.fx.borrow_mut();
        self.clock
            .advance(tessera_core::commands::REMEMBERED_LAYOUT_SAVE_DELAY);
        fx.handle(Input::Tick).expect("the tick saves");
        let (config, _) = load_config(&fx.config).expect("the file reads back");
        let entry = match fx.session.state().policy.arrangement {
            ArrangementMode::Shared => config.workspace_layout_entries()[&0].clone(),
            ArrangementMode::IndependentPerOutput => {
                config.workspace_output_layout_entries(0)["port-a"].clone()
            }
        };
        (
            entry.layout,
            (entry.main_pane_ratio.unwrap_or(0.5) * 100.0).round() as u32,
            entry.main_pane_count.unwrap_or(1) as usize,
        )
    }

    /// The frames of the windows of monitor A, as the window manager has them.
    fn frames(&self) -> Vec<Rect> {
        let fx = self.fx.borrow();
        let inventory = fx.shared.inventory.lock().unwrap();
        let inventory = inventory.as_ref().expect("an inventory");
        WINDOWS
            .map(|id| {
                inventory
                    .window(tessera_backend::WindowId::new(id))
                    .expect("the window")
                    .frame
            })
            .collect()
    }

    /// The card, the session and the file agree on the layout and its main pane.
    fn assert_agrees(&self, layout: LayoutId, percent: u32, count: usize) {
        assert_eq!(
            (
                self.number(&control(ControlId::MainPaneRatio)),
                self.number(&control(ControlId::MainPaneCount)) as usize
            ),
            (percent, count),
            "shown for {layout:?}"
        );
        assert_eq!(self.in_force(), (layout, percent, count), "in force");
        assert_eq!(self.saved(), (layout, percent, count), "saved");
    }
}

#[rstest]
fn each_main_pane_control_reaches_the_card_the_windows_and_the_file(
    #[values(ArrangementChoice::Shared, ArrangementChoice::IndependentPerOutput)]
    arrangement: ArrangementChoice,
    #[values(
        LayoutId::Column,
        LayoutId::Tall,
        LayoutId::ThreeColumnRight,
        LayoutId::Wide,
        LayoutId::MiddleWide,
        LayoutId::WidescreenTall,
        LayoutId::WidescreenTallRight
    )]
    layout: LayoutId,
) {
    let mut window = Window::open(arrangement);
    window.put_in_use(layout);
    assert_eq!(window.node(&use_button()), None, "{layout:?} is in use");

    let mut before = (window.picture(), window.frames());
    let mut changed = |window: &Window, by: &str| {
        let now = (window.picture(), window.frames());
        assert_ne!(now.0, before.0, "{by} changes the picture");
        assert_ne!(now.1, before.1, "{by} moves the windows");
        before = now;
    };

    window.act(&control(ControlId::MainPaneRatio), Edit::Number(33));
    window.assert_agrees(layout, 33, 1);
    assert_eq!(window.presets_on(), [33]);
    changed(&window, "the slider");

    window.act(&preset(67), Edit::Press);
    window.assert_agrees(layout, 67, 1);
    assert_eq!(window.presets_on(), [67]);
    changed(&window, "a preset");

    window.act(&control(ControlId::MainPaneCount), Edit::Number(2));
    window.assert_agrees(layout, 67, 2);
    changed(&window, "the count");
}

/// The controls change the layout in use, so on another card they are disabled and say why.
#[test]
fn a_card_not_in_use_disables_its_main_pane_controls_until_it_is_used() {
    let mut window = Window::open(ArrangementChoice::IndependentPerOutput);
    window.put_in_use(LayoutId::Column);
    window.act(&control(ControlId::MainPaneRatio), Edit::Number(33));
    window.act(&card(LayoutId::Tall), Edit::Press);

    let reason = knobs().child("main-pane-not-in-use");
    assert!(window.node(&reason).is_some());
    for id in [
        control(ControlId::MainPaneRatio),
        control(ControlId::MainPaneCount),
        preset(67),
    ] {
        let node = window.node(&id).expect("the control stays in place");
        assert!(!node.enabled, "{id:?}");
        assert_eq!(node.described_by, std::slice::from_ref(&reason), "{id:?}");
    }
    assert_eq!(window.presets_on(), [50], "what a layout starts with");

    window.act(&use_button(), Edit::Press);
    assert_eq!(window.node(&use_button()), None);
    assert_eq!(window.node(&reason), None);
    window.assert_agrees(LayoutId::Tall, 50, 1);
}

/// A layout without a main pane says so, and one that sizes its columns by weight offers no size.
#[rstest]
#[case::grid(LayoutId::Grid, false)]
#[case::maximized(LayoutId::Maximized, false)]
#[case::floating(LayoutId::Floating, false)]
#[case::four_columns(LayoutId::FourColumnLeft, true)]
fn a_layout_offers_only_the_main_pane_controls_it_uses(
    #[case] layout: LayoutId,
    #[case] count: bool,
) {
    let mut window = Window::open(ArrangementChoice::IndependentPerOutput);
    if window.node(&card(layout)).is_none() {
        window.page.add_layout(layout);
        let mut cycle = window.fx.borrow().session.config().layouts.clone();
        cycle.push(layout);
        apply_change(
            &mut window.fx.borrow_mut().session,
            PreferencesChange::SetLayoutCycle(cycle),
        )
        .expect("the cycle applies");
        window.page.session_changed();
    }
    window.put_in_use(layout);
    assert_eq!(window.in_force().0, layout);
    assert_eq!(
        window.node(&control(ControlId::MainPaneCount)).is_some(),
        count
    );
    assert_eq!(window.node(&control(ControlId::MainPaneRatio)), None);
    assert_eq!(window.node(&preset(50)), None);
    assert_eq!(
        window.node(&knobs().child("no-main-pane")).is_some(),
        !count
    );
}

#[rstest]
fn the_sample_windows_the_step_the_move_and_the_removal_work_with_own_layouts(
    #[values(
        LayoutId::Column,
        LayoutId::Tall,
        LayoutId::ThreeColumnRight,
        LayoutId::Wide,
        LayoutId::MiddleWide,
        LayoutId::Grid,
        LayoutId::Maximized,
        LayoutId::WidescreenTall,
        LayoutId::WidescreenTallRight,
        LayoutId::Floating
    )]
    layout: LayoutId,
) {
    let mut window = Window::open(ArrangementChoice::IndependentPerOutput);
    window.put_in_use(layout);
    let detail = detail_id(&page());

    let before = window.picture();
    let sample = detail.child("prev-bar").child("sample-windows");
    window.act(&sample, Edit::Number(2));
    assert_eq!(window.number(&sample), 2);
    assert_ne!(window.picture(), before);

    let step = step_control(window.node(&detail).expect("the card")).expect("the resize step");
    window.act(&step, Edit::Number(12));
    assert_eq!(window.number(&step), 12);
    let (file, _) = load_config(&window.fx.borrow().config).expect("the file reads back");
    assert_eq!(file.preferences().unwrap().window_resize_step, 12.0);
    assert!((window.fx.borrow().session.state().policy.resize_step - 0.12).abs() < 1e-9);

    let cycle = |window: &Window| window.fx.borrow().session.config().layouts.clone();
    let before = cycle(&window);
    window.act(&layouts::move_id(&page()), Edit::Choice(0));
    let moved = cycle(&window);
    assert_ne!(
        moved.iter().position(|id| *id == layout),
        before.iter().position(|id| *id == layout)
    );
    assert_eq!(moved.len(), before.len());
    window.act(&layouts::remove_id(&page()), Edit::Press);
    let (file, _) = load_config(&window.fx.borrow().config).expect("the file reads back");
    let kept: Vec<_> = moved.into_iter().filter(|id| *id != layout).collect();
    assert_eq!(file.layouts, kept);
}

#[test]
fn a_layout_picked_for_a_monitor_shows_in_its_cell_with_one_layout_for_every_area() {
    let mut fx = fixture("per-workspace-layouts: false\nlayouts: [tall, wide]\n");
    apply_change(
        &mut fx.session,
        PreferencesChange::SetWorkspaceOutputLayout {
            workspace: 0,
            output: "B".to_owned(),
            layout: LayoutId::Wide,
        },
    )
    .expect("the pick applies");
    assert_eq!(
        preferences_model(&fx.session).workspace_output_layouts,
        [
            (0, "A".to_owned(), LayoutId::Tall),
            (0, "B".to_owned(), LayoutId::Wide)
        ]
    );
}

/// Monitor B keeps its own layout and main pane while the controls change monitor A.
#[test]
fn the_controls_leave_the_other_monitor_alone() {
    let mut window = Window::open(ArrangementChoice::IndependentPerOutput);
    let other = |window: &Window| {
        let fx = window.fx.borrow();
        fx.session.state().layouts()[&fx
            .session
            .state()
            .layout_slot(Some(output_id(&fx.session, "B")))]
            .clone()
    };
    let before = other(&window);
    window.put_in_use(LayoutId::Tall);
    window.act(&preset(67), Edit::Press);
    assert_eq!(other(&window), before);
}

/// The focus goes to another monitor while the page is open: the page is told to read the
/// session again, and the card then shows the monitor the controls change.
#[test]
fn an_open_page_follows_the_focus_to_another_monitor() {
    let window = Window::open(ArrangementChoice::IndependentPerOutput);
    let mut fx = window.fx.borrow_mut();
    fx.session.take_preferences_changes();
    fx.shared
        .inventory
        .lock()
        .unwrap()
        .as_mut()
        .expect("an inventory")
        .active_window = Some(tessera_backend::WindowId::new(9));
    fx.handle(Input::Tick).expect("the focus is observed");

    assert_eq!(
        tessera_ui::preferences_refresh(fx.session.take_preferences_changes()),
        tessera_ui::PreferencesRefresh::Reread
    );
    assert_eq!(
        preferences_model(&fx.session).selected_layout,
        LayoutId::Wide
    );
}

/// The focus goes to monitor B after the page was drawn for monitor A, and the page did not
/// read the session again yet: each control still changes A, the monitor the page names.
#[rstest]
#[case::layout(LayoutId::Tall, use_button(), Edit::Press)]
#[case::count(LayoutId::Column, control(ControlId::MainPaneCount), Edit::Number(2))]
#[case::size(LayoutId::Column, control(ControlId::MainPaneRatio), Edit::Number(40))]
#[case::preset(LayoutId::Column, preset(60), Edit::Press)]
fn a_control_changes_the_monitor_the_page_shows_when_the_focus_has_moved(
    #[case] shown: LayoutId,
    #[case] node: NodeId,
    #[case] input: Edit,
) {
    let mut window = Window::open(ArrangementChoice::IndependentPerOutput);
    window.act(&card(shown), Edit::Press);
    let monitor_b = |window: &Window| {
        let fx = window.fx.borrow();
        let state = fx.session.state();
        state.layouts()[&state.layout_slot(Some(output_id(&fx.session, "B")))].clone()
    };
    let (a, b) = (window.in_force(), monitor_b(&window));
    {
        let mut fx = window.fx.borrow_mut();
        fx.shared
            .inventory
            .lock()
            .unwrap()
            .as_mut()
            .expect("an inventory")
            .active_window = Some(tessera_backend::WindowId::new(9));
        fx.handle(Input::Tick).expect("the focus is observed");
    }

    window.act(&node, input);

    assert_ne!(window.in_force(), a);
    assert_eq!(monitor_b(&window), b);
}
