// SPDX-License-Identifier: GPL-3.0-or-later
//! A page an extension contributes, in the real window: its controls mount, a refused text
//! keeps the typed text, shows the session's reason and keeps the keyboard in its field, the
//! folder button opens the folder sheet, the page reads the session again when it changes,
//! and a folder the session cannot save raises the window's failed-save band.
//!
//! `harness = false`: the pages are `NSView`s that only exist on the process main thread. The
//! window is opened through the application's preferences action, made transparent and
//! click-through, and closed at the end. The sheet is ended by the test; nothing needs
//! Accessibility.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::Arc;

    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, msg_send};
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSButton, NSModalResponseOK, NSOpenPanel,
        NSTextField, NSView, NSWindow,
    };
    use objc2_foundation::{NSNotification, NSSize, NSString};
    use tessera_i18n::Localizer;
    use tessera_ui::preferences::navigation::preferences_page_action;
    use tessera_ui::preferences::{
        ChangeFailure, McpListenerState, OpenWindows, PreferencesChange, PreferencesModel,
    };
    use tessera_ui::{ActionBus, AppLifecycle, PreferencesHost};
    use tessera_ui_macos::AppKitRuntimeAdapter;
    use tessera_ui_test_support::test_support::extension::{
        FAKE_CHOOSE, FAKE_SECTION, FAKE_SECTIONS, FAKE_SUBMIT, FakeSection, fake_folder_change,
        fake_text_change,
    };

    use crate::common::{find, grant, settle, spin_for};

    const REFUSED: &str = "The text was refused.";
    const TYPED: &str = "bogus";

    /// The adapter, the model the session holds now and every change the window sent.
    struct Session {
        adapter: AppKitRuntimeAdapter,
        held: Rc<RefCell<PreferencesModel>>,
        sent: Rc<RefCell<Vec<PreferencesChange>>>,
    }

    /// A session that refuses the typed text and cannot save a folder.
    fn session() -> Session {
        let adapter = AppKitRuntimeAdapter::new();
        grant(&adapter);
        adapter.set_sections(vec![Arc::new(FakeSection)]);
        let mut model = crate::common::mac_model(&Localizer::with_locale("en"));
        tessera_ui_test_support::test_support::extension::offer_fake_page(&mut model);
        let held = Rc::new(RefCell::new(model.clone()));
        let sent: Rc<RefCell<Vec<PreferencesChange>>> = Rc::default();
        adapter.configure_preferences(
            model,
            Rc::new({
                let held = Rc::clone(&held);
                move || held.borrow().clone()
            }),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new({
                let sent = Rc::clone(&sent);
                move |change: PreferencesChange| {
                    sent.borrow_mut().push(change.clone());
                    match change {
                        PreferencesChange::Contributed {
                            own_answer: true, ..
                        } => Err(ChangeFailure::Rejected(REFUSED.to_owned())),
                        PreferencesChange::Contributed { .. } => Err(ChangeFailure::NotSaved {
                            message: Localizer::with_locale("en")
                                .text("ui-feedback-not-saved-detail-hint"),
                            detail: "test".to_owned(),
                        }),
                        _ => Ok(()),
                    }
                }
            }),
        );
        Session {
            adapter,
            held,
            sent,
        }
    }

    /// The preferences window open on the contributed page, invisible.
    fn present(session: &Session) -> Retained<NSWindow> {
        session
            .adapter
            .activate_action(&preferences_page_action(FAKE_SECTION));
        let failures = session.adapter.take_failures();
        assert!(failures.is_empty(), "the window did not open: {failures:?}");
        let window = NSApplication::sharedApplication(
            MainThreadMarker::new().expect("the test owns the main thread"),
        )
        .windows()
        .into_iter()
        .find(|window| window.isVisible())
        .expect("the preferences window is on screen");
        window.setAlphaValue(0.0);
        window.setIgnoresMouseEvents(true);
        let minimum = window.contentMinSize();
        window.setContentSize(NSSize::new(minimum.width, 800.0_f64.max(minimum.height)));
        settle(&window);
        window
    }

    fn content(window: &NSWindow) -> Retained<NSView> {
        window.contentView().expect("the window has content")
    }

    fn button(view: &NSView, wanted: &str) -> Option<Retained<NSButton>> {
        find(view, &|view| {
            view.downcast_ref::<NSButton>()
                .is_some_and(|button| button.title().to_string() == wanted)
        })
        .and_then(|view| view.downcast::<NSButton>().ok())
    }

    fn label(view: &NSView, wanted: &str) -> Option<Retained<NSView>> {
        find(view, &|view| {
            view.downcast_ref::<NSTextField>().is_some_and(|field| {
                !field.isEditable() && field.stringValue().to_string() == wanted
            })
        })
    }

    /// The one editable text field of the page.
    fn entry(view: &NSView) -> Retained<NSTextField> {
        find(view, &|view| {
            view.downcast_ref::<NSTextField>()
                .is_some_and(|field| field.isEditable())
        })
        .and_then(|view| view.downcast::<NSTextField>().ok())
        .expect("the page has its text entry")
    }

    fn click(button: &NSButton) {
        // SAFETY: a button of the window, on the main thread; its action is the window's own.
        unsafe { button.performClick(None) };
    }

    /// Types `text` into `field`, as AppKit reports each edit to the field's delegate.
    fn type_into(field: &NSTextField, text: &str) {
        field.setStringValue(&NSString::from_str(text));
        let delegate = field.delegate().expect("the entry reports what it reads");
        // SAFETY: the field is the object of its own text-change notification, as AppKit posts it.
        let changed = unsafe {
            NSNotification::notificationWithName_object(
                &NSString::from_str("NSControlTextDidChangeNotification"),
                Some(field),
            )
        };
        // SAFETY: the delegate method AppKit sends after each edit of the field's text.
        objc2::rc::autoreleasepool(|_| unsafe {
            let _: () = msg_send![&*delegate, controlTextDidChange: &*changed];
        });
        spin_for(0.05);
    }

    /// Spins the run loop until `done` holds, for at most two seconds.
    fn until(done: impl Fn() -> bool) -> bool {
        for _ in 0..40 {
            if done() {
                return true;
            }
            spin_for(0.05);
        }
        done()
    }

    fn the_controls_of_the_page_mount(session: &Session) {
        let window = present(session);
        let content = content(&window);
        assert!(
            button(&content, FAKE_SUBMIT).is_some(),
            "the submit button mounts"
        );
        assert!(
            button(&content, FAKE_CHOOSE).is_some(),
            "the folder button mounts"
        );
        assert!(label(&content, REFUSED).is_none(), "nothing refused yet");
        use tessera_ui_test_support::test_support::extension::{CONNECT, check_connection_sheet};
        check_connection_sheet(
            |text| {
                let owner = if text == CONNECT {
                    window.clone()
                } else {
                    window.attachedSheet().unwrap()
                };
                click(&button(&self::content(&owner), text).unwrap());
                assert!(until(
                    || window.attachedSheet().is_some() == (text == CONNECT)
                ));
            },
            |text| {
                window.attachedSheet().is_some_and(|sheet| {
                    let body = self::content(&sheet);
                    button(&body, text).is_some() || label(&body, text).is_some()
                })
            },
        );
        assert!(until(|| {
            let opener = button(&self::content(&window), CONNECT).unwrap();
            window
                .firstResponder()
                .and_then(|v| v.downcast::<NSView>().ok())
                .is_some_and(|v| v.isDescendantOf(&opener))
        }));
        assert_eq!(
            entry(&self::content(&window)).stringValue().to_string(),
            tessera_ui_test_support::test_support::extension::CARDS[0]
        );
        window.close();
    }

    fn a_refused_text_keeps_its_text_the_reason_and_the_keyboard(session: &Session) {
        let window = present(session);
        let field = entry(&content(&window));
        type_into(&field, TYPED);
        click(&button(&content(&window), FAKE_SUBMIT).expect("the submit button"));
        settle(&window);
        assert!(
            session.sent.borrow().contains(&fake_text_change(TYPED)),
            "the typed text reaches the session: {:?}",
            session.sent.borrow()
        );
        assert!(
            until(|| label(&content(&window), REFUSED).is_some()),
            "the page says the session's reason"
        );
        let field = entry(&content(&window));
        assert_eq!(
            field.stringValue().to_string(),
            TYPED,
            "the refused text stays"
        );
        let first = window
            .firstResponder()
            .expect("the window has a first responder");
        let inside = first
            .downcast::<NSView>()
            .ok()
            .is_some_and(|view| view.isDescendantOf(&field));
        assert!(inside, "the keyboard is back in the refused entry");
        window.close();
    }

    /// The folder button opens the folder sheet on the window; choosing the folder the sheet
    /// shows sends it, and the session's failure to save it raises the band.
    fn the_folder_sheet_opens_and_an_unsaved_folder_raises_the_band(session: &Session) {
        let window = present(session);
        let hint = Localizer::with_locale("en").text("ui-feedback-not-saved-detail-hint");
        assert!(
            label(&content(&window), &hint).is_none(),
            "no band before a save fails"
        );
        click(&button(&content(&window), FAKE_CHOOSE).expect("the folder button"));
        assert!(
            until(|| window.attachedSheet().is_some()),
            "the folder button opens a sheet on the window"
        );
        let sheet = window.attachedSheet().expect("the sheet");
        let panel = Retained::clone(&sheet)
            .downcast::<NSOpenPanel>()
            .expect("the sheet is the folder panel");
        assert!(
            panel.canChooseDirectories() && !panel.canChooseFiles(),
            "the sheet chooses a folder"
        );
        let folder = std::env::temp_dir()
            .canonicalize()
            .expect("the temporary directory exists");
        let url = objc2_foundation::NSURL::fileURLWithPath_isDirectory(
            &NSString::from_str(&folder.to_string_lossy()),
            true,
        );
        panel.setDirectoryURL(Some(&url));
        spin_for(0.2);
        // The reader's Open: the sheet ends with OK on the folder it shows.
        window.endSheet_returnCode(&sheet, NSModalResponseOK);
        assert!(
            until(|| window.attachedSheet().is_none()),
            "the sheet ends with the choice"
        );
        assert!(
            until(|| session.sent.borrow().iter().any(|change| matches!(
                change,
                PreferencesChange::Contributed {
                    own_answer: false,
                    ..
                }
            ))),
            "the chosen folder reaches the session: {:?}",
            session.sent.borrow()
        );
        let sent = session.sent.borrow().last().cloned().expect("a change");
        let PreferencesChange::Contributed { change, .. } = &sent else {
            panic!("the folder is the page's own change: {sent:?}");
        };
        let chosen = change["folder"]
            .as_str()
            .expect("the change names the folder");
        assert_eq!(
            sent,
            fake_folder_change(chosen),
            "the page sends the folder chosen"
        );
        assert!(
            until(|| label(&content(&window), &hint).is_some()),
            "an unsaved folder raises the band"
        );
        window.close();
    }

    /// A session that changed while the page is shown is read again: the listener line appears.
    fn the_page_reads_the_session_again(session: &Session) {
        let window = present(session);
        let running = McpListenerState::Running
            .status_message_id()
            .expect("a running listener has a line")
            .text(&Localizer::with_locale("en"));
        assert!(
            label(&content(&window), &running).is_none(),
            "no listener line yet"
        );
        session.held.borrow_mut().general.mcp_listener = McpListenerState::Running;
        session
            .adapter
            .activate_action(tessera_ui::PREFERENCES_RELOADED_ACTION);
        assert!(
            until(|| label(&content(&window), &running).is_some()),
            "the page draws the running listener"
        );
        window.close();
    }

    /// The views under `view` that can take the keyboard focus.
    fn stops(view: &NSView, found: &mut Vec<Retained<NSView>>) {
        for child in view.subviews() {
            if child.canBecomeKeyView() {
                found.push(child.clone());
            }
            stops(&child, found);
        }
    }

    /// Walks the key views as Tab does. The window never becomes the key window, so AppKit gets
    /// no key press: the test asks the window for the step that Tab asks for.
    pub fn tab_walk() {
        use tessera_backend_test_support::live_session::{needs_disposable_desktop, unrun};
        needs_disposable_desktop("tab_walk");
        let app = NSApplication::sharedApplication(MainThreadMarker::new().expect("main thread"));
        if !app.isFullKeyboardAccessEnabled() {
            unrun("tab_walk", "AppKit", "requires keyboard navigation");
        }
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let _ = tessera_ui::register_sections(&FAKE_SECTIONS);
        let session = session();
        let model = session.held.borrow().clone();
        let window = present(&session);
        window.setContentSize(NSSize::new(1120.0, 780.0));
        for &section in tessera_ui::SectionId::all() {
            if !section.offered(&model) {
                continue;
            }
            session
                .adapter
                .activate_action(&preferences_page_action(section));
            assert!(session.adapter.take_failures().is_empty(), "{section:?}");
            settle(&window);
            let root = content(&window);
            let nav = find(&root, &|v| {
                v.downcast_ref::<objc2_app_kit::NSTableView>().is_some()
            })
            .expect("sidebar");
            let page = find(&root, &|v| {
                v.class().name().to_str() == Ok("TesseraPrefsPageView")
            })
            .expect("page");
            // AppKit builds the loop when a window becomes key, which this one never does.
            window.recalculateKeyViewLoop();
            assert!(window.makeFirstResponder(Some(&nav)));
            let mut wanted = Vec::new();
            stops(&page, &mut wanted);
            for reverse in [false, true] {
                let mut seen = Vec::new();
                let mut entered = false;
                let mut held = nav.clone();
                loop {
                    use objc2_app_kit::NSControl;
                    if reverse {
                        window.selectKeyViewPrecedingView(&held);
                    } else {
                        window.selectKeyViewFollowingView(&held);
                    }
                    let responder = window.firstResponder().expect("lost focus");
                    let focused = responder.downcast::<NSView>().expect("focus left controls");
                    // Text controls share a field editor. Count its current owner.
                    let view = find(&root, &|v| {
                        v.downcast_ref::<NSControl>()
                            .and_then(NSControl::currentEditor)
                            .is_some_and(|editor| std::ptr::eq::<NSView>(&**editor, &*focused))
                    })
                    .unwrap_or(focused);
                    if *view == *nav {
                        assert!(entered, "{section:?} skipped page");
                        let missed: Vec<_> = wanted.iter().filter(|v| !seen.contains(*v)).collect();
                        assert!(
                            missed.is_empty(),
                            "{section:?} reverse={reverse} skipped {missed:?}"
                        );
                        println!("{section:?} reverse={reverse} presses={}", seen.len() + 1);
                        break;
                    }
                    assert!(view.isDescendantOf(&root), "{section:?} left window");
                    entered |= *view != *page && view.isDescendantOf(&page);
                    assert!(
                        !seen.contains(&view),
                        "{section:?} reverse={reverse} repeated {view:?}"
                    );
                    held = view.clone();
                    seen.push(view);
                }
            }
        }
        window.close();
    }
    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        tessera_ui::register_sections(&FAKE_SECTIONS).expect("the fake section registers once");
        type Case = fn(&Session);
        let cases: [(&str, Case); 4] = [
            (
                "the_controls_of_the_page_mount",
                the_controls_of_the_page_mount,
            ),
            (
                "a_refused_text_keeps_its_text_the_reason_and_the_keyboard",
                a_refused_text_keeps_its_text_the_reason_and_the_keyboard,
            ),
            (
                "the_folder_sheet_opens_and_an_unsaved_folder_raises_the_band",
                the_folder_sheet_opens_and_an_unsaved_folder_raises_the_band,
            ),
            (
                "the_page_reads_the_session_again",
                the_page_reads_the_session_again,
            ),
        ];
        for (name, run) in cases {
            objc2::rc::autoreleasepool(|_| run(&session()));
            println!("test {name} ... ok");
        }
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}

#[cfg(target_os = "macos")]
pub use native::tab_walk;
