// SPDX-License-Identifier: GPL-3.0-or-later
//! `tessera-ui` is the one source of the drawn values. The value the session's
//! model (or the dialog request) carries is the value the trees hold, so a library that realizes
//! them follows a change here and never reads `DrawnValues::DEFAULT` on its own.

use std::rc::Rc;

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::dialogs::{DialogRequest, DialogsState};
use tessera_ui::preferences::pages::settings_state::SettingsState;
use tessera_ui::preferences::{LayoutsGallery, PreferencesModel};
use tessera_ui::toolkit::component::{NodeKind, PreviewFrame, Tree};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::view_model::{PreferencesDraft, UiModel};

struct Plain;

impl Profile for Plain {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = NodeKind;
    const FEW_OPTIONS: usize = usize::MAX;

    fn role(kind: NodeKind) -> NodeKind {
        kind
    }

    fn sidebar_role() -> NodeKind {
        NodeKind::Sidebar
    }
}

fn model_with(drawn: DrawnValues) -> PreferencesModel {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.drawn = drawn;
    model
}

fn frames(tree: &Tree) -> Vec<PreviewFrame> {
    tree.nodes().filter_map(|node| node.preview).collect()
}

#[test]
fn the_spacing_picture_of_the_page_takes_its_screen_from_the_model() {
    let mut ui = UiModel::for_locale("en");
    ui.preferences = model_with(tessera_ui_test_support::test_support::DRAWN_PROBE);
    let snapshot = PreferencesDraft::from_model(ui);
    let content = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content");
    let state = SettingsState::<Plain>::new(
        content,
        SectionId::Spacing,
        Rc::new(Localizer::with_locale("en")),
        Box::new(move || snapshot.clone()),
    )
    .expect("the page builds");

    let screen = tessera_ui_test_support::test_support::DRAWN_PROBE.screen;
    let [frame] = frames(state.tree()).try_into().expect("one picture");
    assert_eq!(frame.cap_width, Some(f64::from(screen.width)));
    // The menu bar keeps its strip by default: the frame is that much taller.
    assert_eq!(
        frame.aspect,
        (f64::from(screen.height) + screen.bar + screen.bar_gap) / f64::from(screen.width)
    );
    assert_ne!(
        tessera_ui_test_support::test_support::DRAWN_PROBE.screen,
        DrawnValues::DEFAULT.screen
    );
}

#[test]
fn the_layout_sheet_takes_the_area_of_its_pictures_from_the_request() {
    let mut dialogs = DialogsState::new();
    dialogs
        .open(DialogRequest::AddToCycle {
            custom: false,
            outside: vec![LayoutId::Grid],
            drawn: Box::new(tessera_ui_test_support::test_support::DRAWN_PROBE),
        })
        .expect("nothing else is open");

    let area = tessera_ui_test_support::test_support::DRAWN_PROBE
        .preview
        .area;
    let [frame] = frames(dialogs.tree().expect("the sheet is open"))
        .try_into()
        .expect("one picture");
    assert_eq!(frame.cap_width, Some(f64::from(area.width())));
    assert_ne!(area, DrawnValues::DEFAULT.preview.area);
}

#[test]
fn the_gallery_draws_its_svgs_with_the_values_of_the_model() {
    let localizer = Localizer::with_locale("en");
    let probed = LayoutsGallery::new(
        &model_with(tessera_ui_test_support::test_support::DRAWN_PROBE),
        &localizer,
    );
    let approved = LayoutsGallery::new(&model_with(DrawnValues::DEFAULT), &localizer);

    assert_ne!(
        probed.render_preview(LayoutId::Tall),
        approved.render_preview(LayoutId::Tall)
    );
    assert_ne!(
        probed.render_spacing_preview(),
        approved.render_spacing_preview()
    );
}
