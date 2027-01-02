// SPDX-License-Identifier: GPL-3.0-or-later
use std::rc::Rc;

use tessera_i18n::Localizer;

use super::*;
use crate::preferences::PreferencesModel;
use crate::preferences::navigation::{
    ContributedSection, NavGroup, SectionAnchors, SectionDescriptor,
};
use crate::preferences::pages::notices::state::NoticesState;
use crate::toolkit::id::Surface;
use crate::toolkit::layout::Size;

fn session(model: PreferencesModel) -> WindowSession {
    let root = NodeId::root(Surface::Preferences);
    WindowSession::new(
        Rc::new(Localizer::with_locale("en")),
        Rc::new(|_| Ok(())),
        Rc::new(move || model.clone()),
        NoticesState::new(root.clone(), root.child("content"), true, false),
    )
}

fn viewport(width: u32, height: u32) -> Viewport {
    Viewport {
        size: Size { width, height },
        compact: false,
    }
}

fn base_request(
    sequence: Vec<SectionId>,
    viewport: Viewport,
    scale: u32,
) -> OffscreenCaptureRequest {
    let model = PreferencesModel::new(&Localizer::with_locale("en"));
    OffscreenCaptureRequest {
        session: session(model),
        sequence,
        viewport,
        dark: false,
        scale,
    }
}

static UNREGISTERED_DESCRIPTOR: SectionDescriptor = SectionDescriptor {
    id: SectionId::Contributed(ContributedSection::of(&UNREGISTERED_DESCRIPTOR)),
    slug: "offscreen-unregistered-test",
    title_id: tessera_i18n::ids::UI_TAB_APPLICATION,
    heading_id: None,
    header_description_id: tessera_i18n::ids::UI_HEADER_DESC_APPLICATION,
    icon_name: "app.tesseratiling.Tessera-about-symbolic",
    glyph: Some("?"),
    group: NavGroup::Footer,
    anchors: SectionAnchors::Controls(&[]),
    requires: None,
    offered: |_| true,
};

#[test]
fn offscreen_capture_contract_rejects_invalid_requests() {
    let empty = base_request(Vec::new(), viewport(100, 80), 1);
    assert_eq!(
        validate_request(&empty),
        Err(OffscreenCaptureError::EmptySequence)
    );

    let zero_w = base_request(vec![SectionId::Layouts], viewport(0, 80), 1);
    assert_eq!(
        validate_request(&zero_w),
        Err(OffscreenCaptureError::InvalidViewport {
            width: 0,
            height: 80
        })
    );

    let bad_scale = base_request(vec![SectionId::Layouts], viewport(100, 80), 3);
    assert_eq!(
        validate_request(&bad_scale),
        Err(OffscreenCaptureError::InvalidScale { scale: 3 })
    );

    let overflow = base_request(vec![SectionId::Layouts], viewport(u32::MAX, 2), 2);
    assert_eq!(
        validate_request(&overflow),
        Err(OffscreenCaptureError::DimensionOverflow)
    );

    let unregistered = base_request(vec![UNREGISTERED_DESCRIPTOR.id], viewport(100, 80), 1);
    assert_eq!(
        validate_request(&unregistered),
        Err(OffscreenCaptureError::UnregisteredSection {
            slug: "offscreen-unregistered-test"
        })
    );
}

#[test]
fn offscreen_capture_contract_rejects_unavailable_section() {
    static UNAVAILABLE_DESCRIPTOR: SectionDescriptor = SectionDescriptor {
        id: SectionId::Contributed(ContributedSection::of(&UNAVAILABLE_DESCRIPTOR)),
        slug: "offscreen-unavailable-test",
        title_id: tessera_i18n::ids::UI_TAB_APPLICATION,
        heading_id: None,
        header_description_id: tessera_i18n::ids::UI_HEADER_DESC_APPLICATION,
        icon_name: "app.tesseratiling.Tessera-about-symbolic",
        glyph: Some("!"),
        group: NavGroup::Footer,
        anchors: SectionAnchors::Controls(&[]),
        requires: Some(crate::extension::Feature::CONFIG_SYNC),
        offered: |_| false,
    };
    let request = base_request(vec![UNAVAILABLE_DESCRIPTOR.id], viewport(100, 80), 1);
    assert!(matches!(
        validate_request(&request),
        Err(OffscreenCaptureError::UnregisteredSection { .. }
            | OffscreenCaptureError::UnavailableSection { .. })
    ));
}

#[test]
fn offscreen_capture_contract_unsupported_returns_explicit_error() {
    let request = base_request(vec![SectionId::Layouts], viewport(100, 80), 1);
    assert_eq!(
        UnsupportedOffscreenCapture.capture(request),
        Err(OffscreenCaptureError::UnsupportedCapability)
    );
}

#[test]
fn offscreen_capture_contract_validates_result_invariants() {
    let view = viewport(10, 8);
    let ok = OffscreenCaptureResult {
        image: Thumbnail {
            width: 20,
            height: 16,
            rgba: vec![0; 20 * 16 * 4],
        },
        nodes: vec![CapturedNode {
            id: NodeId::root(Surface::Preferences).child("nav"),
            frame: Rect {
                x: 0,
                y: 0,
                width: 10,
                height: 8,
            },
            role: Some(Role::NavigationItem),
            selected: Some(true),
            icon: Some(ObservedIcon {
                source: ObservedIconSource::Glyph("⚿"),
                bounds: RectF {
                    x: 1.0,
                    y: 1.0,
                    width: 4.0,
                    height: 4.0,
                },
            }),
        }],
    };
    assert_eq!(validate_result(view, 2, &ok), Ok(()));

    let mut bad_len = ok.clone();
    bad_len.image.rgba.pop();
    assert!(matches!(
        validate_result(view, 2, &bad_len),
        Err(OffscreenCaptureError::ImageLengthMismatch { .. })
    ));

    let mut dup = ok.clone();
    dup.nodes.push(ok.nodes[0].clone());
    assert_eq!(
        validate_result(view, 2, &dup),
        Err(OffscreenCaptureError::DuplicateNodeId)
    );

    let mut bad_icon = ok;
    bad_icon.nodes[0].icon.as_mut().unwrap().bounds = RectF {
        x: 8.0,
        y: 1.0,
        width: 4.0,
        height: 4.0,
    };
    assert_eq!(
        validate_result(view, 2, &bad_icon),
        Err(OffscreenCaptureError::InvalidIconBounds)
    );
}

#[test]
fn offscreen_capture_contract_debug_omits_session_state() {
    let request = base_request(vec![SectionId::Layouts], viewport(100, 80), 1);
    let rendered = format!("{request:?}");
    assert!(rendered.contains("OffscreenCaptureRequest"));
    assert!(rendered.contains("Layouts"));
    assert!(!rendered.contains("snapshot_provider"));
}
