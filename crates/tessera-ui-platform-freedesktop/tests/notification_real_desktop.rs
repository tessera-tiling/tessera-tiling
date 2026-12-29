// SPDX-License-Identifier: GPL-3.0-or-later
//! Exercises the real desktop's notification service on a disposable session.
#![cfg(target_os = "linux")]

use std::sync::{mpsc, Arc};
use std::time::Duration;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::hud::{HudNotice, HudPictureSource, NoticeAction};
use tessera_ui::preferences::SwapAnswer;
use tessera_ui::toolkit::component::{Level, TextRef};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::tray::TrayAction;
use tessera_ui::NotificationStrategy;
use tessera_ui_platform_freedesktop::system_notification_provider;

#[test]
#[ignore = "needs a disposable desktop and its real notification service"]
fn real_desktop_swap_offer_never_activates_without_a_press() {
    assert_eq!(
        std::env::var("TESSERA_DISPOSABLE_DESKTOP").as_deref(),
        Ok("1")
    );
    let (send, received) = mpsc::channel();
    let provider = system_notification_provider(&DrawnValues::DEFAULT).with_callback(Arc::new(
        move |action| {
            let _ = send.send(action);
        },
    ));
    let mut offer = HudNotice::told(Level::Info, "These windows do not fit").with_actions(
        NoticeAction {
            label: TextRef::verbatim("Apply"),
            action: TrayAction::AnswerSwap {
                id: "desktop-offer".into(),
                answer: SwapAnswer::Apply,
            },
        },
        Some(NoticeAction {
            label: TextRef::verbatim("Dismiss"),
            action: TrayAction::AnswerSwap {
                id: "desktop-offer".into(),
                answer: SwapAnswer::Dismiss,
            },
        }),
        &Localizer::with_locale("en"),
    );
    offer.body_action = false;
    offer.unasked = true;
    offer.hold_longer = true;
    offer.comparison = Some((
        HudPictureSource::BuiltIn(LayoutId::Tall),
        HudPictureSource::BuiltIn(LayoutId::Wide),
    ));
    provider
        .try_deliver("Tessera swap evidence", &offer)
        .expect("the real desktop service accepted the offer");
    println!("swap offer delivered; waiting for unsolicited activation");
    assert!(
        matches!(
            received.recv_timeout(Duration::from_secs(5)),
            Err(mpsc::RecvTimeoutError::Timeout)
        ),
        "the offer activated without a press"
    );
}
