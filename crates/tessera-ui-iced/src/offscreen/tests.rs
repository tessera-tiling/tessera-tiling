// SPDX-License-Identifier: GPL-3.0-or-later
use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::offscreen::{
    OffscreenCaptureError, OffscreenCaptureRequest, OffscreenPreferencesCapture,
};
use tessera_ui::preferences::pages::nav;
use tessera_ui::preferences::pages::notices::state::NoticesState;
use tessera_ui::preferences::{PreferencesModel, WindowSession};
use tessera_ui::toolkit::layout::{Size, Viewport};
use tessera_ui_test_support::assert_eq;
use tessera_ui_test_support::conformance::assert_only_selected;
use tessera_ui_test_support::conformance::offscreen::check_capture_result;

use super::IcedOffscreenCapture;
use crate::preferences::{content_id, window_id};

fn request(
    model: PreferencesModel,
    sequence: Vec<SectionId>,
    width: u32,
    height: u32,
    dark: bool,
    scale: u32,
) -> OffscreenCaptureRequest {
    let session = WindowSession::new(
        Rc::new(Localizer::with_locale("en")),
        Rc::new(|_| Ok(())),
        Rc::new(move || model.clone()),
        NoticesState::new(window_id(), content_id(), true, false),
    );
    OffscreenCaptureRequest {
        session,
        sequence,
        viewport: Viewport {
            size: Size { width, height },
            compact: false,
        },
        dark,
        scale,
    }
}

#[test]
fn offscreen_capture_adapter_opens_sequence_and_returns_pixels_and_selection() {
    let model = PreferencesModel::new(&Localizer::with_locale("en"));
    let req = request(
        model.clone(),
        vec![SectionId::Layouts, SectionId::About],
        1120,
        780,
        false,
        1,
    );
    let result = IcedOffscreenCapture
        .capture(req)
        .expect("capture succeeds without a display");
    check_capture_result(
        &request(
            model,
            vec![SectionId::Layouts, SectionId::About],
            1120,
            780,
            false,
            1,
        ),
        &result,
    )
    .expect("result conforms");
    assert_eq!(result.image.width, 1120);
    assert_eq!(result.image.height, 780);
    assert_eq!(result.image.rgba.len(), 1120 * 780 * 4);
    assert_only_selected(
        SectionId::About,
        result.nodes.iter().filter_map(|node| {
            let section = nav::section_of(&node.id)?;
            Some((section, node.selected.unwrap_or(false)))
        }),
    );
}

#[test]
fn offscreen_capture_adapter_supports_2x_and_rejects_invalid_requests() {
    let model = PreferencesModel::new(&Localizer::with_locale("en"));
    let result = IcedOffscreenCapture
        .capture(request(
            model.clone(),
            vec![SectionId::Layouts],
            1120,
            780,
            true,
            2,
        ))
        .expect("2x dark capture succeeds");
    assert_eq!(result.image.width, 2240);
    assert_eq!(result.image.height, 1560);
    assert_eq!(result.image.rgba.len(), 2240 * 1560 * 4);

    assert_eq!(
        IcedOffscreenCapture.capture(request(model.clone(), Vec::new(), 1120, 780, false, 1)),
        Err(OffscreenCaptureError::EmptySequence)
    );
    assert_eq!(
        IcedOffscreenCapture.capture(request(model, vec![SectionId::Layouts], 0, 780, false, 1)),
        Err(OffscreenCaptureError::InvalidViewport {
            width: 0,
            height: 780,
        })
    );
}

#[test]
fn offscreen_capture_adapter_never_exports_control_text_or_canaries() {
    const CANARY_BACKING: &str = "CANARY-SECRET-BACKING-TEXT";
    const CANARY_HIDDEN: &str = "CANARY-HIDDEN-CLIPPED-TEXT";
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.general.accent_color = CANARY_BACKING.to_owned();
    model.general.window_margins = false;
    let result = IcedOffscreenCapture
        .capture(request(
            model,
            vec![SectionId::Application],
            1120,
            780,
            false,
            1,
        ))
        .expect("capture succeeds");
    let debug = format!("{:?}", result.nodes);
    for canary in [CANARY_BACKING, CANARY_HIDDEN] {
        assert!(
            !debug.contains(canary),
            "canary leaked into node metadata: {canary}"
        );
    }
}
