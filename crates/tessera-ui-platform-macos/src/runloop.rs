// SPDX-License-Identifier: GPL-3.0-or-later
//! `NSApplication` run loop and `NSTimer` scheduling behind
//! [`crate::AppKitRuntimeAdapter`]. Holds the `unsafe` AppKit/Foundation calls of the run loop.
//! Off macOS the functions keep the inert behaviour the adapter had before, so
//! the crate still builds and tests on every host.

#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use std::time::Duration;

use tessera_i18n::Localizer;

pub use imp::Pending;

#[cfg(target_os = "macos")]
mod imp {
    use std::cell::{Cell, RefCell};
    use std::ffi::c_void;
    use std::os::fd::{FromRawFd, IntoRawFd, OwnedFd};
    use std::ptr::NonNull;
    use std::rc::Rc;
    use std::sync::Arc;
    use std::time::Duration;

    use tessera_ui::{WakeRegistration, WakeTrigger};

    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, ProtocolObject};
    use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate,
        NSApplicationTerminateReply, NSEvent, NSEventModifierFlags, NSEventType,
    };

    use crate::error::NativeError;
    use objc2_core_foundation::{
        CFFileDescriptor, CFFileDescriptorContext, CFOptionFlags, CFRetained, CFRunLoop,
        kCFFileDescriptorReadCallBack, kCFRunLoopCommonModes,
    };
    use objc2_foundation::{
        NSAppleEventManager, NSNotification, NSObject, NSObjectProtocol, NSPoint, NSRunLoop,
        NSRunLoopCommonModes, NSTimer,
    };

    fn main_thread() -> MainThreadMarker {
        MainThreadMarker::new().expect("the AppKit runtime must be driven from the main thread")
    }

    /// `kCoreEventClass` and `kAEQuitApplication` ('aevt', 'quit'): the Apple event that
    /// logout, restart, shutdown, AppleScript `quit` and Activity Monitor's Quit send.
    /// `objc2-core-services` defines them but is not a dependency.
    const CORE_EVENT_CLASS: u32 = u32::from_be_bytes(*b"aevt");
    const QUIT_APPLICATION: u32 = u32::from_be_bytes(*b"quit");

    define_class!(
        // SAFETY: `NSObject` has no subclassing requirements; the class adds no `Drop`.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "TesseraAppDelegate"]
        #[ivars = Handlers]
        pub struct AppDelegate;

        // SAFETY: `NSObjectProtocol` has no extra requirements.
        unsafe impl NSObjectProtocol for AppDelegate {}

        // SAFETY: `applicationWillFinishLaunching:` takes the `NSNotification` and
        // `applicationShouldTerminate:` the `NSApplication` and returns an
        // `NSApplicationTerminateReply`, exactly the declared signatures.
        unsafe impl NSApplicationDelegate for AppDelegate {
            /// Takes the `quit` Apple event away from AppKit, whose handler turns it into
            /// `terminate:`. Installed here, not before `run`: AppKit registers its own
            /// handlers after `setDelegate:` and would overwrite ours.
            #[unsafe(method(applicationWillFinishLaunching:))]
            fn application_will_finish_launching(&self, _notification: &NSNotification) {
                // SAFETY: `handleQuit:withReplyEvent:` is defined below with the (event,
                // reply) signature the manager calls it with; `run` leaks the delegate, as
                // the manager is not documented to retain its handler.
                let _: () = unsafe {
                    msg_send![
                        &*NSAppleEventManager::sharedAppleEventManager(),
                        setEventHandler: self,
                        andSelector: sel!(handleQuit:withReplyEvent:),
                        forEventClass: CORE_EVENT_CLASS,
                        andEventID: QUIT_APPLICATION
                    ]
                };
            }

            /// Last resort for a `terminate:` that does not come through `handle_quit`
            /// (nothing in-tree sends one): the default `NSTerminateNow` would call `exit()`
            /// inside `run`, skipping the normal shutdown, so cancel it and stop the loop.
            /// Cancelling is only safe off the `quit` Apple event: for logout, restart and
            /// shutdown the OS reads it as a refusal and aborts the sequence.
            #[unsafe(method(applicationShouldTerminate:))]
            fn application_should_terminate(
                &self,
                _sender: &NSApplication,
            ) -> NSApplicationTerminateReply {
                quit();
                NSApplicationTerminateReply::TerminateCancel
            }

            /// The launch itself: the first activation `GApplication` gives GTK, unless the
            /// system started the app as a login item (`SMAppService` passes no arguments, so
            /// the Apple event is the only sign). A login launch stays in the menu bar; any
            /// other first launch (Finder, `open`) shows Preferences, as `--preferences` asks.
            #[unsafe(method(applicationDidFinishLaunching:))]
            fn application_did_finish_launching(&self, _notification: &NSNotification) {
                if tessera_ui::preferences::window_actions::launch_activates(launched_as_login_item()) {
                    call(&self.ivars().launch);
                }
            }

            /// A launch or Finder/Dock activation of the running app: bring Preferences
            /// back, as the second launch does. `false`: no untitled window to open.
            #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
            fn application_should_handle_reopen(
                &self,
                _sender: &NSApplication,
                _has_visible_windows: bool,
            ) -> bool {
                call(&self.ivars().reopen);
                false
            }
        }

        impl AppDelegate {
            /// The `quit` Apple event (logout, restart, shutdown, AppleScript `quit`,
            /// Activity Monitor's Quit). Stopping the loop makes `run` return, so the normal
            /// shutdown runs; leaving the reply event untouched answers success, so the OS
            /// does not read it as a refusal.
            // SAFETY: the manager calls the handler with the event and the reply, two
            // `NSAppleEventDescriptor` objects, which the `&AnyObject` parameters accept.
            #[unsafe(method(handleQuit:withReplyEvent:))]
            fn handle_quit(&self, _event: &AnyObject, _reply: &AnyObject) {
                quit();
            }

            /// "About Tessera" of the application menu: its item has no target, so AppKit
            /// hands the action down the responder chain to the application delegate.
            // SAFETY: `showAbout:` takes the sender of the menu item and returns nothing,
            // exactly the declared signature.
            #[unsafe(method(showAbout:))]
            fn show_about(&self, _sender: &AnyObject) {
                about();
            }

            /// "Preferences…" of the application menu: the same responder-chain route as
            /// `showAbout:`; it brings Preferences forward as a reopen does.
            // SAFETY: `showPreferences:` takes the sender of the menu item and returns
            // nothing, exactly the declared signature.
            #[unsafe(method(showPreferences:))]
            fn show_preferences(&self, _sender: &AnyObject) {
                call(&self.ivars().reopen);
            }
        }
    );

    /// What the delegate does on the events [`run`] hands it.
    pub struct Handlers {
        /// What a reopen request does.
        reopen: RefCell<Option<Rc<dyn Fn()>>>,
        /// What the first launch does.
        launch: RefCell<Option<Rc<dyn Fn()>>>,
    }

    impl AppDelegate {
        /// Creates the application's responder for menu and lifecycle actions.
        pub fn new(
            mtm: MainThreadMarker,
            reopen: Rc<dyn Fn()>,
            launch: Rc<dyn Fn()>,
        ) -> Retained<Self> {
            let this = Self::alloc(mtm).set_ivars(Handlers {
                reopen: RefCell::new(Some(reopen)),
                launch: RefCell::new(Some(launch)),
            });
            // SAFETY: `NSObject`'s `init` is valid for a freshly allocated subclass instance.
            unsafe { msg_send![super(this), init] }
        }
    }

    thread_local! {
        /// What "About Tessera" does. Kept process-wide like the one `NSApp` delegate whose
        /// `showAbout:` reads it: the status item hands it over before `run` makes that delegate.
        static ABOUT: RefCell<Option<Rc<dyn Fn()>>> = const { RefCell::new(None) };
    }

    /// Runs the handler in `slot`, cloned out so it may open windows without holding the
    /// borrow.
    fn call(slot: &RefCell<Option<Rc<dyn Fn()>>>) {
        let handler = slot.borrow().clone();
        if let Some(handler) = handler {
            handler();
        }
    }

    pub fn set_about_handler(handler: Rc<dyn Fn()>) {
        ABOUT.with_borrow_mut(|slot| *slot = Some(handler));
    }

    fn about() {
        ABOUT.with(call);
    }

    /// Whether the Apple event being handled is the open event of a login-item launch.
    fn launched_as_login_item() -> bool {
        let manager = NSAppleEventManager::sharedAppleEventManager();
        // SAFETY: `currentAppleEvent` returns the `NSAppleEventDescriptor` being handled, or
        // nil; `eventID`, `paramDescriptorForKeyword:` and `enumCodeValue` are its documented
        // accessors, typed as the `FourCharCode`s they take and return (`u32`).
        unsafe {
            let event: Option<Retained<AnyObject>> = msg_send![&*manager, currentAppleEvent];
            let Some(event) = event else { return false };
            let event_id: u32 = msg_send![&*event, eventID];
            let data: Option<Retained<AnyObject>> =
                msg_send![&*event, paramDescriptorForKeyword: super::KEY_AE_PROP_DATA];
            let code = data.map(|data| -> u32 { msg_send![&*data, enumCodeValue] });
            super::is_login_item_launch(event_id, code)
        }
    }

    pub fn install_main_menu(localizer: &tessera_i18n::Localizer) {
        if let Some(mtm) = MainThreadMarker::new() {
            crate::app_menu::install_main_menu(mtm, localizer);
        }
    }

    pub fn run(
        localizer: &tessera_i18n::Localizer,
        on_reopen: Rc<dyn Fn()>,
        on_launch: Rc<dyn Fn()>,
    ) -> u8 {
        let mtm = main_thread();
        let app = NSApplication::sharedApplication(mtm);
        // Menu-bar agent without a Dock icon, as `LSUIElement` does for a bundled app;
        // also holds when run unbundled from a terminal.
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        // Without a main menu ⌘C/⌘V/⌘X/⌘A/⌘W/⌘Q reach no text field or window.
        crate::app_menu::install_main_menu(mtm, localizer);
        // `NSApplication` does not retain its delegate; `delegate` outlives `run`.
        let delegate = AppDelegate::new(mtm, Rc::clone(&on_reopen), on_launch);
        app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        // A second launch posts a distributed notification instead of starting.
        let observation = crate::reopen::observe(on_reopen);
        // Apple: the notification delegate must be set before the app finishes launching.
        crate::notification::install_delegate_at_launch();
        app.run();
        app.setDelegate(None);
        // The delegate outlives the loop (below); the handlers do not.
        delegate.ivars().reopen.take();
        delegate.ivars().launch.take();
        drop(observation);
        // The Apple event manager is not documented to retain the `quit` handler it calls on
        // the delegate: leak the delegate so a late event never reaches a freed object.
        std::mem::forget(delegate);
        0
    }

    /// Brings the application forward so its windows (preferences, consent) take focus.
    /// Necessary because [`NSApplicationActivationPolicy::Accessory`] does not activate
    /// automatically when a window is shown. A regular app must already show a window: the
    /// window server refuses to bring forward one that shows none.
    pub fn activate() {
        let app = NSApplication::sharedApplication(main_thread());
        // macOS 14+ `-activate` is cooperative: an accessory app launched from Finder, a
        // menu bar click or Login Items is refused and its window stays behind. The
        // deprecated call still forces activation on every supported macOS.
        #[allow(deprecated)]
        app.activateIgnoringOtherApps(true);
    }

    pub fn quit() {
        let mtm = main_thread();
        let app = NSApplication::sharedApplication(mtm);
        app.stop(None);
        // `stop:` only takes effect once the loop handles another event; post a
        // dummy one so a loop blocked waiting for input wakes and exits.
        if let Some(wake) = NSEvent::otherEventWithType_location_modifierFlags_timestamp_windowNumber_context_subtype_data1_data2(
            NSEventType::ApplicationDefined,
            NSPoint::ZERO,
            NSEventModifierFlags::empty(),
            0.0,
            0,
            None,
            0,
            0,
            0,
        ) {
            app.postEvent_atStart(&wake, true);
        }
    }

    fn schedule(
        delay: Duration,
        repeats: bool,
        tick: impl Fn(&NSTimer) + 'static,
    ) -> Retained<NSTimer> {
        let _ = main_thread();
        let block = RcBlock::new(move |timer: NonNull<NSTimer>| {
            // SAFETY: AppKit passes the live timer that is firing this block.
            tick(unsafe { timer.as_ref() });
        });
        // SAFETY: `block` matches the `Fn(NSTimer*)` signature; the timer copies
        // it, and the run loop retains the added timer until invalidated.
        // `NSRunLoopCommonModes` is an immutable Foundation constant. Common modes
        // (not the default mode `scheduledTimer…` uses) keep timers firing while a
        // menu is open, a pop-up tracks or a window live-resizes, like `watch_descriptor`.
        unsafe {
            let timer =
                NSTimer::timerWithTimeInterval_repeats_block(delay.as_secs_f64(), repeats, &block);
            NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes);
            timer
        }
    }

    pub fn every(interval: Duration, callback: Box<dyn FnMut() -> bool>) -> Pending {
        let callback = RefCell::new(callback);
        Pending(schedule(interval, true, move |timer| {
            if !(callback.borrow_mut())() {
                timer.invalidate();
            }
        }))
    }

    /// A timer scheduled by [`once_after`]; cancelling it keeps its callback from running.
    pub struct Pending(Retained<NSTimer>);

    impl Pending {
        pub fn cancel(&self) {
            self.0.invalidate();
        }
    }

    pub fn once_after(delay: Duration, callback: Box<dyn FnOnce()>) -> Pending {
        let callback = RefCell::new(Some(callback));
        Pending(schedule(delay, false, move |_| {
            if let Some(callback) = callback.borrow_mut().take() {
                callback();
            }
        }))
    }

    /// What a watched descriptor calls back into, owned by the CFFileDescriptor context.
    struct Watch(RefCell<Box<dyn FnMut() -> bool>>);

    unsafe extern "C-unwind" fn ready(
        file: *mut CFFileDescriptor,
        _types: CFOptionFlags,
        info: *mut c_void,
    ) {
        // SAFETY: `info` is the `Watch` boxed in `watch_descriptor`, alive until the
        // context `release` below runs; `file` is the live descriptor firing.
        let (watch, file) = unsafe { (&*info.cast::<Watch>(), &*file) };
        if (watch.0.borrow_mut())() {
            // CFFileDescriptor callbacks are one-shot: re-arm for the next readiness.
            file.enable_call_backs(kCFFileDescriptorReadCallBack);
        } else {
            file.invalidate();
        }
    }

    unsafe extern "C-unwind" fn release(info: *mut c_void) {
        // SAFETY: pairs with the `Box::into_raw` in `watch_descriptor`; CF calls it once.
        drop(unsafe { Box::from_raw(info.cast::<Watch>()) });
    }

    fn refused(error: NativeError) -> tessera_ui::UiRuntimeError {
        tessera_ui::UiRuntimeError::catalog_with(error.message(), error.args())
    }

    /// Calls `callback` on the main run loop whenever `fd` is readable, until it
    /// returns `false`; the descriptor is closed on invalidation. The caller
    /// hands over a non-blocking descriptor, as for the GTK watcher.
    fn watch_descriptor(
        faults: &dyn crate::fault::FaultSource,
        fd: OwnedFd,
        callback: Box<dyn FnMut() -> bool>,
    ) -> Result<CFRetained<CFFileDescriptor>, tessera_ui::UiRuntimeError> {
        let _ = main_thread();
        let info = Box::into_raw(Box::new(Watch(RefCell::new(callback))));
        let context = CFFileDescriptorContext {
            version: 0,
            info: info.cast(),
            retain: None,
            release: Some(release),
            copyDescription: None,
        };
        let raw = fd.into_raw_fd();
        let file = if faults.take(crate::fault::NativeFault::FileDescriptorCreate) {
            None
        } else {
            // SAFETY: `context` is copied by CF; `ready` matches the callback ABI. The
            // descriptor is owned by CF (`close_on_invalidate`) from here on.
            unsafe { CFFileDescriptor::new(None, raw, true, Some(ready), &context) }
        };
        let Some(file) = file else {
            // CF did not take `info`: reclaim both so nothing leaks.
            // SAFETY: `info` came from `Box::into_raw` above and `raw` from `into_raw_fd`.
            unsafe {
                drop(Box::from_raw(info));
                drop(OwnedFd::from_raw_fd(raw));
            }
            return Err(refused(NativeError::RunLoopDescriptor));
        };
        let source = CFFileDescriptor::new_run_loop_source(None, Some(&file), 0)
            .ok_or_else(|| refused(NativeError::RunLoopSource))?;
        let run_loop = CFRunLoop::current().ok_or_else(|| refused(NativeError::NoRunLoop))?;
        // SAFETY: reading the CF constant, valid for the process lifetime.
        run_loop.add_source(Some(&source), unsafe { kCFRunLoopCommonModes });
        file.enable_call_backs(kCFFileDescriptorReadCallBack);
        Ok(file)
    }

    /// Registers a wake source on the main run loop: a provider-owned socket pair watched
    /// with a `CFFileDescriptor`, whose trigger is one nonblocking byte, so the callback
    /// only runs from the run loop on the main thread and never inside `trigger()`.
    pub fn register_wake(
        faults: &dyn crate::fault::FaultSource,
        mut callback: Box<dyn FnMut() -> bool>,
    ) -> Result<(WakeRegistration, WakeTrigger), tessera_ui::UiRuntimeError> {
        use std::io::{Read, Write};
        use std::os::unix::net::UnixStream;

        let (reader, writer) = UnixStream::pair()?;
        reader.set_nonblocking(true)?;
        writer.set_nonblocking(true)?;
        let mut drain = reader.try_clone()?;
        let cancelled = Rc::new(Cell::new(false));
        let running = Rc::new(Cell::new(false));
        let slot: Rc<RefCell<Option<CFRetained<CFFileDescriptor>>>> = Rc::default();
        let file = watch_descriptor(faults, OwnedFd::from(reader), {
            let (cancelled, running, slot) =
                (Rc::clone(&cancelled), Rc::clone(&running), Rc::clone(&slot));
            Box::new(move || {
                let mut bytes = [0_u8; 64];
                let mut closed = false;
                loop {
                    match drain.read(&mut bytes) {
                        Ok(0) => {
                            closed = true;
                            break;
                        }
                        Ok(_) => {}
                        Err(_) => break,
                    }
                }
                running.set(true);
                let keep = !closed && !cancelled.get() && callback();
                running.set(false);
                let keep = keep && !cancelled.get();
                if !keep {
                    slot.borrow_mut().take();
                }
                keep
            })
        })?;
        *slot.borrow_mut() = Some(file);
        let writer = Arc::new(writer);
        let keep_open = Arc::clone(&writer);
        Ok(WakeRegistration::new(
            move || {
                // A full or closed socket already holds a wake-up or has no loop left.
                let _ = (&*writer).write(&[1]);
            },
            move || {
                // The writer outlives every trigger while registered: no EOF spin.
                let _keep_open = &keep_open;
                cancelled.set(true);
                // From inside the callback the run loop invalidates it on return.
                if !running.get()
                    && let Some(file) = slot.borrow_mut().take()
                {
                    file.invalidate();
                }
            },
        ))
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use std::time::Duration;

    pub fn install_main_menu(_localizer: &tessera_i18n::Localizer) {}

    pub fn run(
        _localizer: &tessera_i18n::Localizer,
        _on_reopen: std::rc::Rc<dyn Fn()>,
        _on_launch: std::rc::Rc<dyn Fn()>,
    ) -> u8 {
        0
    }

    pub fn quit() {}

    pub fn set_about_handler(_handler: std::rc::Rc<dyn Fn()>) {}

    pub fn activate() {}

    pub fn every(_interval: Duration, _callback: Box<dyn FnMut() -> bool>) -> Pending {
        Pending
    }

    pub struct Pending;

    impl Pending {
        pub fn cancel(&self) {}
    }

    pub fn once_after(_delay: Duration, _callback: Box<dyn FnOnce()>) -> Pending {
        Pending
    }

    pub fn register_wake(
        _faults: &dyn crate::fault::FaultSource,
        _callback: Box<dyn FnMut() -> bool>,
    ) -> Result<(tessera_ui::WakeRegistration, tessera_ui::WakeTrigger), tessera_ui::UiRuntimeError>
    {
        Err(tessera_ui::UiRuntimeError::Unsupported)
    }
}

/// `keyAEPropData` (`'prdt'`), the Apple event parameter that carries the launch reason.
#[cfg(target_os = "macos")]
const KEY_AE_PROP_DATA: u32 = u32::from_be_bytes(*b"prdt");

/// Whether an Apple event is the open event (`kAEOpenApplication`, `'oapp'`) of a login-item
/// launch: its `keyAEPropData` is `keyAELaunchedAsLogInItem` (`'lgit'`).
fn is_login_item_launch(event_id: u32, prop_data: Option<u32>) -> bool {
    event_id == u32::from_be_bytes(*b"oapp") && prop_data == Some(u32::from_be_bytes(*b"lgit"))
}

#[cfg(target_os = "macos")]
pub use imp::AppDelegate;

/// Installs the main menu worded in `localizer`, at start and again when the language changes.
/// It needs the main thread: anywhere else nothing is installed.
pub fn install_main_menu(localizer: &Localizer) {
    imp::install_main_menu(localizer);
}

/// Runs the loop with the main menu worded in `localizer`; `on_reopen` opens Preferences when
/// the app is launched or reopened again while running (Finder, `open`, a second launch);
/// `on_launch` is the first activation, run once the app finished launching unless the system
/// started it as a login item.
pub fn run(
    localizer: &Localizer,
    on_reopen: std::rc::Rc<dyn Fn()>,
    on_launch: std::rc::Rc<dyn Fn()>,
) -> u8 {
    imp::run(localizer, on_reopen, on_launch)
}

pub fn quit() {
    imp::quit();
}

pub fn set_about_handler(handler: std::rc::Rc<dyn Fn()>) {
    imp::set_about_handler(handler);
}

/// What takes the requests of a test program for the activation.
pub type ActivationTap = std::rc::Rc<dyn Fn()>;

thread_local! {
    static ACTIVATION_TAP: std::cell::RefCell<Option<ActivationTap>> =
        const { std::cell::RefCell::new(None) };
}

/// Gives each request of this thread to come forward to `tap`, and the system gets none: the port
/// of a test program, which must not take the keyboard from the person at the Mac. With `None`,
/// as in the product, the requests go to the system.
pub fn set_activation_tap(tap: Option<ActivationTap>) {
    ACTIVATION_TAP.set(tap);
}

pub fn activate() {
    match ACTIVATION_TAP.with_borrow(Clone::clone) {
        Some(tap) => tap(),
        None => imp::activate(),
    }
}

/// Runs `callback` repeatedly; the returned handle can cancel it.
pub fn every(interval: Duration, callback: Box<dyn FnMut() -> bool>) -> Pending {
    imp::every(interval, callback)
}

/// Runs `callback` once after `delay`; the returned handle cancels it.
pub fn once_after(delay: Duration, callback: Box<dyn FnOnce()>) -> Pending {
    imp::once_after(delay, callback)
}

pub fn register_wake(
    faults: &dyn crate::fault::FaultSource,
    callback: Box<dyn FnMut() -> bool>,
) -> Result<(tessera_ui::WakeRegistration, tessera_ui::WakeTrigger), tessera_ui::UiRuntimeError> {
    imp::register_wake(faults, callback)
}

#[cfg(test)]
mod tests {
    use super::{activate, is_login_item_launch, set_activation_tap};

    fn code(four: &[u8; 4]) -> u32 {
        u32::from_be_bytes(*four)
    }

    /// A test thread is not the main thread, so a request that reached AppKit would panic.
    #[test]
    fn a_tapped_request_to_come_forward_does_not_reach_the_system() {
        let asked = std::rc::Rc::new(std::cell::Cell::new(0));
        let count = std::rc::Rc::clone(&asked);
        set_activation_tap(Some(std::rc::Rc::new(move || count.set(count.get() + 1))));
        activate();
        activate();
        set_activation_tap(None);
        assert_eq!(asked.get(), 2);
    }

    #[test]
    fn only_the_open_event_marked_as_login_item_is_a_login_launch() {
        assert!(is_login_item_launch(code(b"oapp"), Some(code(b"lgit"))));
        // A Finder launch: the open event without the login-item marker.
        assert!(!is_login_item_launch(code(b"oapp"), None));
        assert!(!is_login_item_launch(code(b"oapp"), Some(code(b"svit"))));
        // Any other event, even with the marker, is not the launch.
        assert!(!is_login_item_launch(code(b"rapp"), Some(code(b"lgit"))));
    }
}
