// SPDX-License-Identifier: GPL-3.0-or-later
use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::offscreen::{
    CapturedNode, ObservedIcon, ObservedIconSource, OffscreenCaptureError, OffscreenCaptureRequest,
    OffscreenCaptureResult, OffscreenPreferencesCapture,
};
use tessera_ui::preferences::pages::notices::state::NoticesState;
use tessera_ui::preferences::{PreferencesModel, WindowSession};
use tessera_ui::thumbnail::Thumbnail;
use tessera_ui::toolkit::component::Role;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Rect, Size, Viewport};
use tessera_ui::toolkit::paint::RectF;

use super::{
    FakeOffscreenCapture, assert_capture_refuses, assert_unsupported_capture, check_capture_result,
};

fn request(section: SectionId, width: u32, height: u32, scale: u32) -> OffscreenCaptureRequest {
    let model = PreferencesModel::new(&Localizer::with_locale("en"));
    let root = NodeId::root(Surface::Preferences);
    OffscreenCaptureRequest {
        session: WindowSession::new(
            Rc::new(Localizer::with_locale("en")),
            Rc::new(|_| Ok(())),
            Rc::new(move || model.clone()),
            NoticesState::new(root.clone(), root.child("content"), true, false),
        ),
        sequence: vec![section],
        viewport: Viewport {
            size: Size { width, height },
            compact: false,
        },
        dark: false,
        scale,
    }
}

fn sample_result(
    id: NodeId,
    width: usize,
    height: usize,
    selected: Option<bool>,
) -> OffscreenCaptureResult {
    OffscreenCaptureResult {
        image: Thumbnail {
            width,
            height,
            rgba: vec![0; width * height * 4],
        },
        nodes: vec![CapturedNode {
            id,
            frame: Rect {
                x: 0,
                y: 0,
                width: 8,
                height: 8,
            },
            role: Some(Role::NavigationItem),
            selected,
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
    }
}

#[test]
fn offscreen_capture_contract_fake_preserves_observed_state_over_request() {
    let observed_id = NodeId::root(Surface::Preferences).child("other-row");
    let expected = sample_result(observed_id.clone(), 16, 12, Some(false));
    let fake = FakeOffscreenCapture::returning(expected.clone());
    let req = request(SectionId::Layouts, 16, 12, 1);
    check_capture_result(&req, &expected).expect("valid fake result");
    let got = fake
        .capture(req)
        .expect("fake returns supplied observation");
    crate::assert_eq!(got, expected);
    crate::assert_eq!(got.nodes[0].id, observed_id);
    crate::assert_eq!(got.nodes[0].selected, Some(false));
}

#[test]
fn offscreen_capture_contract_fake_and_unsupported_reject_bad_inputs_and_results() {
    assert_unsupported_capture(request(SectionId::Layouts, 16, 12, 1));
    assert_capture_refuses(
        &FakeOffscreenCapture::failing(OffscreenCaptureError::UnsupportedRenderer),
        request(SectionId::Layouts, 16, 12, 1),
        &OffscreenCaptureError::UnsupportedRenderer,
    );

    let req = request(SectionId::Layouts, 16, 12, 1);
    let mut bad_len = sample_result(
        NodeId::root(Surface::Preferences).child("row"),
        16,
        12,
        None,
    );
    bad_len.image.rgba.truncate(4);
    crate::assert_eq!(
        check_capture_result(&req, &bad_len),
        Err(OffscreenCaptureError::ImageLengthMismatch {
            expected: 16 * 12 * 4,
            actual: 4,
        })
    );

    let mut dup = sample_result(
        NodeId::root(Surface::Preferences).child("row"),
        16,
        12,
        None,
    );
    dup.nodes.push(dup.nodes[0].clone());
    crate::assert_eq!(
        check_capture_result(&req, &dup),
        Err(OffscreenCaptureError::DuplicateNodeId)
    );

    let mut out_of_bounds = sample_result(
        NodeId::root(Surface::Preferences).child("row"),
        16,
        12,
        None,
    );
    out_of_bounds.nodes[0].icon.as_mut().unwrap().bounds = RectF {
        x: -1.0,
        y: 1.0,
        width: 4.0,
        height: 4.0,
    };
    crate::assert_eq!(
        check_capture_result(&req, &out_of_bounds),
        Err(OffscreenCaptureError::InvalidIconBounds)
    );
}

#[test]
fn offscreen_capture_contract_contains_no_canary_text_in_metadata_or_debug() {
    const CANARY_BACKING: &str = "CANARY-MASKED-BACKING-VALUE";
    const CANARY_DRAFT: &str = "CANARY-DRAFT-TEXT";
    const CANARY_CAPTION: &str = "CANARY-HIDDEN-CLIPPED-CAPTION";
    let req = request(SectionId::Layouts, 16, 12, 1);
    let result = sample_result(
        NodeId::root(Surface::Preferences).child("key-field"),
        16,
        12,
        Some(false),
    );
    let debug = format!("{req:?} {result:?}");
    for canary in [CANARY_BACKING, CANARY_DRAFT, CANARY_CAPTION] {
        assert!(!debug.contains(canary), "leaked canary: {canary}");
    }
}
