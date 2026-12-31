// SPDX-License-Identifier: Elastic-2.0
//! The entries of AI Agents and Activate in the sidebar: the one that is open is the one selected,
//! with the picture of the core, light and dark.

use tessera_i18n::Localizer;
use tessera_pro::preferences::{agents, pro};
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::shell::{nav_item_id, shell};
use tessera_ui::preview::artwork::SymbolPictureContext;
use tessera_ui::thumbnail::Thumbnail;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::realize::{Placement, resolve_tree};
use tessera_ui::{ColorScheme, DefaultThemePalette, Design};
use tessera_ui_test_support::assert_eq;
use tessera_ui_test_support::conformance::assert_only_selected;
use tessera_ui_windows::WinUiTranslation;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::UIA_TextControlTypeId;

use super::common::keys::{Read, elements};
use super::common::scheme::{SystemColors, show_scheme};
use super::common::uia::{Printed, dip, px};
use super::{desktop, open, overlap};

/// The picture of the entry of `section` as the core draws it at `scale`.
fn icon(
    model: &PreferencesModel,
    section: SectionId,
    scheme: ColorScheme,
    scale: f64,
) -> Thumbnail {
    let id = nav_item_id(section);
    let tree = shell(|section| section.offered(model), section, None);
    let nodes = resolve_tree(
        &tree,
        &DrawnValues::for_design(Design::Windows),
        &Localizer::with_locale("en"),
        Placement::Containers,
        false,
    )
    .expect("the shell resolves");
    let node = nodes
        .iter()
        .find(|node| node.id == id)
        .expect("the sidebar has the entry");
    node.symbol_picture(SymbolPictureContext::of(
        node,
        &DefaultThemePalette,
        scheme,
        false,
        Design::Windows,
        false,
        scale,
        &WinUiTranslation::default(),
    ))
    .and_then(|picture| picture.raster())
    .expect("the entry has a picture")
}

/// Width and height of what is drawn: the box around the points where `drawn` holds.
fn extent(points: impl Iterator<Item = (i32, i32)>) -> (i32, i32) {
    let (mut left, mut top, mut right, mut bottom) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for (x, y) in points {
        (left, top) = (left.min(x), top.min(y));
        (right, bottom) = (right.max(x), bottom.max(y));
    }
    assert!(right >= left, "something is drawn");
    (right - left + 1, bottom - top + 1)
}

fn ink(picture: &Thumbnail) -> (i32, i32) {
    let width = picture.width;
    extent(
        picture
            .rgba
            .chunks_exact(4)
            .enumerate()
            .filter(|(_, pixel)| pixel[3] > 85)
            .map(|(index, _)| ((index % width) as i32, (index / width) as i32)),
    )
}

/// The box of the ink between the mark of the selection and the name of the entry `row`.
fn painted_ink(window: HWND, row: &Read, label: &Read) -> (i32, i32) {
    let shot = Printed::of(window);
    let middle = (row.bounds.top + row.bounds.bottom) / 2;
    let ground = shot.at(label.bounds.left - px(window, 3), middle);
    let contrast = |x: i32, y: i32| {
        shot.at(x, y)
            .iter()
            .zip(ground)
            .map(|(found, ground)| (found - ground).abs())
            .max()
            .unwrap_or(0)
    };
    let points: Vec<(i32, i32)> = (row.bounds.top + px(window, 6)
        ..row.bounds.bottom - px(window, 6))
        .flat_map(|y| {
            (row.bounds.left + px(window, 8)..label.bounds.left - px(window, 3))
                .map(move |x| (x, y))
        })
        .collect();
    let most = points
        .iter()
        .map(|(x, y)| contrast(*x, *y))
        .max()
        .unwrap_or(0);
    assert!(most > 40, "the entry {:?} shows no picture", row.name);
    extent(
        points
            .into_iter()
            .filter(|(x, y)| contrast(*x, *y) > most / 3),
    )
}

fn one_entry_is_selected_with_its_picture(section: SectionId, slug: &str) {
    let _live = desktop();
    let _colors = SystemColors;
    let open = open(section, slug, "en", |_| {});
    let name = section.title(&open.words);
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        show_scheme(open.window, scheme == ColorScheme::Dark);
        let entries = open.sidebar();
        assert_only_selected(
            section,
            entries
                .iter()
                .map(|(section, read)| (*section, read.selected == Some(true))),
        );

        let model = open.held.borrow().clone();
        let [once, twice] = [1.0, 2.0].map(|scale| icon(&model, section, scheme, scale));
        assert_eq!(
            (twice.width, twice.height),
            (2 * once.width, 2 * once.height),
            "twice the pixels at scale 2"
        );
        let [small, large] = [ink(&once), ink(&twice)];
        assert!(
            (large.0 - 2 * small.0).abs() <= 2 && (large.1 - 2 * small.1).abs() <= 2,
            "one shape at both scales: {small:?} and {large:?}"
        );

        let row = &entries
            .iter()
            .find(|(shown, _)| *shown == section)
            .expect("the entry is in the sidebar")
            .1;
        let label = elements(open.window)
            .into_iter()
            .find(|read| {
                read.kind == UIA_TextControlTypeId
                    && read.name == name
                    && overlap(&read.bounds, &row.bounds).1 > 0
                    && read.bounds.left >= row.bounds.left
                    && read.bounds.right <= row.bounds.right
            })
            .expect("the entry shows its name");
        let scale = 1.0 / dip(open.window, 1);
        let wanted = ink(&icon(&model, section, scheme, scale));
        let painted = painted_ink(open.window, row, &label);
        assert!(
            (painted.0 - wanted.0).abs() <= 2 && (painted.1 - wanted.1).abs() <= 2,
            "{scheme:?} at scale {scale}: the picture of the core is {wanted:?}, WinUI paints {painted:?}"
        );
    }
}

#[test]
fn ai_agents_is_the_one_selected_entry_and_has_the_robot() {
    one_entry_is_selected_with_its_picture(agents::SECTION, "agents");
}

#[test]
fn activate_is_the_one_selected_entry_and_has_its_picture() {
    one_entry_is_selected_with_its_picture(pro::SECTION, "pro");
}
