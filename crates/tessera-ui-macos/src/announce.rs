// SPDX-License-Identifier: GPL-3.0-or-later
//! Tells VoiceOver a text. A text field that changes, or a panel that never takes
//! focus, is not read on its own: the announcement is the only way the message
//! reaches a screen reader.

use std::cell::RefCell;
use std::rc::Rc;

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{
    NSAccessibilityAnnouncementKey, NSAccessibilityAnnouncementRequestedNotification,
    NSAccessibilityPostNotificationWithUserInfo, NSAccessibilityPriorityKey,
    NSAccessibilityPriorityLevel,
};
use objc2_foundation::{NSDictionary, NSNumber, NSString};
use tessera_ui::ScreenReaderAnnouncer;
use tessera_ui::toolkit::component::Live;

thread_local! {
    static TAP: RefCell<Option<Rc<dyn ScreenReaderAnnouncer>>> = const { RefCell::new(None) };
}

/// Hands every announcement posted on this thread, oldest first, to `tap` as well, or stops
/// doing so with `None`: the port a harness listens through, since VoiceOver itself cannot be read.
pub fn set_announcement_tap(tap: Option<Rc<dyn ScreenReaderAnnouncer>>) {
    TAP.with_borrow_mut(|slot| *slot = tap);
}

/// AppKit VoiceOver sink implementing [`ScreenReaderAnnouncer`] for an accessibility element.
pub(crate) struct AppKitAnnouncer<'a>(pub(crate) &'a AnyObject);

impl ScreenReaderAnnouncer for AppKitAnnouncer<'_> {
    fn announce(&self, text: &str, politeness: Live) {
        let priority = match politeness {
            Live::Polite => NSAccessibilityPriorityLevel::Medium,
            Live::Assertive => NSAccessibilityPriorityLevel::High,
        };
        announce_at(self.0, text, priority);
    }
}

/// Posts the announcement `text` from `element`.
pub(crate) fn announce(element: &AnyObject, text: &str) {
    post(element, text, None, Live::Polite);
}

/// Posts the announcement `text` from `element` at `priority`: a high one interrupts what
/// VoiceOver is saying, a medium one waits for it.
pub(crate) fn announce_at(element: &AnyObject, text: &str, priority: NSAccessibilityPriorityLevel) {
    let politeness = if priority == NSAccessibilityPriorityLevel::High {
        Live::Assertive
    } else {
        Live::Polite
    };
    post(element, text, Some(priority), politeness);
}

fn post(
    element: &AnyObject,
    text: &str,
    priority: Option<NSAccessibilityPriorityLevel>,
    politeness: Live,
) {
    TAP.with_borrow(|tap| {
        if let Some(tap) = tap {
            tap.announce(text, politeness);
        }
    });
    // SAFETY: the keys are process-lifetime constant `NSString`s the framework exports.
    let (key, priority_key): (&NSString, &NSString) =
        unsafe { (NSAccessibilityAnnouncementKey, NSAccessibilityPriorityKey) };
    let value: Retained<AnyObject> =
        Retained::into_super(Retained::into_super(NSString::from_str(text)));
    let info = match priority {
        Some(priority) => {
            let level: Retained<AnyObject> = Retained::into_super(Retained::into_super(
                Retained::into_super(NSNumber::new_isize(priority.0)),
            ));
            NSDictionary::from_retained_objects(&[key, priority_key], &[value, level])
        }
        None => NSDictionary::from_retained_objects(&[key], &[value]),
    };
    // SAFETY: `element` is a live accessibility element and `info` maps the documented
    // announcement and priority keys to a string and a number, as the API requires.
    unsafe {
        NSAccessibilityPostNotificationWithUserInfo(
            element,
            NSAccessibilityAnnouncementRequestedNotification,
            Some(&info),
        );
    }
}
