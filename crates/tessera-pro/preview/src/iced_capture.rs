// SPDX-License-Identifier: Elastic-2.0
//! Pro-owned real-page offscreen iced proof for Free Activate and Licensed Agents.

use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_pro::preferences::{self, agents, pro};
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::offscreen::{
    CapturedNode, ObservedIcon, ObservedIconSource, OffscreenCaptureRequest,
    OffscreenCaptureResult, OffscreenPreferencesCapture,
};
use tessera_ui::preferences::pages::nav;
use tessera_ui::preferences::pages::notices::state::NoticesState;
use tessera_ui::preferences::{PreferencesModel, WindowSession};
use tessera_ui::toolkit::component::Role;
use tessera_ui::toolkit::design_values::DesignValues;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Size, Viewport};
use tessera_ui::toolkit::paint::RectF;
use tessera_ui_iced::offscreen::IcedOffscreenCapture;
use tessera_ui_test_support::conformance::assert_only_selected;

mod dependencies;
mod masks;
mod reference;

use masks::{GridWindow, check_alignment, compare_identity, compare_scale_consistency, crop_grid};
use reference::{
    ReferenceIcon, compare_glyph_scale_consistency, expected_icon_window, render_reference_crop,
    selected_nav_fill_rgb,
};

const VIEWPORT: (u32, u32) = (1120, 780);
const RGB_TOLERANCE: u8 = 3;

#[derive(Clone, Copy)]
enum RealCase {
    FreeActivate,
    LicensedAgents,
}

impl RealCase {
    const fn fixture_page(self) -> &'static str {
        match self {
            Self::FreeActivate => "pro",
            Self::LicensedAgents => "agents",
        }
    }

    fn target_section(self) -> SectionId {
        match self {
            Self::FreeActivate => pro::SECTION,
            Self::LicensedAgents => agents::SECTION,
        }
    }

    fn expected_source(self) -> ObservedIconSource {
        match self {
            Self::FreeActivate => {
                let glyph = pro::DESCRIPTOR.glyph.expect("Activate declares a glyph");
                ObservedIconSource::Glyph(glyph)
            }
            Self::LicensedAgents => {
                let icon = preferences::ICONS
                    .icon(agents::DESCRIPTOR.icon_name)
                    .expect("Agents declares its robot SVG");
                ObservedIconSource::Svg(icon.svg)
            }
        }
    }

    fn reference_icon(self) -> ReferenceIcon {
        match self {
            Self::FreeActivate => {
                ReferenceIcon::Glyph(pro::DESCRIPTOR.glyph.expect("Activate declares a glyph"))
            }
            Self::LicensedAgents => {
                let icon = preferences::ICONS
                    .icon(agents::DESCRIPTOR.icon_name)
                    .expect("Agents declares its robot SVG");
                ReferenceIcon::Svg(icon.svg)
            }
        }
    }
}

fn capture_case(case: RealCase, dark: bool, scale: u32) -> OffscreenCaptureResult {
    let extension = super::for_capture_page(case.fixture_page());
    let localizer = Rc::new(Localizer::with_locale("en"));
    let mut model = PreferencesModel::new(&localizer);
    (extension.reference)(&mut model);
    let root = NodeId::root(Surface::Preferences);
    let content = root.child("window").child("content");
    let session = WindowSession::new(
        localizer,
        Rc::new(|_| Ok(())),
        Rc::new(move || model.clone()),
        NoticesState::new(root, content, true, false),
    )
    .with_sections(extension.sections);

    let request = OffscreenCaptureRequest {
        session,
        sequence: vec![SectionId::Layouts, case.target_section()],
        viewport: Viewport {
            size: Size {
                width: VIEWPORT.0,
                height: VIEWPORT.1,
            },
            compact: false,
        },
        dark,
        scale,
    };
    IcedOffscreenCapture
        .capture(request)
        .expect("offscreen iced capture must succeed; unsupported is a failure")
}

fn nav_node(result: &OffscreenCaptureResult, section: SectionId) -> &CapturedNode {
    let id = nav::item_id(section);
    result
        .nodes
        .iter()
        .find(|node| node.id == id)
        .unwrap_or_else(|| panic!("missing navigation row for {section:?}"))
}

fn assert_painted_selection(
    result: &OffscreenCaptureResult,
    target: SectionId,
    dark: bool,
    scale: u32,
) {
    assert_only_selected(
        target,
        result.nodes.iter().filter_map(|node| {
            let section = nav::section_of(&node.id)?;
            Some((section, node.selected.unwrap_or(false)))
        }),
    );
    let wanted = selected_nav_fill_rgb(dark);
    let row_pad_x = DrawnValues::DEFAULT.sidebar_item.padding.inline;
    let mut painted = Vec::new();
    for node in &result.nodes {
        let Some(section) = nav::section_of(&node.id) else {
            continue;
        };
        let px_x = (node.frame.x + row_pad_x / 2) * scale;
        let px_y = (node.frame.y + node.frame.height / 2) * scale;
        let idx = (px_y as usize * result.image.width + px_x as usize) * 4;
        let rgb = &result.image.rgba[idx..idx + 3];
        if rgb
            .iter()
            .zip(wanted)
            .all(|(found, expected)| found.abs_diff(expected) <= RGB_TOLERANCE)
        {
            painted.push(section);
        }
    }
    assert_eq!(
        painted,
        vec![target],
        "painted selected rows mismatch for dark={dark}, scale={scale}"
    );
}

fn assert_real_page_controls(result: &OffscreenCaptureResult, case: RealCase) {
    let content = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content");
    match case {
        RealCase::FreeActivate => {
            let page = pro::page_id(&content);
            for (id, expected_role) in [
                (pro::status_id(&page), None),
                (pro::key_field_id(&page), Some(Role::TextField)),
                (pro::activate_id(&page), Some(Role::Button)),
            ] {
                let node = result
                    .nodes
                    .iter()
                    .find(|n| n.id == id)
                    .unwrap_or_else(|| panic!("missing Free Activate control {id}"));
                assert!(node.frame.width > 0 && node.frame.height > 0);
                if let Some(role) = expected_role {
                    assert_eq!(node.role, Some(role), "role mismatch for {id}");
                }
            }
            assert!(
                !result
                    .nodes
                    .iter()
                    .any(|n| nav::section_of(&n.id) == Some(agents::SECTION)),
                "Free fixture must not offer Agents"
            );
        }
        RealCase::LicensedAgents => {
            let page = agents::page_id(&content);
            assert!(
                result
                    .nodes
                    .iter()
                    .any(|n| n.id.is_under(&page) && n.frame.width > 0 && n.frame.height > 0),
                "missing painted Licensed Agents page nodes"
            );
        }
    }
}

fn assert_pair(case: RealCase, dark: bool) {
    let target = case.target_section();
    let capture_1x = capture_case(case, dark, 1);
    let capture_2x = capture_case(case, dark, 2);

    assert_real_page_controls(&capture_1x, case);
    assert_real_page_controls(&capture_2x, case);
    assert_painted_selection(&capture_1x, target, dark, 1);
    assert_painted_selection(&capture_2x, target, dark, 2);

    let icon_1x: ObservedIcon = nav_node(&capture_1x, target)
        .icon
        .expect("observed icon at 1x");
    let icon_2x: ObservedIcon = nav_node(&capture_2x, target)
        .icon
        .expect("observed icon at 2x");
    assert_eq!(icon_1x.source, case.expected_source());
    assert_eq!(icon_2x.source, case.expected_source());
    if cfg!(target_os = "macos") && matches!(case.reference_icon(), ReferenceIcon::Glyph(_)) {
        // The macOS reference pins STIX Two Math for this glyph; the painter
        // must have resolved the same face, whose 817/1000 em advance at body
        // size is the proof. A moved fallback fails here with its width on it
        // instead of surfacing later as an identity mismatch.
        let advance = 817.0 / 1000.0 * f64::from(DesignValues::ICED_BODY_PX);
        for (scale, width) in [(1, icon_1x.bounds.width), (2, icon_2x.bounds.width)] {
            assert!(
                (width - advance).abs() < 0.01,
                "glyph fallback moved at {scale}x: advance {width} != STIX {advance}"
            );
        }
    }

    let row_1x = nav_node(&capture_1x, target).frame;
    let expected: RectF = expected_icon_window(row_1x, case.reference_icon());
    let grid: GridWindow = crop_grid(expected, VIEWPORT);
    check_alignment(icon_1x.bounds, icon_2x.bounds, expected, grid)
        .expect("observed icon placement must agree across scales and stay inside G");

    let ref_1x = render_reference_crop(case.reference_icon(), VIEWPORT, expected, grid, dark, 1);
    let ref_2x = render_reference_crop(case.reference_icon(), VIEWPORT, expected, grid, dark, 2);

    compare_identity(&capture_1x.image, grid, 1, &ref_1x, dark)
        .expect("1x icon identity must match independent Pro reference");
    compare_identity(&capture_2x.image, grid, 2, &ref_2x, dark)
        .expect("2x icon identity must match independent Pro reference");
    match case.reference_icon() {
        ReferenceIcon::Svg(_) => {
            compare_scale_consistency(&capture_1x.image, &capture_2x.image, grid, dark)
                .expect("1x and 2x icon crops must agree within AA bounds");
        }
        ReferenceIcon::Glyph(_) => {
            compare_glyph_scale_consistency(&capture_1x.image, &capture_2x.image, grid, dark)
                .expect("1x and 2x glyph crops must agree within hinter bounds");
        }
    }
}

#[rstest::rstest]
#[case::free_activate_light(RealCase::FreeActivate, false)]
#[case::free_activate_dark(RealCase::FreeActivate, true)]
#[case::licensed_agents_light(RealCase::LicensedAgents, false)]
#[case::licensed_agents_dark(RealCase::LicensedAgents, true)]
fn iced_real_page_capture(#[case] case: RealCase, #[case] dark: bool) {
    assert_pair(case, dark);
}

#[test]
fn iced_capture_identity_rejects_consistent_wrong_blank_and_wrong_source_real_captures() {
    let case = RealCase::LicensedAgents;
    let target = case.target_section();
    let base_1x = capture_case(case, false, 1);
    let base_2x = capture_case(case, false, 2);
    let row_1x = nav_node(&base_1x, target).frame;
    let expected = expected_icon_window(row_1x, case.reference_icon());
    let grid = crop_grid(expected, VIEWPORT);
    let ref_1x = render_reference_crop(case.reference_icon(), VIEWPORT, expected, grid, false, 1);
    let ref_2x = render_reference_crop(case.reference_icon(), VIEWPORT, expected, grid, false, 2);

    // Replace icon pixels in both scales with the same wrong solid rectangle,
    // preserving source metadata, RectF, selection, labels and background.
    let mut wrong_1x = base_1x.image.clone();
    let mut wrong_2x = base_2x.image.clone();
    masks::paint_wrong_bar(&mut wrong_1x, grid, 1, false);
    masks::paint_wrong_bar(&mut wrong_2x, grid, 2, false);
    assert!(
        compare_scale_consistency(&wrong_1x, &wrong_2x, grid, false).is_ok(),
        "consistent wrong shape passes cross-scale consistency"
    );
    assert!(
        compare_identity(&wrong_1x, grid, 1, &ref_1x, false).is_err(),
        "identity must reject wrong 1x icon"
    );
    assert!(
        compare_identity(&wrong_2x, grid, 2, &ref_2x, false).is_err(),
        "identity must reject wrong 2x icon"
    );

    // Blank icon crop leaves caption and selected background intact.
    let mut blank_1x = base_1x.image.clone();
    masks::clear_crop_to_fill(&mut blank_1x, grid, 1, false);
    assert!(
        compare_identity(&blank_1x, grid, 1, &ref_1x, false).is_err(),
        "identity must reject blank icon"
    );

    // Equal-mass, equal-extent detail substitution (vertical flip of real icon pixels).
    let mut flipped_1x = base_1x.image.clone();
    masks::flip_crop_vertically(&mut flipped_1x, grid, 1);
    assert!(
        compare_identity(&flipped_1x, grid, 1, &ref_1x, false).is_err(),
        "identity must reject equal-mass flipped icon detail"
    );

    // Wrong source metadata fails explicit source comparison.
    let wrong_source = ObservedIconSource::Glyph("⚿");
    assert_ne!(
        nav_node(&base_1x, target).icon.unwrap().source,
        wrong_source
    );
}

#[test]
fn iced_capture_shape_rejects_one_scale_translation_before_downsampling() {
    let case = RealCase::LicensedAgents;
    let target = case.target_section();
    let base_1x = capture_case(case, false, 1);
    let base_2x = capture_case(case, false, 2);
    let row_1x = nav_node(&base_1x, target).frame;
    let expected = expected_icon_window(row_1x, case.reference_icon());
    let grid = crop_grid(expected, VIEWPORT);
    let icon_1x = nav_node(&base_1x, target).icon.unwrap();
    let mut shifted_2x = nav_node(&base_2x, target).icon.unwrap();
    shifted_2x.bounds.x += 1.0;

    let err = check_alignment(icon_1x.bounds, shifted_2x.bounds, expected, grid);
    assert!(err.is_err(), "one-scale translation must fail alignment");
}
