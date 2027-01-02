// SPDX-License-Identifier: GPL-3.0-or-later
//! Helpers that inspect native AppKit output in macOS tests.

pub mod app_windows;
pub mod notification_center;

pub mod thumbnail {
    use objc2::AnyThread;
    use objc2_app_kit::{NSBitmapImageRep, NSDeviceRGBColorSpace, NSGraphicsContext, NSImage};
    use objc2_foundation::{NSPoint, NSRect};

    /// The RGBA pixels of `image` drawn at 1x, rows from the top, premultiplied by alpha.
    pub fn pixels(image: &NSImage) -> Vec<[u8; 4]> {
        let size = image.size();
        let (width, height) = (size.width as isize, size.height as isize);
        // SAFETY: null planes ask AppKit to allocate an 8-bit RGBA buffer of the given size;
        // `NSDeviceRGBColorSpace` is an AppKit constant, never mutated.
        let bitmap = unsafe {
            NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
                NSBitmapImageRep::alloc(),
                std::ptr::null_mut(),
                width,
                height,
                8,
                4,
                true,
                false,
                NSDeviceRGBColorSpace,
                0,
                0,
            )
        }
        .expect("an RGBA bitmap");
        let context =
            NSGraphicsContext::graphicsContextWithBitmapImageRep(&bitmap).expect("a context");
        NSGraphicsContext::saveGraphicsState_class();
        NSGraphicsContext::setCurrentContext(Some(&context));
        image.drawInRect(NSRect::new(NSPoint::new(0.0, 0.0), size));
        context.flushGraphics();
        NSGraphicsContext::restoreGraphicsState_class();
        let row = bitmap.bytesPerRow() as usize;
        let data = bitmap.bitmapData();
        // SAFETY: `bitmapData` points at `bytesPerRow * pixelsHigh` bytes owned by `bitmap`,
        // alive for this borrow.
        let bytes = unsafe { std::slice::from_raw_parts(data, row * height as usize) };
        bytes
            .chunks(row)
            .flat_map(|line| line[..width as usize * 4].chunks(4))
            .map(|pixel| [pixel[0], pixel[1], pixel[2], pixel[3]])
            .collect()
    }

    /// How many pixels `image` paints (alpha above zero) at 1x.
    pub fn painted(image: &NSImage) -> usize {
        pixels(image).iter().filter(|pixel| pixel[3] > 0).count()
    }
}

/// A preview that leaves the screen, the keyboard and the pointer to the person at the Mac.
pub mod quiet {
    use std::mem::transmute;
    use std::sync::OnceLock;

    use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, Sel};
    use objc2::{ClassType, sel};
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSWindow};

    static SET_POLICY: OnceLock<Imp> = OnceLock::new();
    static ORDER_FRONT: OnceLock<Imp> = OnceLock::new();
    static ORDER_FRONT_FOR: OnceLock<Imp> = OnceLock::new();
    static ORDER_BESIDE: OnceLock<Imp> = OnceLock::new();
    static ADD_CHILD: OnceLock<Imp> = OnceLock::new();
    static BEGIN_SHEET: OnceLock<Imp> = OnceLock::new();
    static SET_ALPHA: OnceLock<Imp> = OnceLock::new();

    /// From here on no window of this process is seen, takes a click or takes the keyboard, and
    /// the process never comes to the front. The windows stay ordered in, so AppKit lays them out
    /// and their views can be read. Call it on the main thread before the first window opens.
    pub fn begin() {
        // SAFETY: each function below has the signature of the method it stands in for, and the
        // caller runs this before AppKit calls any of them.
        unsafe {
            let back: Imp = transmute(stay_back as extern "C-unwind" fn(_, _));
            let back_from_others: Imp =
                transmute(stay_back_from_others as extern "C-unwind" fn(_, _, _));
            let accessory: Imp = transmute(stay_accessory as extern "C-unwind" fn(_, _, _) -> _);
            let clear: Imp = transmute(stay_clear as extern "C-unwind" fn(_, _, _));
            let front: Imp = transmute(order_unseen as extern "C-unwind" fn(_, _));
            let front_for: Imp = transmute(order_unseen_for as extern "C-unwind" fn(_, _, _));
            let shown: Imp = transmute(show_unseen as extern "C-unwind" fn(_, _, _));
            let beside: Imp = transmute(order_unseen_beside as extern "C-unwind" fn(_, _, _, _));
            let child: Imp = transmute(add_unseen_child as extern "C-unwind" fn(_, _, _, _));
            let sheet: Imp = transmute(begin_unseen_sheet as extern "C-unwind" fn(_, _, _, _));

            let app = NSApplication::class();
            replace(app, sel!(activate), back);
            replace(app, sel!(activateIgnoringOtherApps:), back_from_others);
            let _ = SET_POLICY.set(replace(app, sel!(setActivationPolicy:), accessory));

            let window = NSWindow::class();
            let _ = SET_ALPHA.set(replace(window, sel!(setAlphaValue:), clear));
            let _ = ORDER_FRONT.set(replace(window, sel!(orderFrontRegardless), front));
            let _ = ORDER_FRONT_FOR.set(replace(window, sel!(orderFront:), shown));
            let _ = ORDER_BESIDE.set(replace(window, sel!(orderWindow:relativeTo:), beside));
            let _ = ADD_CHILD.set(replace(window, sel!(addChildWindow:ordered:), child));
            replace(window, sel!(makeKeyAndOrderFront:), front_for);
            replace(window, sel!(makeKeyWindow), back);
            let _ = BEGIN_SHEET.set(replace(window, sel!(beginSheet:completionHandler:), sheet));
        }
    }

    /// # Safety
    /// `with` must have the signature of `method`.
    unsafe fn replace(class: &AnyClass, method: Sel, with: Imp) -> Imp {
        let method = class.instance_method(method).expect("an AppKit method");
        // SAFETY: the caller answers for the signature.
        unsafe { method.set_implementation(with) }
    }

    extern "C-unwind" fn stay_back(_: &AnyObject, _: Sel) {}

    extern "C-unwind" fn stay_back_from_others(_: &AnyObject, _: Sel, _: Bool) {}

    extern "C-unwind" fn stay_accessory(app: &AnyObject, method: Sel, _: isize) -> Bool {
        let set = SET_POLICY.get().expect("the replaced method");
        // SAFETY: the method AppKit had here, with its own signature.
        let set: extern "C-unwind" fn(&AnyObject, Sel, isize) -> Bool = unsafe { transmute(*set) };
        set(app, method, NSApplicationActivationPolicy::Accessory.0)
    }

    /// A window that fades in, such as the notice, stays unseen too.
    extern "C-unwind" fn stay_clear(window: &NSWindow, method: Sel, _: f64) {
        let set = SET_ALPHA.get().expect("the replaced method");
        // SAFETY: the method AppKit had here, with its own signature.
        let set: extern "C-unwind" fn(&NSWindow, Sel, f64) = unsafe { transmute(*set) };
        set(window, method, 0.0);
    }

    fn hide(window: &NSWindow) {
        window.setAlphaValue(0.0);
        window.setIgnoresMouseEvents(true);
    }

    extern "C-unwind" fn order_unseen(window: &NSWindow, _: Sel) {
        hide(window);
        let order = ORDER_FRONT.get().expect("the replaced method");
        // SAFETY: the method AppKit had here, with its own signature.
        let order: extern "C-unwind" fn(&NSWindow, Sel) = unsafe { transmute(*order) };
        order(window, sel!(orderFrontRegardless));
    }

    extern "C-unwind" fn order_unseen_for(window: &NSWindow, method: Sel, _: *mut AnyObject) {
        order_unseen(window, method);
    }

    extern "C-unwind" fn show_unseen(window: &NSWindow, method: Sel, sender: *mut AnyObject) {
        hide(window);
        let show = ORDER_FRONT_FOR.get().expect("the replaced method");
        // SAFETY: the method AppKit had here, with its own signature.
        let show: extern "C-unwind" fn(&NSWindow, Sel, *mut AnyObject) =
            unsafe { transmute(*show) };
        show(window, method, sender);
    }

    extern "C-unwind" fn order_unseen_beside(
        window: &NSWindow,
        method: Sel,
        place: isize,
        other: isize,
    ) {
        hide(window);
        let order = ORDER_BESIDE.get().expect("the replaced method");
        // SAFETY: the method AppKit had here, with its own signature.
        let order: extern "C-unwind" fn(&NSWindow, Sel, isize, isize) =
            unsafe { transmute(*order) };
        order(window, method, place, other);
    }

    /// A child window comes to the screen with its parent and has an opacity of its own.
    extern "C-unwind" fn add_unseen_child(
        window: &NSWindow,
        method: Sel,
        child: &NSWindow,
        place: isize,
    ) {
        hide(child);
        let add = ADD_CHILD.get().expect("the replaced method");
        // SAFETY: the method AppKit had here, with its own signature.
        let add: extern "C-unwind" fn(&NSWindow, Sel, &NSWindow, isize) =
            unsafe { transmute(*add) };
        add(window, method, child, place);
    }

    extern "C-unwind" fn begin_unseen_sheet(
        window: &NSWindow,
        method: Sel,
        sheet: &NSWindow,
        done: *mut AnyObject,
    ) {
        hide(sheet);
        let begin = BEGIN_SHEET.get().expect("the replaced method");
        // SAFETY: the method AppKit had here, with its own signature.
        let begin: extern "C-unwind" fn(&NSWindow, Sel, &NSWindow, *mut AnyObject) =
            unsafe { transmute(*begin) };
        begin(window, method, sheet, done);
    }
}

/// What a harness reads of a live `NSStatusItem`: its menu, its button and the mark on it.
pub mod status_item {
    use objc2::MainThreadMarker;
    use objc2::rc::Retained;
    use objc2_app_kit::{NSAccessibility, NSMenu, NSStatusItem};
    use objc2_foundation::NSRect;

    /// What the status button shows.
    #[derive(Debug)]
    pub struct ButtonMark {
        /// Size of the image in points.
        pub points: (f64, f64),
        /// Pixel size of each representation.
        pub pixels: Vec<(isize, isize)>,
        pub template: bool,
        pub description: Option<String>,
        /// The button's own VoiceOver label.
        pub label: Option<String>,
    }

    fn main_thread() -> MainThreadMarker {
        MainThreadMarker::new().expect("a status item is read on the main thread")
    }

    /// The attached menu.
    pub fn attached_menu(item: &NSStatusItem) -> Option<Retained<NSMenu>> {
        item.menu(main_thread())
    }

    /// The status button's frame in screen coordinates (AppKit, origin bottom left).
    pub fn button_screen_frame(item: &NSStatusItem) -> Option<NSRect> {
        let button = item.button(main_thread())?;
        let window = button.window()?;
        Some(window.convertRectToScreen(button.convertRect_toView(button.bounds(), None)))
    }

    /// Whether the menu bar shows the item (`NSStatusItem.isVisible`).
    pub fn item_visible(item: &NSStatusItem) -> bool {
        item.isVisible()
    }

    /// The mark on the status button: its size in points, the pixel size of each
    /// representation, whether it is a template, its accessibility description and the
    /// button's own VoiceOver label.
    pub fn button_mark(item: &NSStatusItem) -> Option<ButtonMark> {
        let button = item.button(main_thread())?;
        let image = button.image()?;
        let size = image.size();
        Some(ButtonMark {
            points: (size.width, size.height),
            pixels: image
                .representations()
                .iter()
                .map(|rep| (rep.pixelsWide(), rep.pixelsHigh()))
                .collect(),
            template: image.isTemplate(),
            description: image
                .accessibilityDescription()
                .map(|text| text.to_string()),
            label: button.accessibilityLabel().map(|text| text.to_string()),
        })
    }

    /// The status button's tooltip.
    pub fn button_tooltip(item: &NSStatusItem) -> Option<String> {
        Some(item.button(main_thread())?.toolTip()?.to_string())
    }

    /// Clicks the status button (opens the menu); false when there is none.
    pub fn click_button(item: &NSStatusItem) -> bool {
        item.button(main_thread()).is_some_and(|button| {
            // SAFETY: `performClick:` takes an optional sender; none is needed.
            unsafe { button.performClick(None) };
            true
        })
    }
}

/// Presses a labeled button in a visible window owned by this test process.
pub fn press_own_button(label: &str) -> Option<bool> {
    use objc2::MainThreadMarker;
    use objc2::rc::Retained;
    use objc2_app_kit::{NSAccessibilityButton, NSApplication, NSButton, NSView};

    fn find(view: &NSView, label: &str) -> Option<Retained<NSButton>> {
        view.subviews().iter().find_map(|child| {
            if child
                .downcast_ref::<NSButton>()
                .is_some_and(|button| button.title().to_string() == label)
            {
                child.downcast::<NSButton>().ok()
            } else {
                find(&child, label)
            }
        })
    }

    let app = NSApplication::sharedApplication(MainThreadMarker::new()?);
    app.windows()
        .iter()
        .filter(|window| window.isVisible())
        .find_map(|window| {
            let content = window.contentView()?;
            let button = find(&content, label)?;
            Some(button.accessibilityPerformPress())
        })
}
