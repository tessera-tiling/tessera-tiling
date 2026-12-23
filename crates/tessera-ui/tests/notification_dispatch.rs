// SPDX-License-Identifier: GPL-3.0-or-later
//! Notification dispatch through the public `Notifier` seam.
//!
//! `System` that succeeds never duplicates to the HUD, `System` that fails or is
//! absent falls back to the HUD with a visible localized error, and `Hud` never
//! reaches the system strategy. Strategies are fakes: no session bus, no window.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_settings::NotificationStyle;
use tessera_ui::hud::HudNotice;
use tessera_ui::notification::{
    NativeNotificationBackend, NativeNotificationProvider, NotificationAccess,
    NotificationAvailability,
};
use tessera_ui::toolkit::component::Tree;
use tessera_ui::tray::TrayActionCallback;
use tessera_ui::{NotificationError, NotificationStrategy, Notifier};

/// A strategy with a fixed outcome that counts every attempt it receives.
struct Fake {
    calls: Rc<Cell<usize>>,
    outcome: Result<(), NotificationError>,
}

impl Fake {
    fn new(outcome: Result<(), NotificationError>) -> (Rc<Self>, Rc<Cell<usize>>) {
        let calls = Rc::new(Cell::new(0));
        let fake = Rc::new(Self {
            calls: Rc::clone(&calls),
            outcome,
        });
        (fake, calls)
    }
}

impl NotificationStrategy for Fake {
    fn try_deliver(&self, _title: &str, _content: &HudNotice) -> Result<(), NotificationError> {
        self.calls.set(self.calls.get() + 1);
        self.outcome.clone()
    }
}

/// A HUD that keeps the summary line of every notice it is handed.
#[derive(Default)]
struct SummaryRecorder(RefCell<Vec<String>>);

impl NotificationStrategy for SummaryRecorder {
    fn try_deliver(&self, _title: &str, content: &HudNotice) -> Result<(), NotificationError> {
        self.0.borrow_mut().push(content.text.clone());
        Ok(())
    }
}

fn en() -> Localizer {
    Localizer::with_locale("en")
}

/// Builds a notifier and hands back the system and HUD attempt counters.
fn notifier(
    style: NotificationStyle,
    system: Result<(), NotificationError>,
    hud: Result<(), NotificationError>,
) -> (Notifier, Rc<Cell<usize>>, Rc<Cell<usize>>) {
    let (system, system_calls) = Fake::new(system);
    let (hud, hud_calls) = Fake::new(hud);
    (
        Notifier::with_strategies(style, system, hud),
        system_calls,
        hud_calls,
    )
}

/// Asserts that `error` renders as real prose in `en` and `pt-BR`, never as a raw catalog id.
fn assert_localized(error: &NotificationError, reason: Option<&str>) {
    let en = error.text(&Localizer::with_locale("en"));
    let pt = error.text(&Localizer::with_locale("pt-BR"));

    assert_ne!(en, pt, "the error must differ between en and pt-BR");
    for text in [&en, &pt] {
        assert!(!text.is_empty(), "the error must be visible");
        assert!(
            !text.contains(error.message_id().as_str()),
            "raw message id leaked: {text}"
        );
        assert!(
            !text.contains("{$") && !text.contains("{ $"),
            "unresolved Fluent placeholder: {text}"
        );
        if let Some(reason) = reason {
            assert!(text.contains(reason), "the reason must be shown: {text}");
        }
    }
}

#[test]
fn system_success_reaches_only_the_system_channel() {
    let (notifier, system, hud) = notifier(NotificationStyle::System, Ok(()), Ok(()));

    assert_eq!(notifier.try_notify("t", "b", &en()), Ok(None));
    assert!(
        notifier
            .try_notify_content("t", &HudNotice::from(String::from("b")), &en())
            .is_ok()
    );
    notifier.notify("t", "b", &en());

    assert_eq!(system.get(), 3, "every attempt goes to the system");
    assert_eq!(
        hud.get(),
        0,
        "a delivered system notification never reaches the HUD"
    );
}

#[test]
fn hud_style_never_calls_the_system_whatever_the_hud_outcome() {
    let (notifier, system, hud) = notifier(NotificationStyle::Hud, Ok(()), Ok(()));
    assert_eq!(notifier.try_notify("t", "b", &en()), Ok(None));
    assert!(
        notifier
            .try_notify_content("t", &HudNotice::from(String::from("b")), &en())
            .is_ok()
    );
    notifier.notify("t", "b", &en());
    assert_eq!(system.get(), 0);
    assert_eq!(hud.get(), 3);

    let (notifier, system, hud) = notifier_hud_down();
    assert_eq!(
        notifier.try_notify("t", "b", &en()),
        Err(NotificationError::HudUnavailable),
        "a dead HUD is reported, not rescued by the system channel"
    );
    assert!(
        notifier
            .try_notify_content("t", &HudNotice::from(String::from("b")), &en())
            .is_err()
    );
    assert_eq!(system.get(), 0, "Hud must never fall back to the system");
    assert_eq!(hud.get(), 2);
}

fn notifier_hud_down() -> (Notifier, Rc<Cell<usize>>, Rc<Cell<usize>>) {
    notifier(
        NotificationStyle::Hud,
        Ok(()),
        Err(NotificationError::HudUnavailable),
    )
}

#[test]
fn a_failing_or_absent_system_falls_back_to_the_hud_with_a_localized_error() {
    let failures = [
        (
            NotificationError::DeliveryFailed("bus down".into()),
            Some("bus down"),
        ),
        (NotificationError::UnsupportedPlatform, None),
    ];

    for (failure, reason) in failures {
        let (notifier, system, hud) =
            notifier(NotificationStyle::System, Err(failure.clone()), Ok(()));

        let surfaced = notifier.try_notify("t", "b", &en());
        assert_eq!(
            surfaced,
            Ok(Some(failure.clone())),
            "the failure is carried out"
        );
        assert_eq!(system.get(), 1);
        assert_eq!(hud.get(), 1, "the HUD catches the message exactly once");

        assert_localized(&failure, reason);
    }
}

#[test]
fn deliver_falls_back_once_when_the_system_fails() {
    let (notifier, system, hud) = notifier(
        NotificationStyle::System,
        Err(NotificationError::UnsupportedPlatform),
        Ok(()),
    );

    assert!(
        notifier
            .try_notify_content("t", &HudNotice::from(String::from("b")), &en())
            .is_ok(),
        "the HUD reached the user"
    );
    assert_eq!((system.get(), hud.get()), (1, 1));
}

#[test]
fn both_channels_down_surface_the_system_error_localized() {
    let system_error = NotificationError::DeliveryFailed("no session bus".into());
    let (notifier, system, hud) = notifier(
        NotificationStyle::System,
        Err(system_error.clone()),
        Err(NotificationError::HudUnavailable),
    );

    assert_eq!(
        notifier.try_notify("t", "b", &en()),
        Err(system_error.clone())
    );
    assert_eq!((system.get(), hud.get()), (1, 1));
    assert_localized(&system_error, Some("no session bus"));
}

#[test]
fn set_style_moves_the_dispatch_target_and_reports_it() {
    let (mut notifier, system, hud) = notifier(NotificationStyle::System, Ok(()), Ok(()));
    assert_eq!(notifier.style(), NotificationStyle::System);

    notifier.notify("t", "b", &en());
    assert_eq!((system.get(), hud.get()), (1, 0));

    notifier.set_style(NotificationStyle::Hud);
    assert_eq!(notifier.style(), NotificationStyle::Hud);
    notifier.notify("t", "b", &en());
    assert_eq!(
        (system.get(), hud.get()),
        (1, 1),
        "the old target is left alone"
    );

    notifier.set_style(NotificationStyle::System);
    notifier.notify("t", "b", &en());
    assert_eq!((system.get(), hud.get()), (2, 1));
}

#[test]
fn a_refusal_reaches_the_hud_in_the_language_of_the_caller() {
    let portuguese = Localizer::with_locale("pt-BR");
    let hud = Rc::new(SummaryRecorder::default());
    let (system, _) = Fake::new(Err(NotificationError::PermissionDenied));
    let notifier = Notifier::with_strategies(NotificationStyle::System, system, hud.clone());

    assert_eq!(
        notifier.try_notify("t", "b", &portuguese),
        Ok(Some(NotificationError::PermissionDenied))
    );

    let words = NotificationError::PermissionDenied.text(&portuguese);
    assert_ne!(words, NotificationError::PermissionDenied.text(&en()));
    assert_eq!(*hud.0.borrow(), [format!("b\n{words}")]);
}

#[test]
fn notice_actions_survive_a_system_refusal() {
    use tessera_ui::{
        hud::{Hud, NoticeAction, texts},
        toolkit::component::TextRef,
        tray::TrayAction::*,
    };
    struct Capture(RefCell<Vec<HudNotice>>, Result<(), NotificationError>);
    impl NotificationStrategy for Capture {
        fn try_deliver(&self, _: &str, notice: &HudNotice) -> Result<(), NotificationError> {
            self.0.borrow_mut().push(notice.clone());
            self.1.clone()
        }
    }
    let system = Rc::new(Capture(
        RefCell::default(),
        Err(NotificationError::PermissionDenied),
    ));
    let hud = Rc::new(Capture(RefCell::default(), Ok(())));
    let notice = HudNotice::from("Problem".to_owned()).with_actions(
        NoticeAction {
            label: TextRef::verbatim("Open"),
            action: OpenPreferences,
        },
        Some(NoticeAction {
            label: TextRef::verbatim("Copy"),
            action: CopyReport,
        }),
        &en(),
    );
    let notifier =
        Notifier::with_strategies(NotificationStyle::System, system.clone(), hud.clone());
    assert_eq!(
        notifier.try_notify_content("App", &notice, &en()),
        Ok(Some(NotificationError::PermissionDenied))
    );
    assert_eq!(system.0.borrow()[0].actions, notice.actions);
    let card = Hud::tree(&hud.0.borrow()[0]);
    assert_eq!(card.root().action, Some(OpenPreferences));
    assert!(texts(&card, &en()).last().unwrap().1.ends_with(
        "
Open"
    ));
}

#[test]
fn problem_notice_does_not_prompt() {
    struct Unasked;
    impl NotificationStrategy for Unasked {
        fn access(&self) -> tessera_ui::notification::NotificationAccess {
            tessera_ui::notification::NotificationAccess::NotDetermined
        }
        fn try_deliver(&self, _: &str, _: &HudNotice) -> Result<(), NotificationError> {
            panic!("prompt")
        }
    }
    let hud = Rc::new(SummaryRecorder::default());
    let notifier =
        Notifier::with_strategies(NotificationStyle::System, Rc::new(Unasked), hud.clone());
    let mut content = HudNotice::from("problem");
    content.unasked = true;
    notifier
        .try_notify_content("", &content, &Localizer::with_locale("en"))
        .unwrap();
    assert_eq!(&*hud.0.borrow(), &["problem"]);
}

/// Only a notice that nobody asked for stays off the system channel, and only while the system
/// would answer it with the question about the permission.
#[rstest::rstest]
#[case::problem_before_the_question(NotificationAccess::NotDetermined, true, 0)]
#[case::answer_before_the_question(NotificationAccess::NotDetermined, false, 1)]
#[case::problem_once_granted(NotificationAccess::Granted, true, 1)]
fn the_system_takes_a_problem_notice_only_once_it_may_show_it(
    #[case] access: NotificationAccess,
    #[case] unasked: bool,
    #[case] posts: usize,
) {
    /// A native backend with a fixed access that counts its posts.
    struct Backend(
        NotificationAccess,
        std::sync::Arc<std::sync::atomic::AtomicUsize>,
    );
    impl NativeNotificationBackend for Backend {
        fn availability(&self) -> NotificationAvailability {
            NotificationAvailability::Available
        }
        fn access(&self) -> NotificationAccess {
            self.0
        }
        fn post(
            &self,
            _: &Tree,
            _: &Localizer,
            _: TrayActionCallback,
        ) -> Result<(), NotificationError> {
            self.1.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(())
        }
    }
    let posted = std::sync::Arc::default();
    let backend = Backend(access, std::sync::Arc::clone(&posted));
    let system = NativeNotificationProvider::with_backend(std::sync::Arc::new(backend));
    assert_eq!(system.access(), access);
    let card = Rc::new(SummaryRecorder::default());
    let notifier =
        Notifier::with_strategies(NotificationStyle::System, Rc::new(system), card.clone());
    let mut notice = HudNotice::from("words");
    notice.unasked = unasked;
    assert_eq!(notifier.try_notify_content("App", &notice, &en()), Ok(None));
    assert_eq!(posted.load(std::sync::atomic::Ordering::SeqCst), posts);
    let shown: &[&str] = if posts == 0 { &["words"] } else { &[] };
    assert_eq!(*card.0.borrow(), shown);
}
