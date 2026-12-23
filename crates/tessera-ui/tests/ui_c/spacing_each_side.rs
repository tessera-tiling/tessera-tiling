// SPDX-License-Identifier: GPL-3.0-or-later
//! "Adjust each side": the state shows four rows (top, right, bottom, left), and the neutral
//! value change of one row writes that one screen margin and keeps the other three.

use std::cell::RefCell;
use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::preferences::edit::{ControlId, Edit};
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::settings_state::SettingsState;
use tessera_ui::preferences::pages::spacing;
use tessera_ui::preferences::{Margins, PreferencesChange, PreferencesModel};
use tessera_ui::toolkit::component::NodeKind;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::view_model::{PreferencesDraft, UiModel};
use tessera_ui_test_support::test_support::session::Rig;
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

fn content() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
}

/// The number control of one side: the four sit in two pairs, top and right, bottom and left.
fn side_row(key: &str, pair: &str) -> NodeId {
    spacing::page_id(&content())
        .keyed("group", "ui-section-spacing-screen-edges")
        .child("card")
        .keyed("row", "padding-each-side")
        .keyed("group", "padding-sides")
        .keyed("group", pair)
        .keyed("row", key)
        .child("control")
}

#[test]
fn asymmetric_padding_banner_explains_why_it_is_read_only() {
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.general.screen_padding = Margins {
        top: 1,
        right: 2,
        bottom: 3,
        left: 4,
    };
    let padding = PreferencesDraft::from_model(UiModel {
        preferences: model,
        ..UiModel::for_locale("en")
    })
    .section_controls(SectionId::Spacing)
    .into_iter()
    .find(|control| control.id == ControlId::TilingPadding.id())
    .expect("single padding field exists");
    assert!(!padding.enabled);
    let reason = padding
        .disabled_reason
        .as_ref()
        .expect("disabled reason exists");
    assert!(
        reason
            .resolve(&localizer)
            .contains("four sides have different values")
    );
}
#[test]
fn adjust_each_side_has_four_rows_that_write_all_four_values() {
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    // Four distinct values, so the sides show and a wrong write cannot hide.
    let saved = Margins {
        top: 1,
        right: 2,
        bottom: 3,
        left: 4,
    };
    model.general.screen_padding = saved;
    let mut ui = UiModel::for_locale("en");
    ui.preferences = model;
    let snapshot = PreferencesDraft::from_model(ui);

    let asked = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&asked);
    let page = SettingsState::<Plain>::new(
        content(),
        SectionId::Spacing,
        Rc::new(localizer),
        Box::new(move || snapshot.clone()),
    )
    .expect("the page builds");
    let mut state = Rig::new(page, move |change| {
        log.borrow_mut().push(change);
        Ok(())
    });
    assert!(state.sides(), "uneven margins show the fields");

    let ids = [
        side_row(ControlId::PaddingTop.id(), "top-right"),
        side_row(ControlId::PaddingRight.id(), "top-right"),
        side_row(ControlId::PaddingBottom.id(), "bottom-left"),
        side_row(ControlId::PaddingLeft.id(), "bottom-left"),
    ];
    for id in &ids {
        assert!(state.tree().get(id).is_some(), "{id} is a row of the page");
    }

    for (index, id) in ids.iter().enumerate() {
        asked.borrow_mut().clear();
        state.on_event(id, Edit::Number(9));
        let mut expected = [1, 2, 3, 4];
        expected[index] = 9;
        let [top, right, bottom, left] = expected;
        assert_eq!(
            asked.borrow().as_slice(),
            [PreferencesChange::SetPaddingSides {
                top,
                right,
                bottom,
                left
            }],
            "row {index} writes only its own side"
        );
    }
}
