// SPDX-License-Identifier: GPL-3.0-or-later
//! A layout change reaches the HUD surface with its layout, so a provider draws
//! the layout's thumbnail instead of the application icon; a notice that names
//! no layout carries none.
#[allow(unused_imports)]
use crate::ui_and_parity::common;
use common::*;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use tessera_app::runtime::hud_controller::show_feedback;
use tessera_backend::{
    BackendError, BackendEvent, BackendFactory, BackendOperation, BackendSlug, Probe,
    SessionDriver, WindowId,
};
use tessera_core::WorkspaceId;
use tessera_core::commands::Command;
use tessera_core::geometry::Rect;
use tessera_core::layout::LayoutId;
use tessera_core::model::ArrangementMode;
use tessera_i18n::Localizer;
use tessera_settings::NotificationStyle;
use tessera_ui::hud::{Hud, HudPlacement, texts};
use tessera_ui::toolkit::component::Tree;
use tessera_ui::tray::TrayAction;
use tessera_ui::{HudNotificationStrategy, Notifier};

/// The text and layout of one announcement.
type Shown = (String, Option<LayoutId>);

/// The text and layout of the card `tree` shows.
fn announcement(tree: &Tree) -> Shown {
    // The surface resolves the tree's texts itself; the title is the line
    // under `lines/title`, the detail the one under `lines/detail`.
    let line = |name: &str| {
        texts(tree, &Localizer::with_locale("en"))
            .find(|(node, _)| node.id.to_string().ends_with(name))
            .map(|(_, text)| text)
    };
    let title = line("lines/title").expect("every card has a title");
    let text = match line("lines/detail") {
        Some(detail) => format!("{title} | {detail}"),
        None => title,
    };
    let layout = tree
        .nodes()
        .find_map(|node| node.miniature.as_ref().map(|miniature| miniature.layout));
    (text, layout)
}
fn expected_card(place: Option<&str>, windows: Option<usize>) -> Shown {
    let notice = tessera_ui::hud::HudNotice::layout_card(
        LayoutId::Wide,
        place,
        windows,
        &Localizer::with_locale("en"),
    );
    let title = notice.title.expect("layout card has a title");
    let text = match notice.detail {
        Some(detail) => format!("{title} | {detail}"),
        None if notice.layout.is_some() => format!("{title} | Layout"),
        None => title,
    };
    (text, notice.layout)
}

/// Hands `input`'s feedback to a HUD and returns what the surface got.
fn shown(fx: &mut Fixture, input: Input) -> Vec<Shown> {
    let (surface, _log, cards) = RecordingSurface::new(HudPlacement::Surface);
    let hud = Rc::new(RefCell::new(Some(Hud::from_surface(Box::new(surface)))));
    let strategy = Rc::new(HudNotificationStrategy::new(hud, || {
        Rect::new(0, 0, 1000, 800)
    }));
    let notifier = Notifier::with_strategies(NotificationStyle::Hud, strategy.clone(), strategy);
    let handled = fx.session.handle(input);
    handled.result.unwrap();
    show_feedback(&notifier, fx.session.localizer(), handled.feedback);
    cards.take().iter().map(announcement).collect()
}

/// Hands `input`'s feedback to a HUD and returns the layouts the surface got.
fn shown_layouts(fx: &mut Fixture, input: Input) -> Vec<Option<LayoutId>> {
    shown(fx, input)
        .into_iter()
        .map(|(_, layout)| layout)
        .collect()
}

/// Independent layouts per output, the active window on the second output.
fn independent_on_second_output() -> Fixture {
    let mut inventory = snapshot();
    inventory.active_window = Some(WindowId::new(3)); // on SCREEN_B
    let mut fx = fixture_with(HUD_ON, Some(inventory));
    fx.tick();
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SelectArrangement(ArrangementMode::IndependentPerOutput),
    ))
    .map(drop)
    .unwrap();
    fx.take_feedback();
    fx
}

/// What the HUD shows, text and thumbnail, when the shared layout becomes `layout`.
fn shared_announcement(layout: LayoutId) -> Vec<Shown> {
    let mut fx = fixture_with(HUD_ON, Some(snapshot()));
    fx.take_feedback();
    shown(&mut fx, Input::Tray(TrayAction::SelectLayout(layout)))
}

#[test]
fn an_independent_output_selection_reaches_the_hud_with_the_focused_output_layout() {
    let mut fx = independent_on_second_output();

    let shown = shown(
        &mut fx,
        Input::Tray(TrayAction::SelectLayout(LayoutId::Wide)),
    );

    // The shared slot keeps `tall` for the other output.
    assert_eq!(fx.session.state().effective(None).layout(), LayoutId::Tall);
    assert_eq!(shown, shared_announcement(LayoutId::Wide));
}

#[test]
fn an_independent_output_cycle_reaches_the_hud_with_the_focused_output_layout() {
    let mut fx = independent_on_second_output();

    let shown = shown(&mut fx, Input::Action("cycle-layout".into()));

    assert_eq!(fx.session.state().effective(None).layout(), LayoutId::Tall);
    assert_eq!(shown, shared_announcement(LayoutId::Wide));
}

#[test]
fn an_independent_space_change_reaches_the_hud_with_the_focused_output_layout() {
    let mut fx = independent_on_second_output();
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        LayoutId::Wide,
    )))
    .map(drop)
    .unwrap();
    fx.take_feedback();
    let current = WorkspaceId::new(fx.session.state().workspace.raw());
    fx.push_event(BackendEvent::WorkspaceChanged(current));

    let shown = shown(&mut fx, Input::Tick);

    assert_eq!(fx.session.state().effective(None).layout(), LayoutId::Tall);
    assert_eq!(shown, shared_announcement(LayoutId::Wide));
}

const HUD_ON: &str = "layouts:\n  - tall\n  - wide\nenables-layout-hud: true\n\
                      enables-layout-hud-on-space-change: true\n";

#[test]
fn a_cycled_layout_reaches_the_hud_with_its_layout() {
    let mut fx = fixture_with(HUD_ON, Some(snapshot()));
    fx.take_feedback();

    let shown = shown_layouts(&mut fx, Input::Action("cycle-layout".into()));

    assert_eq!(
        shown,
        [Some(fx.session.state().effective(None).layout())],
        "{shown:?}"
    );
}

#[test]
fn a_tray_layout_selection_reaches_the_hud_with_its_layout() {
    let mut fx = fixture_with(HUD_ON, Some(snapshot()));
    fx.take_feedback();

    let shown = shown_layouts(
        &mut fx,
        Input::Tray(TrayAction::SelectLayout(LayoutId::Wide)),
    );

    assert_eq!(shown, [Some(LayoutId::Wide)], "{shown:?}");
}

#[test]
fn a_space_change_reaches_the_hud_with_the_area_layout() {
    let mut fx = fixture_with(HUD_ON, Some(snapshot()));
    fx.take_feedback();
    let current = WorkspaceId::new(fx.session.state().workspace.raw());
    fx.push_event(BackendEvent::WorkspaceChanged(current));

    let shown = shown_layouts(&mut fx, Input::Tick);

    assert_eq!(
        shown,
        [Some(fx.session.state().effective(None).layout())],
        "{shown:?}"
    );
}

#[test]
fn a_notice_without_a_layout_carries_none() {
    let mut fx = fixture_with(HUD_ON, Some(snapshot()));
    fx.take_feedback();

    let shown = shown_layouts(&mut fx, Input::Action("toggle-focus-follows-mouse".into()));

    assert_eq!(shown, [None], "{shown:?}");
}

/// The fake backend without workspaces, as macOS and Windows report it.
struct NoWorkspaces(Factory);

impl BackendFactory for NoWorkspaces {
    fn id(&self) -> BackendSlug {
        self.0.id()
    }

    fn probe(&self) -> Probe {
        Probe::available(
            FULL_X11_OPERATIONS
                .without(BackendOperation::WorkspaceEnumerate)
                .without(BackendOperation::WorkspaceObserve)
                .without(BackendOperation::WorkspaceActivate)
                .without(BackendOperation::WindowWorkspaceMove),
        )
    }

    fn open(&self, probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        self.0.open(probe)
    }
}

/// The card of a tray layout selection over `config`, its backend listing
/// workspaces or not.
fn layout_card(config: &str, workspaces: bool) -> Vec<Shown> {
    let shared = Arc::new(Shared::default());
    // Registries hold `'static` factories; leaking one tiny fake per test is
    // the documented shape of the compiled-in registry (`common::fixture_in`).
    let factory: &'static dyn BackendFactory = if workspaces {
        Box::leak(Box::new(Factory(Arc::clone(&shared))))
    } else {
        Box::leak(Box::new(NoWorkspaces(Factory(Arc::clone(&shared)))))
    };
    let mut fx = load_fixture_in(
        tempfile::tempdir().unwrap(),
        config,
        Some(snapshot()),
        shared,
        factory,
        "en",
    );
    fx.take_feedback();
    shown(
        &mut fx,
        Input::Tray(TrayAction::SelectLayout(LayoutId::Wide)),
    )
}

const COUNT_ON: &str = "enables-window-count-hud: true\n";

/// The card: the layout name, then the area and the count of the
/// windows there.
#[test]
fn the_layout_card_names_the_workspace_and_counts_its_windows() {
    assert_eq!(
        layout_card(&format!("{HUD_ON}{COUNT_ON}"), true),
        [expected_card(Some("1"), Some(3))]
    );
}

/// Without workspaces the area is the monitor that holds the focus.
#[test]
fn without_workspaces_the_layout_card_names_the_focused_monitor() {
    assert_eq!(
        layout_card(&format!("{HUD_ON}{COUNT_ON}"), false),
        [expected_card(Some("A"), Some(3))]
    );
}

/// Each part of the second line follows its own preference; with neither part the line says
/// the word "Layout".
#[test]
fn the_layout_card_says_only_what_the_preferences_ask_for() {
    assert_eq!(layout_card(HUD_ON, true), [expected_card(Some("1"), None)]);
    let without_area = "layouts:\n  - tall\n  - wide\nenables-layout-hud: true\n\
                        enables-layout-hud-on-space-change: false\n";
    assert_eq!(
        layout_card(&format!("{without_area}{COUNT_ON}"), true),
        [expected_card(None, Some(3))]
    );
    assert_eq!(layout_card(without_area, true), [expected_card(None, None)]);
}
