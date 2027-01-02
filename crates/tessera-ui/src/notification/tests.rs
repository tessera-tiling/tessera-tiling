// SPDX-License-Identifier: GPL-3.0-or-later
use super::{NativeNotificationProvider, NotificationError, NotificationStrategy, Notifier};
use crate::hud::HudNotice;
use crate::toolkit::component::Level;
use std::cell::RefCell;
use std::rc::Rc;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_settings::NotificationStyle;

/// What a strategy was handed: title, detail, summary and layout of the content.
type Seen = (String, Option<String>, String, Option<LayoutId>);

/// The one fake strategy: records every delivery and either takes it or fails.
struct FakeStrategy {
    access: super::NotificationAccess,
    delivers: bool,
    seen: RefCell<Vec<Seen>>,
}

impl FakeStrategy {
    fn new(delivers: bool) -> Rc<Self> {
        Rc::new(Self {
            access: super::NotificationAccess::Granted,
            delivers,
            seen: RefCell::default(),
        })
    }

    fn calls(&self) -> usize {
        self.seen.borrow().len()
    }

    fn summaries(&self) -> Vec<String> {
        self.seen.borrow().iter().map(|s| s.2.clone()).collect()
    }
}

impl NotificationStrategy for FakeStrategy {
    fn access(&self) -> super::NotificationAccess {
        self.access
    }
    fn try_deliver(&self, _: &str, notice: &HudNotice) -> Result<(), NotificationError> {
        self.seen.borrow_mut().push((
            notice.title.clone().unwrap_or_else(|| notice.text.clone()),
            notice.detail.clone(),
            notice.text.clone(),
            notice.layout,
        ));
        if self.delivers {
            Ok(())
        } else {
            Err(NotificationError::DeliveryFailed("down".to_owned()))
        }
    }
}

#[test]
fn hud_preference_never_calls_system_strategy() {
    let (system, hud) = (FakeStrategy::new(true), FakeStrategy::new(true));
    Notifier::with_strategies(NotificationStyle::Hud, system.clone(), hud.clone()).notify(
        Level::Info,
        "Title",
        "Body",
        &Localizer::with_locale("en"),
    );

    assert_eq!(
        system.calls(),
        0,
        "HUD style must never call system strategy"
    );
    assert_eq!(hud.calls(), 1, "HUD style must deliver to HUD");
}

#[test]
fn system_preference_with_success_does_not_duplicate_to_hud() {
    let (system, hud) = (FakeStrategy::new(true), FakeStrategy::new(true));
    Notifier::with_strategies(NotificationStyle::System, system.clone(), hud.clone()).notify(
        Level::Info,
        "Title",
        "Body",
        &Localizer::with_locale("en"),
    );

    assert_eq!(system.calls(), 1, "system strategy must be called");
    assert_eq!(
        hud.calls(),
        0,
        "a delivered system notice must not reach the HUD"
    );
}

#[test]
fn a_failed_system_notice_is_shown_once_in_the_hud_with_the_refusal() {
    let failing_bus = FakeStrategy::new(false);
    let down = NotificationError::DeliveryFailed("down".to_owned());
    let balloon = NotificationError::DeliveryFailed("shell refused balloon".to_owned());
    let table: [(Rc<dyn NotificationStrategy>, NotificationError); 6] = [
        (failing_bus, down),
        // The macOS and Windows builds ship no native backend.
        (
            Rc::new(NativeNotificationProvider::default()),
            NotificationError::UnsupportedPlatform,
        ),
        (
            Rc::new(NativeNotificationProvider::unavailable(balloon.clone())),
            balloon,
        ),
        (
            Rc::new(NativeNotificationProvider::unavailable(
                NotificationError::NoAppBundle,
            )),
            NotificationError::NoAppBundle,
        ),
        (
            Rc::new(NativeNotificationProvider::unavailable(
                NotificationError::PermissionDenied,
            )),
            NotificationError::PermissionDenied,
        ),
        (
            Rc::new(NativeNotificationProvider::unavailable(
                NotificationError::PermissionPending,
            )),
            NotificationError::PermissionPending,
        ),
    ];

    let (en, pt) = (
        Localizer::with_locale("en"),
        Localizer::with_locale("pt-BR"),
    );
    for (system, failure) in table {
        let hud = FakeStrategy::new(true);
        let notifier = Notifier::with_strategies(NotificationStyle::System, system, hud.clone());

        let outcome = notifier.try_notify(Level::Info, "Tessera", "Body", &en);

        assert_eq!(
            outcome,
            Ok(Some(failure.clone())),
            "{failure:?} is carried out"
        );
        let shown = if failure.is_refusal() {
            format!("Body\n{}", failure.text(&en))
        } else {
            "Body".to_owned()
        };
        assert_eq!(hud.summaries(), [shown], "{failure:?}: once in the HUD");
        let (en_text, pt_text) = (failure.text(&en), failure.text(&pt));
        assert!(!en_text.is_empty() && !pt_text.is_empty());
        assert_ne!(en_text, pt_text, "{failure:?} must be localized");
    }
}

#[test]
fn a_refusal_notice_keeps_the_hud_layout_and_detail() {
    let en = Localizer::with_locale("en");
    let content = HudNotice::layout_card(LayoutId::Tall, Some("more"), None, &en);
    let (title, summary) = (content.title.clone().unwrap(), content.text.clone());
    let seen_with = |failure: NotificationError| {
        let hud = FakeStrategy::new(true);
        let system = NativeNotificationProvider::unavailable(failure);
        Notifier::with_strategies(NotificationStyle::System, Rc::new(system), hud.clone())
            .try_notify_content("T", &content, &Localizer::with_locale("en"))
            .expect("the HUD caught it");
        hud.seen.take()
    };

    let refusal = NotificationError::NoAppBundle;
    let words = refusal.text(&Localizer::with_locale("en"));
    assert_eq!(
        seen_with(refusal.clone()),
        [(
            title.clone(),
            Some(format!("more\n{words}")),
            format!("{summary}\n{words}"),
            Some(LayoutId::Tall)
        )]
    );
    assert_eq!(
        seen_with(NotificationError::DeliveryFailed("bus".into())),
        [(
            title,
            Some("more".to_owned()),
            summary,
            Some(LayoutId::Tall)
        )]
    );
}

#[test]
fn gate_follows_access() {
    use super::{NotificationAccess, NotificationGate};

    for (access, gate) in [
        (NotificationAccess::NotApplicable, NotificationGate::Post),
        (NotificationAccess::Granted, NotificationGate::Post),
        (NotificationAccess::NotDetermined, NotificationGate::Prompt),
        (
            NotificationAccess::Denied,
            NotificationGate::Refuse(NotificationError::PermissionDenied),
        ),
        (
            NotificationAccess::AlertsOff,
            NotificationGate::Refuse(NotificationError::PermissionDenied),
        ),
    ] {
        assert_eq!(access.gate(), gate, "{access:?}");
    }
    // The default access posts: a platform that asks nothing lets a failed add report
    // its own error.
    assert_eq!(NotificationAccess::default().gate(), NotificationGate::Post);

    // The transition the prompt starts: the user's answer ends it in a post or a refusal.
    assert_eq!(
        NotificationGate::Prompt.after_prompt(true),
        NotificationGate::Post
    );
    assert_eq!(
        NotificationGate::Prompt.after_prompt(false),
        NotificationGate::Refuse(NotificationError::PermissionDenied)
    );
}

#[test]
fn each_delivery_failure_maps_to_its_own_catalog_message() {
    let en = Localizer::with_locale("en");
    let pt = Localizer::with_locale("pt-BR");
    let cases = [
        (
            NotificationError::UnsupportedPlatform,
            tessera_i18n::ids::ERROR_NOTIFICATION_UNSUPPORTED_PLATFORM,
        ),
        (
            NotificationError::HudUnavailable,
            tessera_i18n::ids::ERROR_NOTIFICATION_HUD_UNAVAILABLE,
        ),
        (
            NotificationError::DeliveryFailed("connection refused".into()),
            tessera_i18n::ids::ERROR_NOTIFICATION_DELIVERY_FAILED,
        ),
    ];

    for (failure, id) in cases {
        assert_eq!(failure.message_id(), id);
        let (en_text, pt_text) = (failure.text(&en), failure.text(&pt));
        assert!(!en_text.is_empty() && !pt_text.is_empty());
        assert_ne!(en_text, pt_text, "{failure:?} must be localized");
    }
}

#[test]
fn welcome_press_uses_only_an_authorized_channel() {
    for message in [
        crate::hud::HudMessage::TilingLeftOff,
        crate::hud::HudMessage::FirstArrangement { key: "Alt+Shift+/" },
    ] {
        use super::NotificationAccess::*;
        let l = Localizer::with_locale("en");
        for (access, expected) in [(NotDetermined, (0, 1)), (Granted, (1, 0))] {
            let mut system = FakeStrategy::new(true);
            Rc::get_mut(&mut system).unwrap().access = access;
            let hud = FakeStrategy::new(true);
            let notice = HudNotice::new(message, &l);
            Notifier::with_strategies(NotificationStyle::System, system.clone(), hud.clone())
                .try_notify_content("Tessera", &notice, &l)
                .unwrap();
            assert_eq!((system.calls(), hud.calls()), expected);
        }
    }
}
