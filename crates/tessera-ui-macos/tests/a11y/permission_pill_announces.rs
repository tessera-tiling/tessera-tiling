// SPDX-License-Identifier: GPL-3.0-or-later
//! The permission status line tells VoiceOver when the state changes: a changed AX label is not
//! read on its own. The first draw and a repeated state say nothing. The two buttons run what
//! the page was given and are gone once the grant stands, and a denied grant shows its hint.
//!
//! `harness = false`: the views only exist on the process main thread. Needs a macOS session.
#[cfg(target_os = "macos")]
mod native {
    use std::cell::Cell;
    use std::rc::Rc;

    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, Message};
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSButton, NSTextField, NSView,
    };
    use objc2_foundation::NSString;
    use tessera_i18n::Localizer;
    use tessera_ui::preferences::pages::permission::PermissionPageState;
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui_macos::preferences::permission::view::permission_page;
    use tessera_ui_macos::preferences::permission::{PermissionState, content_id};

    /// The core's page in `state`, reached the way the grant is: by observing the probe.
    fn state_of(state: PermissionState) -> PermissionPageState {
        let mut page = PermissionPageState::new(&content_id());
        match state {
            PermissionState::Unknown => {}
            PermissionState::Granted => {
                page.observe(true);
            }
            PermissionState::Denied => {
                page.observe(false);
            }
            PermissionState::Revoked => {
                page.observe(true);
                page.observe(false);
            }
        }
        page
    }

    /// The first visible view under `view` of type `T` that `matches`.
    fn find<T: Message + objc2::DowncastTarget>(
        view: &NSView,
        matches: &dyn Fn(&T) -> bool,
    ) -> Option<Retained<T>> {
        for sub in view.subviews().iter() {
            if let Some(found) = sub.downcast_ref::<T>().filter(|found| matches(found)) {
                return Some(found.retain());
            }
            if let Some(found) = find(&sub, matches) {
                return Some(found);
            }
        }
        None
    }

    fn button(page: &NSView, title: &str) -> Retained<NSButton> {
        find::<NSButton>(page, &|button| button.title().to_string() == title)
            .unwrap_or_else(|| panic!("the page has no \"{title}\" button"))
    }

    fn says(page: &NSView, text: &str) -> bool {
        let text = NSString::from_str(text);
        find::<NSTextField>(page, &|field| field.stringValue().isEqualToString(&text)).is_some()
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        // The announcements are per thread and the cases of one runner share it: start from none.
        crate::common::take_posted();
        let localizer = Localizer::with_locale("en");
        let requested = Rc::new(Cell::new(0));
        let opened = Rc::new(Cell::new(0));
        let (page, panel) = permission_page(
            mtm,
            &localizer,
            DrawnValues::DEFAULT,
            {
                let requested = Rc::clone(&requested);
                move || requested.set(requested.get() + 1)
            },
            {
                let opened = Rc::clone(&opened);
                move || opened.set(opened.get() + 1)
            },
        );
        assert!(
            crate::common::take_posted().is_empty(),
            "construction is quiet"
        );
        panel.render(&state_of(PermissionState::Granted));
        assert_eq!(
            crate::common::take_posted().len(),
            1,
            "a change is announced once"
        );
        panel.render(&state_of(PermissionState::Granted));
        assert!(
            crate::common::take_posted().is_empty(),
            "a repeat is silent"
        );

        assert!(
            says(&page, &localizer.text("ui-permission-granted")),
            "the page says that the permission arrived"
        );
        assert!(
            find::<NSButton>(&page, &|_| true).is_none(),
            "a granted permission has nothing to request"
        );
        panel.render(&state_of(PermissionState::Denied));
        assert!(
            button(&page, &localizer.text("ui-permission-request")).isEnabled(),
            "a denied permission can be requested"
        );
        assert!(
            says(&page, &localizer.text("ui-permission-denied-hint")),
            "a denied grant shows its hint"
        );
        // The hint of a denied grant claims no rebuilt copy: only a withdrawal in this process
        // says the grant was withdrawn, and the status names the state.
        assert!(
            !says(&page, &localizer.text("ui-permission-revoked-hint")),
            "a denied grant does not say it was withdrawn"
        );
        let status = |state: PermissionState| {
            let mut args = tessera_i18n::FluentArgs::new();
            args.set("state", localizer.text(state.message_id()));
            localizer.text_with("ui-permission-status", &args)
        };
        assert!(
            says(&page, &status(PermissionState::Denied)),
            "the status names the denied state"
        );
        panel.render(&state_of(PermissionState::Revoked));
        assert!(
            says(&page, &localizer.text("ui-permission-revoked-hint")),
            "a withdrawn grant shows its hint"
        );
        assert!(
            says(&page, &status(PermissionState::Revoked)),
            "the status names the revoked state"
        );
        panel.render(&state_of(PermissionState::Unknown));
        assert!(
            !says(&page, &localizer.text("ui-permission-denied-hint"))
                && !says(&page, &localizer.text("ui-permission-revoked-hint")),
            "an unknown state has no hint"
        );
        panel.render(&state_of(PermissionState::Granted));
        assert!(
            !says(&page, &localizer.text("ui-permission-denied-hint")),
            "a granted permission has no hint"
        );
        panel.render(&state_of(PermissionState::Denied));

        // SAFETY: buttons of the page, on the main thread; their action is the page's own.
        unsafe {
            button(&page, &localizer.text("ui-permission-request")).performClick(None);
            button(&page, &localizer.text("ui-permission-open-settings")).performClick(None);
        }
        assert_eq!(
            (requested.get(), opened.get()),
            (1, 1),
            "each button runs its own closure"
        );
        println!("test pill_announces_changes_only ... ok");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
