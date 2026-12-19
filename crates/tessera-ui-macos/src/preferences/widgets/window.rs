// SPDX-License-Identifier: GPL-3.0-or-later
//! The windows of the preferences and consent views: [`Window`] and its delegate, the
//! title-bar strip, and the focus and accessibility setters of a window's controls.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send};
use objc2_app_kit::{
    NSAccessibility, NSApplication, NSApplicationActivationPolicy, NSButton, NSFloatingWindowLevel,
    NSLayoutAttribute, NSNormalWindowLevel, NSSplitViewController, NSSplitViewItem, NSStackView,
    NSStackViewGravity, NSStackViewSpacingUseDefault, NSSwitch, NSTextField,
    NSTitlebarAccessoryViewController, NSTitlebarSeparatorStyle, NSToolbar,
    NSUserInterfaceItemIdentification, NSView, NSViewController, NSWindow, NSWindowButton,
    NSWindowCollectionBehavior, NSWindowDelegate, NSWindowLevel, NSWindowStyleMask,
    NSWindowToolbarStyle,
};
use objc2_core_foundation::{CGRect, CGSize};
use objc2_foundation::{NSNotification, NSObject, NSObjectProtocol, NSString};
use tessera_ui::stacking::Stacking;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::Surface;
use tessera_ui::toolkit::layout::{
    Align, LayoutSpec, Size, TranslationTable, dialog_content_size_within, dialog_size_within,
};
use tessera_ui::toolkit::names::Spacing;

use super::{activate, page_color};
use tessera_ui_tables::macos::AppKitTable;

mod open;
pub use open::*;

mod split;

/// The AppKit window level of `surface`: the core declares the stacking
/// (`Surface::stacking`); the library only maps `Above` to the floating level and `Normal`
/// to the normal one, and never decides it.
pub fn window_level(surface: Surface) -> NSWindowLevel {
    match surface.stacking() {
        Stacking::Above => NSFloatingWindowLevel,
        Stacking::Normal => NSNormalWindowLevel,
    }
}

mod dialog;

pub use dialog::DialogContent;

pub struct WindowIvars {
    on_close: Box<dyn Fn()>,
}

define_class!(
    // SAFETY: `NSObject` has no subclassing requirements; `WindowDelegate` adds only an ivar
    // and no `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "TesseraPrefsWindowDelegate"]
    #[ivars = WindowIvars]
    pub struct WindowDelegate;

    // SAFETY: `NSObjectProtocol` has no extra requirements.
    unsafe impl NSObjectProtocol for WindowDelegate {}

    // SAFETY: `windowWillClose:` takes the `NSNotification` and returns nothing, exactly the
    // declared signature.
    unsafe impl NSWindowDelegate for WindowDelegate {
        #[unsafe(method(windowWillClose:))]
        fn window_will_close(&self, notification: &NSNotification) {
            (self.ivars().on_close)();
            let closing = notification
                .object()
                .and_then(|object| object.downcast::<NSWindow>().ok());
            sync_activation_policy(self.mtm(), closing.as_deref(), None);
        }
    }
);

/// What a window ordered front found: the activation policy of the app and whether the window
/// was on screen when the app was asked to activate. The app must be a regular one already,
/// or AppKit ignores the activation that follows, and the window server refuses to bring
/// forward a regular app that shows no window yet.
#[derive(Clone, Copy, Debug)]
pub struct FrontOrdered {
    pub policy: NSApplicationActivationPolicy,
    pub on_screen: bool,
}

pub type FrontTap = Rc<dyn Fn(FrontOrdered)>;

thread_local! {
    static FRONT_TAP: RefCell<Option<FrontTap>> = const { RefCell::new(None) };
    static SHOWN_POLICY: Cell<NSApplicationActivationPolicy> =
        const { Cell::new(NSApplicationActivationPolicy::Regular) };
}

/// Tells `tap` what each window of this thread found when it was ordered front, or stops
/// doing so with `None`: the port a harness listens through.
pub fn set_front_tap(tap: Option<FrontTap>) {
    FRONT_TAP.with_borrow_mut(|slot| *slot = tap);
}

/// Sets the policy the app takes while a titled window of this thread is shown: `Regular` (the
/// default, the product's) or `Accessory`, which a native test binary chooses so that its
/// unbundled process never puts a tile in the Dock, a tile macOS can leave behind when the
/// process is killed.
pub fn set_shown_window_policy(policy: NSApplicationActivationPolicy) {
    SHOWN_POLICY.set(policy);
}

/// Makes the app a regular one (Dock icon, ⌘-Tab, app menu) while a titled window is on screen
/// or in the Dock, and a menu-bar agent otherwise. `closing` is still visible while its
/// `windowWillClose:` runs, so it is left out of the count. `showing` is the window that is
/// about to be ordered front: it counts as on screen, so the policy changes before the window
/// is ordered front.
fn sync_activation_policy(
    mtm: MainThreadMarker,
    closing: Option<&NSWindow>,
    showing: Option<&NSWindow>,
) {
    let app = NSApplication::sharedApplication(mtm);
    let showing = showing.map(std::ptr::from_ref);
    let shown = app.windows().iter().any(|window| {
        closing.is_none_or(|closing| *window != *closing)
            && window.styleMask().contains(NSWindowStyleMask::Titled)
            && (window.isVisible()
                || window.isMiniaturized()
                || showing.is_some_and(|showing| std::ptr::eq(showing, Retained::as_ptr(&window))))
    });
    let policy = if shown {
        SHOWN_POLICY.get()
    } else {
        NSApplicationActivationPolicy::Accessory
    };
    if app.activationPolicy() != policy {
        app.setActivationPolicy(policy);
    }
}

/// The strip at the trailing end of the title bar: the state text and its switch.
pub fn titlebar_strip(
    state: &NSTextField,
    switch: &NSSwitch,
    state_width: f64,
) -> Retained<NSView> {
    let strip = NSView::new(state.mtm());
    let switch_width = switch.fittingSize().width;
    // `.tb-end`: the state line, a gap and the switch, with no space of its
    // own: the window gives the strip its place at the trailing end of the title bar.
    let gap = f64::from(tessera_ui_tables::macos::TITLEBAR_GAP);
    strip.setFrameSize(CGSize::new(
        state_width + gap + switch_width,
        f64::from(AppKitTable.spacing(Spacing::Page)),
    ));
    state.setTranslatesAutoresizingMaskIntoConstraints(false);
    switch.setTranslatesAutoresizingMaskIntoConstraints(false);
    strip.addSubview(state);
    strip.addSubview(switch);
    activate(&[
        state
            .leadingAnchor()
            .constraintEqualToAnchor(&strip.leadingAnchor()),
        state.widthAnchor().constraintEqualToConstant(state_width),
        state
            .centerYAnchor()
            .constraintEqualToAnchor(&strip.centerYAnchor()),
        switch
            .leadingAnchor()
            .constraintEqualToAnchor_constant(&state.trailingAnchor(), gap),
        switch
            .centerYAnchor()
            .constraintEqualToAnchor(&strip.centerYAnchor()),
    ]);
    strip
}

/// Names a native control for assistive technology: the label placed above a pop-up or
/// text box is a separate view that VoiceOver does not associate with it.
pub fn set_accessibility_label<V: NSAccessibility + Message>(control: &V, label: &str) {
    control.setAccessibilityLabel(Some(&NSString::from_str(label)));
}

/// Scrolls a control into view and focuses its first focusable descendant if needed.
pub fn focus_view(view: &NSView) {
    fn focus(view: &NSView, window: &NSWindow) -> bool {
        if view.acceptsFirstResponder() && window.makeFirstResponder(Some(view)) {
            view.scrollRectToVisible(view.bounds());
            return true;
        }
        view.subviews().iter().any(|child| focus(&child, window))
    }

    view.scrollRectToVisible(view.bounds());
    if let Some(window) = view.window() {
        focus(view, &window);
    }
}

/// Whether the keyboard focus is on `view` or inside it (a text box being edited).
pub fn holds_focus(view: &NSView) -> bool {
    view.window()
        .and_then(|window| window.firstResponder())
        .and_then(|responder| responder.downcast::<NSView>().ok())
        .is_some_and(|focused| focused.isDescendantOf(view))
}

/// A titled, closable, miniaturizable and resizable window that stays alive after the
/// user closes it, with the delegate that reports the close.
pub struct Window {
    window: Retained<NSWindow>,
    _delegate: Retained<WindowDelegate>,
    /// The fixed width and the smallest height of a [`Window::split`] window, as declared:
    /// [`Window::adopt_content_of`] takes them from here, never from the native window.
    width: f64,
    min_height: f64,
}

impl Window {
    /// A window of content size `size` showing `content`, with `min` as its smallest
    /// content size; `on_close` runs when the window is about to close.
    pub fn new(
        mtm: MainThreadMarker,
        title: &str,
        size: (f64, f64),
        min: Option<(f64, f64)>,
        content: &NSView,
        on_close: impl Fn() + 'static,
    ) -> Self {
        let style = NSWindowStyleMask::Titled
            | NSWindowStyleMask::Closable
            | NSWindowStyleMask::Miniaturizable
            | NSWindowStyleMask::Resizable;
        let this = Self::make(
            mtm,
            title,
            size,
            min.map_or(0.0, |(_, height)| height),
            style,
            false,
            on_close,
        );
        if let Some((width, height)) = min {
            this.window.setContentMinSize(CGSize::new(width, height));
        }
        this.window.setContentView(Some(content));
        this.window.center();
        this
    }

    fn make(
        mtm: MainThreadMarker,
        title: &str,
        size: (f64, f64),
        min_height: f64,
        style: NSWindowStyleMask,
        locked: bool,
        on_close: impl Fn() + 'static,
    ) -> Self {
        let window = crate::preferences::widgets::scroll::window(
            mtm,
            CGSize::new(size.0, size.1),
            style,
            locked,
        );
        // SAFETY: the window is owned by the returned `Window`, not by AppKit, so closing
        // it must not release it: it stays reusable until dropped.
        unsafe { window.setReleasedWhenClosed(false) };
        window.setTitle(&NSString::from_str(title));
        window.setLevel(window_level(Surface::Preferences));
        if locked {
            // The preferences window keeps the width the core declares: AppKit's green button
            // does not zoom it nor put it in full screen, also through the Window menu.
            window.setCollectionBehavior(NSWindowCollectionBehavior::FullScreenNone);
            if let Some(zoom) = window.standardWindowButton(NSWindowButton::ZoomButton) {
                zoom.setEnabled(false);
            }
        }
        let delegate: Retained<WindowDelegate> = {
            let this = WindowDelegate::alloc(mtm).set_ivars(WindowIvars {
                on_close: Box::new(on_close),
            });
            // SAFETY: `NSObject`'s `init` is valid for a freshly allocated subclass instance.
            unsafe { msg_send![super(this), init] }
        };
        window.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        Self {
            window,
            _delegate: delegate,
            width: size.0,
            min_height,
        }
    }

    /// The native window.
    pub fn native(&self) -> &NSWindow {
        &self.window
    }

    /// Where the window is and how big: kept across a rebuild so a language switch
    /// does not move or resize it.
    pub fn frame(&self) -> CGRect {
        self.window.frame()
    }

    /// Puts the window at `frame` without animating.
    pub fn set_frame(&self, frame: CGRect) {
        self.window.setFrame_display(frame, false);
    }

    /// Whether the window is on screen.
    pub fn is_visible(&self) -> bool {
        self.window.isVisible()
    }

    /// Whether the window sits in the Dock (`isVisible` is NO then).
    pub fn is_miniaturized(&self) -> bool {
        self.window.isMiniaturized()
    }

    /// The view that takes the keyboard focus when the window first shows: without one AppKit
    /// gives it to the first control of the key loop, which is the search box.
    pub fn set_initial_focus(&self, view: &NSView) {
        self.window.setInitialFirstResponder(Some(view));
    }

    /// Brings the window to the front.
    pub fn show(&self) {
        self.window.makeKeyAndOrderFront(None);
        sync_activation_policy(self.window.mtm(), None, None);
    }

    /// Brings the window to the front for the user: the app becomes a regular one, the window
    /// is ordered front and made key, then the app activates.
    ///
    /// AppKit needs this order. A menu-bar agent ignores the activation, a change of the policy
    /// after the window was ordered front lowers the window again, and the window server
    /// refuses to bring forward a regular app that shows no window yet.
    pub fn show_in_front(&self) {
        sync_activation_policy(self.window.mtm(), None, Some(&self.window));
        self.window.makeKeyAndOrderFront(None);
        // Still raise it if the system refuses the activation below.
        self.window.orderFrontRegardless();
        FRONT_TAP.with_borrow(|tap| {
            if let Some(tap) = tap {
                let app = NSApplication::sharedApplication(self.window.mtm());
                tap(FrontOrdered {
                    policy: app.activationPolicy(),
                    on_screen: self.window.isVisible(),
                });
            }
        });
        crate::platform::runloop::activate();
    }

    /// Ends the editing of a text box of the window, committing it.
    pub fn end_editing(&self) {
        self.window.makeFirstResponder(None);
    }

    /// Takes the content of `fresh`, a window [`Window::split`] made and never showed: its
    /// page, title-bar accessories, title and size limits. This window stays the one on
    /// screen, so a rebuild is never a second window: its place, level, key state and delegate
    /// stay, and so does the height the user chose; the width is the one `fresh` has.
    /// Neither activates the application nor raises the window above others.
    pub fn adopt_content_of(&self, fresh: &Window) {
        let frame = self.window.frame();
        let width = fresh.width;
        let min = CGSize::new(width, fresh.min_height);
        let max = CGSize::new(width, f64::MAX);
        let controller = fresh.window.contentViewController();
        fresh.window.setContentViewController(None);
        let accessories = fresh.window.titlebarAccessoryViewControllers();
        for _ in 0..accessories.len() {
            fresh.window.removeTitlebarAccessoryViewControllerAtIndex(0);
        }
        for _ in 0..self.window.titlebarAccessoryViewControllers().len() {
            self.window.removeTitlebarAccessoryViewControllerAtIndex(0);
        }
        self.window.setContentViewController(controller.as_deref());
        self.window.setContentMinSize(min);
        self.window.setContentMaxSize(max);
        for accessory in accessories {
            self.window.addTitlebarAccessoryViewController(&accessory);
        }
        self.window.setTitle(&fresh.window.title());
        let initial = fresh.window.initialFirstResponder();
        self.window.setInitialFirstResponder(initial.as_deref());
        // The new content may come without a responder chain, the window itself holding the
        // keys: only a window becoming key names its first responder alone.
        let window_ptr = Retained::as_ptr(&self.window).cast::<()>();
        let lost = self.window.firstResponder().is_none_or(|responder| {
            std::ptr::eq(Retained::as_ptr(&responder).cast::<()>(), window_ptr)
        });
        if lost && let Some(initial) = &initial {
            self.window.makeFirstResponder(Some(&***initial));
        }
        // The controller sized the window to its view: the place and the height stay.
        self.set_frame(CGRect::new(
            frame.origin,
            CGSize::new(width, frame.size.height),
        ));
        sync_activation_policy(self.window.mtm(), None, None);
    }

    /// Sets the title of the window.
    pub fn set_title(&self, title: &str) {
        self.window.setTitle(&NSString::from_str(title));
    }

    /// Closes the window, or ends the sheet it is; it can be shown again.
    pub fn close(&self) {
        if let Some(parent) = self.window.sheetParent() {
            parent.endSheet(&self.window);
            self.window.orderOut(None);
        } else {
            self.window.close();
        }
    }

    /// Puts `content` at the trailing end of the title bar.
    pub fn add_titlebar_accessory(&self, mtm: MainThreadMarker, content: &NSView) {
        let controller = NSTitlebarAccessoryViewController::new(mtm);
        controller.setLayoutAttribute(NSLayoutAttribute::Trailing);
        controller.setView(content);
        self.window.addTitlebarAccessoryViewController(&controller);
    }
}
