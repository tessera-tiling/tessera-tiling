// SPDX-License-Identifier: GPL-3.0-or-later
//! Which channel a notice takes on this system: the card, or a stand-in for the message centre of
//! macOS. The stand-in answers for macOS, so no case asks for a permission.
//!
//! Red when the wrong channel shows the notice, when the card does not say why macOS refused it,
//! when a button or the text runs another action, or when a card without motion is not complete in
//! its first frame.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex, mpsc};

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSImageView, NSView, NSWindow};
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_settings::NotificationStyle;
use tessera_ui::hud::{Hud, HudNotice, NoticeAction};
use tessera_ui::toolkit::component::{Level, TextRef, Tree};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::tray::{notification_actions, notification_text};
use tessera_ui::tray::{TrayAction, TrayActionCallback};
use tessera_ui::{
    HudNotificationStrategy, NativeNotificationBackend, NativeNotificationProvider,
    NotificationAvailability, NotificationError, Notifier,
};
use tessera_ui_macos::{AppKitHudSurface, set_reduce_motion_for_test};
use tessera_ui_test_support::assert_eq;
use tessera_ui_test_support::macos::thumbnail::pixels;

use crate::common::{
    activations, collect, find_text, make_invisible, shown_cards, spin, spin_for, titled,
};
use crate::mac_hud::main_area;

/// What the stand-in got: the texts, the buttons, what a click on the text runs and where the
/// answer goes.
struct Posted {
    texts: (String, String),
    buttons: Vec<(String, TrayAction)>,
    body: Option<TrayAction>,
    answer: TrayActionCallback,
}

#[derive(Clone, Default)]
struct Centre {
    refuses: Option<NotificationError>,
    posted: Arc<Mutex<Vec<Posted>>>,
}

impl NativeNotificationBackend for Centre {
    fn availability(&self) -> NotificationAvailability {
        self.refuses
            .clone()
            .map_or(NotificationAvailability::Available, |reason| {
                NotificationAvailability::Unavailable { reason }
            })
    }

    fn post(
        &self,
        tree: &Tree,
        localizer: &Localizer,
        answer: TrayActionCallback,
    ) -> Result<(), NotificationError> {
        if let Some(reason) = &self.refuses {
            return Err(reason.clone());
        }
        self.posted.lock().unwrap().push(Posted {
            texts: notification_text(tree, localizer).expect("a notification"),
            buttons: notification_actions(tree, localizer),
            body: tree.root().action.clone(),
            answer,
        });
        Ok(())
    }
}

/// Both channels of a session, and the actions that a press on either sends.
struct Channels {
    centre: Centre,
    notifier: Notifier,
    ran: mpsc::Receiver<TrayAction>,
    hud: Rc<RefCell<Option<Hud>>>,
}

impl Channels {
    fn new(style: NotificationStyle, refuses: Option<NotificationError>) -> Self {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        let (sent, ran) = mpsc::channel();
        let callback: TrayActionCallback = Arc::new(move |action| sent.send(action).unwrap());
        let centre = Centre {
            refuses,
            posted: Arc::default(),
        };
        let hud = Rc::new(RefCell::new(Some(Hud::from_surface(Box::new(surface())))));
        let area = main_area(mtm);
        let notifier = Notifier::with_strategies(
            style,
            Rc::new(
                NativeNotificationProvider::with_backend(Arc::new(centre.clone()))
                    .with_callback(callback.clone()),
            ),
            Rc::new(
                HudNotificationStrategy::new(Rc::clone(&hud), move || Some(area))
                    .with_callback(callback),
            ),
        );
        Self {
            centre,
            notifier,
            ran,
            hud,
        }
    }

    /// Delivers `notice` and returns the card, when one shows.
    fn deliver(&self, notice: &HudNotice) -> Option<Retained<NSWindow>> {
        let _ = self
            .notifier
            .try_notify_content("Tessera", notice, &english())
            .expect("one of the channels shows the notice");
        let card = card();
        if let Some(card) = &card {
            make_invisible(card);
        }
        spin();
        card
    }
}

impl Drop for Channels {
    fn drop(&mut self) {
        if let Some(hud) = self.hud.borrow().as_ref() {
            hud.destroy();
        }
    }
}

fn english() -> Localizer {
    Localizer::with_locale("en")
}

fn surface() -> AppKitHudSurface {
    AppKitHudSurface::new(
        tessera_ui::preferences::HUD_TIMEOUT,
        Arc::new(english()),
        DrawnValues::DEFAULT,
    )
}

fn card() -> Option<Retained<NSWindow>> {
    let mtm = MainThreadMarker::new().expect("runner must own the main thread");
    shown_cards(mtm).into_iter().next()
}

fn content(card: &NSWindow) -> Retained<NSView> {
    card.contentView().expect("the card has content")
}

/// The notice behind "Send a test notification".
fn test_notice() -> HudNotice {
    HudNotice::told(Level::Info, english().text("ui-test-notification-message"))
}

fn two_buttons() -> HudNotice {
    let button = |label: &str, action| NoticeAction {
        label: TextRef::verbatim(label),
        action,
    };
    HudNotice::told(Level::Info, "Two answers").with_actions(
        button("Preferences", TrayAction::OpenPreferences),
        Some(button("Report", TrayAction::CopyReport)),
        &english(),
    )
}

fn start() {
    let mtm = MainThreadMarker::new().expect("runner must own the main thread");
    NSApplication::sharedApplication(mtm)
        .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
}

/// The chosen channel shows the notice alone. A refusal of macOS brings the card, with the reason.
pub fn each_channel_shows_its_notice() {
    start();
    let text = english().text("ui-test-notification-message");

    let channels = Channels::new(NotificationStyle::Hud, None);
    let card = channels.deliver(&test_notice()).expect("the card");
    assert!(find_text(&content(&card), &text).is_some(), "{text}");
    assert!(
        channels.centre.posted.lock().unwrap().is_empty(),
        "the message centre got a notice meant for the card"
    );
    drop(channels);

    let channels = Channels::new(NotificationStyle::System, None);
    assert!(
        channels.deliver(&test_notice()).is_none(),
        "the card repeats a notice that the message centre shows"
    );
    {
        let posted = channels.centre.posted.lock().unwrap();
        assert_eq!(posted.len(), 1);
        assert_eq!(posted[0].texts, ("Tessera".to_owned(), text.clone()));
    }
    drop(channels);

    for reason in [
        NotificationError::NoAppBundle,
        NotificationError::PermissionDenied,
    ] {
        let channels = Channels::new(NotificationStyle::System, Some(reason.clone()));
        let card = channels.deliver(&test_notice()).expect("the card");
        let mut labels = Vec::<Retained<objc2_app_kit::NSTextField>>::new();
        collect(&content(&card), &mut labels);
        let shown = labels
            .iter()
            .map(|label| label.stringValue().to_string())
            .collect::<Vec<_>>()
            .join("\n");
        for wanted in [&text, &reason.text(&english())] {
            assert!(
                shown.contains(wanted.as_str()),
                "{shown:?} lacks {wanted:?}"
            );
        }
    }
}

/// Each button, and a click on the text of a system notice, runs its own action. The program does
/// not come forward for it. The click on the text of a card is in `hud_notice_press`.
pub fn both_buttons_answer_on_both_channels() {
    start();
    let answers = [
        ("Preferences", TrayAction::OpenPreferences),
        ("Report", TrayAction::CopyReport),
    ];

    let channels = Channels::new(NotificationStyle::System, None);
    assert!(channels.deliver(&two_buttons()).is_none());
    {
        let posted = channels.centre.posted.lock().unwrap();
        let [posted] = posted.as_slice() else {
            panic!("the message centre got {} notices", posted.len());
        };
        assert_eq!(
            posted.buttons,
            answers
                .clone()
                .map(|(label, action)| (label.to_owned(), action))
        );
        for (_, action) in &posted.buttons {
            (posted.answer)(action.clone());
            assert_eq!(channels.ran.try_recv().as_ref(), Ok(action));
        }
        assert_eq!(posted.body, Some(TrayAction::OpenPreferences));
    }
    drop(channels);

    let asked = activations();
    for (label, action) in answers {
        let channels = Channels::new(NotificationStyle::Hud, None);
        let card = channels.deliver(&two_buttons()).expect("the card");
        let button = titled(&content(&card), label).expect("the button of the card");
        // SAFETY: the button belongs to the card of this test, on the main thread.
        unsafe { button.performClick(None) };
        spin();
        assert_eq!(channels.ran.try_recv(), Ok(action));
        assert!(channels.ran.try_recv().is_err(), "{label} ran twice");
        assert!(!card.isKeyWindow(), "{label} took the keyboard");
    }
    assert_eq!(activations(), asked, "a press brought the program forward");
}

/// The setting changes while the program runs: the next card of the same surface stands complete in
/// its first frame, and its layout picture is the same half a second later.
pub fn less_motion_takes_effect_on_the_next_card() {
    use tessera_ui::HudSurface;
    start();
    let mtm = MainThreadMarker::new().expect("runner must own the main thread");
    let hud = surface();
    hud.place_within(main_area(mtm));
    let notice = HudNotice::layout_card(LayoutId::Tall, Some("DP-2"), Some(6), &english());
    let moves = |card: &NSWindow| {
        content(card)
            .layer()
            .and_then(|layer| layer.animationKeys())
            .is_some_and(|keys| !keys.is_empty())
    };
    let show = || {
        hud.show(&Hud::tree(&notice));
        card().expect("the card")
    };

    set_reduce_motion_for_test(Some(false));
    let first = show();
    assert!(moves(&first), "the card has no motion to leave out");
    make_invisible(&first);
    hud.destroy();

    set_reduce_motion_for_test(Some(true));
    let next = show();
    assert!(!moves(&next), "the card still fades in");
    assert_eq!(next.alphaValue(), 1.0, "the first frame is see-through");
    make_invisible(&next);
    let picture = || {
        let mut found = Vec::<Retained<NSImageView>>::new();
        collect(&content(&next), &mut found);
        found
            .iter()
            .filter(|view| !view.isHiddenOrHasHiddenAncestor())
            .filter_map(|view| view.image())
            .map(|image| pixels(&image))
            .collect::<Vec<_>>()
    };
    let at_once = picture();
    assert!(
        at_once
            .iter()
            .any(|pixels| pixels.iter().any(|pixel| pixel[3] > 0)),
        "the first frame has no layout picture"
    );
    spin_for(0.5);
    assert_eq!(picture(), at_once, "the layout picture moves");
    hud.destroy();
    set_reduce_motion_for_test(None);
}
