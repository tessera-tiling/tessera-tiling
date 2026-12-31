// SPDX-License-Identifier: GPL-3.0-or-later
//! The window of the first start as it opens: the login choice and the line of all shortcuts are
//! whole in it, on a tall screen and in a low window, and neither of them scrolls.
//!
//! `run` opens the window as the application does. It comes to the front, so the case runs only on
//! a desktop where nobody works (`TESSERA_DISPOSABLE_DESKTOP=1`); elsewhere it is UNRUN before it
//! opens anything. `run_windowless` lays out the same window and never orders it in.

#[cfg(target_os = "macos")]
mod native {
    use std::rc::Rc;
    use std::sync::Arc;

    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSView, NSWindow};
    use objc2_foundation::NSSize;
    use tessera_i18n::Localizer;
    use tessera_ui::preferences::{
        OpenWindows, PreferencesChange, PreferencesModel, Welcome, welcome,
    };
    use tessera_ui::toolkit::component::Tree;
    use tessera_ui::toolkit::realize::{Placement, Realizer};
    use tessera_ui::{ActionBus, PreferencesHost, UnsupportedOpener};
    use tessera_ui_macos::AppKitRuntimeAdapter;
    use tessera_ui_macos::peers::AppKitFactory;

    fn model() -> PreferencesModel {
        let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
        model.welcome = Some(Welcome {
            start_at_login: Some(true),
            needs_permission: false,
            can_arrange: true,
        });
        model
    }

    /// `view` is whole inside `content` and stands in no scrolled part.
    fn whole(content: &NSView, view: &NSView, what: &str) {
        let place = view.convertRect_toView(view.bounds(), Some(content));
        let room = content.bounds().size;
        assert!(place.size.height > 0.0, "{what} is laid out");
        assert!(
            place.origin.y >= 0.0 && place.origin.y + place.size.height <= room.height,
            "{what} is cut: {place:?} in {room:?}"
        );
        assert!(view.enclosingScrollView().is_none(), "{what} never scrolls");
    }

    /// The login choice and the line of all shortcuts are whole inside `content`.
    fn check(content: &NSView, when: &str) {
        let words = Localizer::with_locale("en");
        let login = crate::common::titled(content, &words.text("ui-welcome-login"))
            .expect("the login choice");
        whole(content, &login, &format!("{when}: the login choice"));
        let hint =
            crate::common::find_text(content, "All shortcuts:").expect("the line of all shortcuts");
        whole(
            content,
            &hint,
            &format!("{when}: the line of all shortcuts"),
        );
    }

    pub fn main() {
        tessera_backend_test_support::live_session::needs_disposable_desktop("welcome_in_view");
        let mtm = MainThreadMarker::new().expect("the runner calls cases on the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            model(),
            Rc::new(model),
            Rc::new(|| OpenWindows::Unsupported),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        adapter.activate_action(tessera_ui::PREFERENCES_ACTION);
        let shown = crate::common::shown_windows(mtm);
        let [window] = shown.as_slice() else {
            panic!("only the first window is open: {}", shown.len());
        };
        crate::common::make_invisible(window);
        crate::common::spin();
        let content = window.contentView().expect("the window has content");
        check(&content, "as it opens");
        let width = content.bounds().size.width;
        window.setContentSize(NSSize::new(width, 480.0));
        crate::common::spin();
        check(&content, "in a low window");
        crate::common::close_all(mtm);
        println!("test welcome_in_view ... ok");
    }

    /// The window at the size it opens with on a tall and on a low screen, laid out and never
    /// ordered in.
    pub fn windowless() {
        let mtm = MainThreadMarker::new().expect("the runner calls cases on the main thread");
        for (when, screen) in [
            ("on a tall screen", (1280.0, 1000.0)),
            ("on a low screen", (1024.0, 480.0)),
        ] {
            let model = model();
            let tree = Tree::of(welcome::tree(&model).expect("the first window is asked for"));
            let mut realizer = Realizer::new(AppKitFactory::new(
                mtm,
                Arc::new(UnsupportedOpener),
                Rc::new(|_| {}),
            ));
            realizer
                .realize(
                    &tree,
                    &model.drawn,
                    &Localizer::with_locale("en"),
                    Placement::Containers,
                )
                .expect("containers need no frame");
            let window = realizer
                .factory()
                .peers()
                .into_iter()
                .find_map(|peer| peer.object?.downcast::<NSWindow>().ok())
                .expect("the page is a window");
            let (width, height) = welcome::footer_fitting_room(screen.0, screen.1);
            tessera_ui_macos::preferences::widgets::fit_over_footer(
                &window,
                &tree.root().layout,
                NSSize::new(width, height),
            );
            let content = window.contentView().expect("the window has content");
            content.layoutSubtreeIfNeeded();
            let opened = content.bounds().size;
            assert!(
                opened.height <= height,
                "{when}: {opened:?} in a room {height} high"
            );
            check(&content, when);
            assert!(!window.isVisible(), "{when}: the window is never shown");
        }
        println!("test first_window_fits_offscreen ... ok");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}

#[cfg(target_os = "macos")]
pub fn run_windowless() {
    native::windowless();
}
