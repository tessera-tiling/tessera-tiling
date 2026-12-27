// SPDX-License-Identifier: GPL-3.0-or-later

use std::rc::Rc;
use std::sync::{Arc, Mutex};

use objc2::runtime::MessageReceiver;
use objc2::{MainThreadMarker, sel};
use objc2_foundation::NSString;
use tessera_i18n::Localizer;
use tessera_ui::SectionId;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::tray::{NativeTrayBackend, TrayAction};
use tessera_ui_platform_macos::{app_menu, runloop, tray::NativeStatusBarBackend};

pub fn run() {
    let mtm = MainThreadMarker::new().expect("main-thread AppKit menu");
    let localizer = Localizer::with_locale("en");
    let main = app_menu::build_main_menu(mtm, &localizer);
    let application = main
        .itemAtIndex(0)
        .expect("application item")
        .submenu()
        .expect("application menu");
    let title = NSString::from_str(&localizer.text("ui-macos-menu-about"));
    let about = application
        .itemWithTitle(&title)
        .expect("realized About item");
    assert!(
        about.target().is_none(),
        "About uses the application responder chain"
    );
    let action = about.action().expect("About action");
    assert_eq!(action, sel!(showAbout:));

    let received = Arc::new(Mutex::new(Vec::new()));
    let tray = NativeStatusBarBackend::new(DrawnValues::DEFAULT);
    let sink = Arc::clone(&received);
    tray.set_action_sink(Arc::new(move |action| sink.lock().unwrap().push(action)));
    let delegate = runloop::AppDelegate::new(mtm, Rc::new(|| {}), Rc::new(|| {}));

    // SAFETY: this is the checked showAbout: selector, which the real delegate declares
    // with one object argument and no result. Sending directly does not start NSApplication.
    let _: () = unsafe { (&*delegate).send_message(action, (&*about,)) };
    runloop::set_about_handler(Rc::new(|| {}));
    assert_eq!(
        *received.lock().unwrap(),
        [TrayAction::OpenPage(SectionId::About)]
    );
}
