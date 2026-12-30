// SPDX-License-Identifier: GPL-3.0-or-later
//! The `NSStatusItem` realization, bound to the main thread.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::OnceLock;

use crate::error::NativeError;
use crate::tray::icon::StatusIcon;
use tessera_ui::toolkit::layout::TranslationTable;
use tessera_ui::toolkit::names::Measure;
use tessera_ui_tables::macos::AppKitTable;

use block2::RcBlock;
use dispatch2::MainThreadBound;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{
    AllocAnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel,
};
use objc2_app_kit::{
    NSAccessibility, NSBitmapImageRep, NSCellImagePosition, NSControlStateValueOn,
    NSEventModifierFlags, NSImage, NSMenu, NSMenuDidBeginTrackingNotification,
    NSMenuDidEndTrackingNotification, NSMenuItem, NSStatusBar, NSStatusItem,
    NSVariableStatusItemLength,
};
use objc2_foundation::{
    NSData, NSNotification, NSNotificationCenter, NSNotificationName, NSObject, NSObjectProtocol,
    NSSize, NSString,
};
use std::ptr::NonNull;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::{Symbol, Tree};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::tray::{tooltip_text, tray_items};
use tessera_ui::tray::app_menu::AppMenuModel;
use tessera_ui::tray::{
    KeyEquivalent, MenuEntry, PlanKey, TrayAction, TrayActionCallback, TrayError, TrayFailure,
    TrayIcon, plan_menu,
};

#[derive(Default)]
struct Ivars {
    /// Menu item `tag` indexes this list; rebuilt with every menu.
    actions: RefCell<Vec<TrayAction>>,
    sink: RefCell<Option<TrayActionCallback>>,
}

define_class!(
    // SAFETY: `NSObject` has no subclassing requirements; `MenuTarget` adds only ivars and no `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "TesseraStatusMenuTarget"]
    #[ivars = Ivars]
    struct MenuTarget;

    // SAFETY: `NSObjectProtocol` has no extra requirements.
    unsafe impl NSObjectProtocol for MenuTarget {}

    impl MenuTarget {
        // SAFETY: `sender: &NSMenuItem` holds because `fire:` is only ever set as the
        // action of `NSMenuItem`s built in `build_menu`.
        #[unsafe(method(fire:))]
        fn fire(&self, sender: &NSMenuItem) {
            let action = usize::try_from(sender.tag())
                .ok()
                .and_then(|index| self.ivars().actions.borrow().get(index).cloned());
            let sink = self.ivars().sink.borrow().clone();
            if let (Some(action), Some(sink)) = (action, sink) {
                sink(action);
            }
        }
    }
);

impl MenuTarget {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Ivars::default());
        // SAFETY: `NSObject`'s `init` is valid for a freshly allocated subclass instance.
        unsafe { msg_send![super(this), init] }
    }
}

/// The main-thread state of one backend: the backend is `Send + Sync`
/// (`NativeTrayBackend`) and AppKit objects are main-thread-only, so it is bound to the
/// main thread, made there on first use.
#[derive(Debug, Default)]
pub struct Owner(OnceLock<MainThreadBound<RefCell<Tray>>>);

impl Owner {
    fn tray(&self, mtm: MainThreadMarker) -> &RefCell<Tray> {
        self.0
            .get_or_init(|| MainThreadBound::new(RefCell::default(), mtm))
            .get(mtm)
    }
}

#[derive(Default)]
struct Tray {
    /// Where menu actions go; may arrive before the first `NSStatusItem` exists.
    sink: Option<TrayActionCallback>,
    status: Option<Status>,
}

/// The `NSStatusItem` and its menu bookkeeping; dropping it takes the item off the bar.
struct Status {
    item: Retained<NSStatusItem>,
    /// Target of the attached menu; owns the action list its tags index.
    current_target: Option<Retained<MenuTarget>>,
    /// Targets of replaced menus. `NSMenuItem` holds its target weakly and AppKit
    /// posts end-of-tracking before it sends the chosen action, so they are
    /// released only by the next update that finds no menu tracking.
    retired_targets: Vec<Retained<MenuTarget>>,
    /// The status menu while it is open: a replaced menu stays tracked until its own end.
    tracked: Rc<RefCell<Option<Retained<NSMenu>>>>,
    observers: Vec<Retained<ProtocolObject<dyn NSObjectProtocol>>>,
}

impl Drop for Status {
    fn drop(&mut self) {
        for observer in &self.observers {
            // SAFETY: `observer` came from `addObserverForName:...` on the default center.
            unsafe {
                NSNotificationCenter::defaultCenter()
                    .removeObserver(AsRef::<AnyObject>::as_ref(&**observer));
            }
        }
        NSStatusBar::systemStatusBar().removeStatusItem(&self.item);
    }
}

/// Observes menu tracking process-wide but reacts only to `item`'s own menu.
fn track(
    name: &NSNotificationName,
    tracking: bool,
    item: Retained<NSStatusItem>,
    tracked: Rc<RefCell<Option<Retained<NSMenu>>>>,
) -> Retained<ProtocolObject<dyn NSObjectProtocol>> {
    let block = RcBlock::new(move |notification: NonNull<NSNotification>| {
        // SAFETY: AppKit hands the block a live notification for the duration of the call.
        let menu = unsafe { notification.as_ref() }
            .object()
            .and_then(|object| object.downcast::<NSMenu>().ok());
        let (Some(menu), Some(mtm)) = (menu, MainThreadMarker::new()) else {
            return;
        };
        if let Ok(mut tracked) = tracked.try_borrow_mut() {
            if !tracking {
                if tracked.as_ref() == Some(&menu) {
                    *tracked = None;
                }
            } else if item.menu(mtm).as_ref() == Some(&menu) {
                *tracked = Some(menu);
            }
        }
    });
    // SAFETY: the block is `'static` and touches only the main-thread objects it owns.
    unsafe {
        NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
            Some(name),
            None,
            None,
            &block,
        )
    }
}

fn main_thread() -> Result<MainThreadMarker, TrayError> {
    MainThreadMarker::new().ok_or_else(|| {
        TrayError::ServiceUnavailable(TrayFailure::Host(
            NativeError::StatusItemMainThread.to_string(),
        ))
    })
}

pub fn available() -> bool {
    MainThreadMarker::new().is_some()
}

pub fn set_sink(owner: &Owner, sink: TrayActionCallback) {
    // The state is main-thread-bound: off the main thread the sink would be lost.
    debug_assert!(
        MainThreadMarker::new().is_some(),
        "set_sink must run on the main thread"
    );
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let about = sink.clone();
    crate::runloop::set_about_handler(Rc::new(move || {
        about(AppMenuModel::ABOUT_ACTION);
    }));
    let mut tray = owner.tray(mtm).borrow_mut();
    if let Some(status) = &tray.status {
        for target in status.current_target.iter().chain(&status.retired_targets) {
            *target.ivars().sink.borrow_mut() = Some(sink.clone());
        }
    }
    tray.sink = Some(sink);
}

/// Marks `item` with a warning symbol; `reason` is what VoiceOver and the hover tip say.
/// The SF Symbols name of a core symbol the status item draws.
fn sf_symbol_name(symbol: Symbol) -> Option<&'static str> {
    match symbol {
        Symbol::Warning => Some("exclamationmark.triangle"),
        _ => None,
    }
}

fn mark_attention(item: &NSMenuItem, reason: &str) {
    let reason = NSString::from_str(reason);
    // A missing symbol (an older macOS) leaves the tip, which still says why.
    if let Some(image) = NSImage::imageWithSystemSymbolName_accessibilityDescription(
        &NSString::from_str(sf_symbol_name(Symbol::Warning).expect("the warning has an SF symbol")),
        Some(&reason),
    ) {
        crate::thumbnail::show_in_menu(item, Some(&image));
    }
    item.setToolTip(Some(&reason));
}

/// Gives `item` the key combination `key` names: its character and its modifier mask (the
/// AppKit spelling of the key equivalent the core decides).
pub fn set_key_equivalent(item: &NSMenuItem, key: &KeyEquivalent) {
    item.setKeyEquivalent(&NSString::from_str(&appkit_key(key.key)));
    let mut mask = NSEventModifierFlags::empty();
    mask.set(NSEventModifierFlags::Control, key.control);
    mask.set(NSEventModifierFlags::Option, key.alt);
    mask.set(NSEventModifierFlags::Shift, key.shift);
    mask.set(NSEventModifierFlags::Command, key.super_key);
    item.setKeyEquivalentModifierMask(mask);
}

/// AppKit writes the function and navigation keys as private-use characters
/// (`NSUpArrowFunctionKey` .. `NSF35FunctionKey`, `U+F700` .. `U+F726`, and so on).
fn appkit_key(key: PlanKey) -> String {
    let private = |code: u32| char::from_u32(code).map(String::from).unwrap_or_default();
    match key {
        PlanKey::Char(character) => character.to_string(),
        PlanKey::Function(number) => private(0xF704 + u32::from(number) - 1),
        PlanKey::Return => "\r".into(),
        PlanKey::Escape => "\u{1b}".into(),
        PlanKey::Tab => "\t".into(),
        PlanKey::BackSpace => "\u{8}".into(),
        PlanKey::Space => " ".into(),
        PlanKey::Up => private(0xF700),
        PlanKey::Down => private(0xF701),
        PlanKey::Left => private(0xF702),
        PlanKey::Right => private(0xF703),
        PlanKey::Insert => private(0xF727),
        PlanKey::Delete => private(0xF728),
        PlanKey::Home => private(0xF729),
        PlanKey::End => private(0xF72B),
        PlanKey::PageUp => private(0xF72C),
        PlanKey::PageDown => private(0xF72D),
    }
}

fn build_menu(
    mtm: MainThreadMarker,
    target: &MenuTarget,
    entries: &[MenuEntry<'_>],
    drawn: &DrawnValues,
) -> Retained<NSMenu> {
    let menu = NSMenu::new(mtm);
    // Items are enabled explicitly from the model, not through responder validation.
    menu.setAutoenablesItems(false);
    for entry in entries {
        let MenuEntry::Item {
            title,
            enabled,
            checked,
            tag,
            key,
            submenu,
            layout,
            attention,
            ..
        } = entry
        else {
            menu.addItem(&NSMenuItem::separatorItem(mtm));
            continue;
        };
        let title = NSString::from_str(title);
        // SAFETY: a valid title, an optional `fire:` selector implemented by the target,
        // and an empty key equivalent, as `initWithTitle:action:keyEquivalent:` requires.
        let item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                &title,
                tag.map(|_| sel!(fire:)),
                &NSString::from_str(""),
            )
        };
        item.setEnabled(*enabled);
        if *checked {
            item.setState(NSControlStateValueOn);
        }
        if let Some(key) = key {
            set_key_equivalent(&item, key);
        }
        if let Some(plan) =
            layout.and_then(|layout| tessera_ui::preview::tiles::menu_thumbnail_plan(layout, drawn))
        {
            crate::thumbnail::show_in_menu(&item, Some(&crate::thumbnail::menu(&plan)));
        }
        if let Some(reason) = attention {
            mark_attention(&item, reason);
        }
        if let Some(tag) = tag {
            item.setTag(*tag);
            // SAFETY: `target` outlives the menu (both owned by `State`), and `fire:` exists on it.
            unsafe { item.setTarget(Some(AsRef::<AnyObject>::as_ref(target))) };
        }
        if let Some(children) = submenu {
            item.setSubmenu(Some(&build_menu(mtm, target, children, drawn)));
        }
        menu.addItem(&item);
    }
    menu
}

/// Builds the menu-bar image for `icon`: the coloured Tessera mark, one for light and dark
/// bars, with a 1x and a 2x representation of the same size in points, so it is sharp on
/// both. It is not a template: the colours are the mark.
fn symbol_image(icon: StatusIcon, description: &NSString) -> Result<Retained<NSImage>, TrayError> {
    let side = f64::from(AppKitTable.metric(Measure::StatusItemSide));
    let image = NSImage::initWithSize(NSImage::alloc(), NSSize::new(side, side));
    for scale in [1, 2] {
        let rep = NSBitmapImageRep::imageRepWithData(&NSData::with_bytes(icon.png(scale)))
            .ok_or_else(|| {
                TrayError::ServiceUnavailable(TrayFailure::Host(
                    NativeError::StatusSymbolMissing { name: icon.name() }.to_string(),
                ))
            })?;
        // The pixel size differs; the size in points is what lets AppKit pick the right one.
        rep.setSize(NSSize::new(side, side));
        image.addRepresentation(&rep);
    }
    image.setAccessibilityDescription(Some(description));
    image.setTemplate(false);
    Ok(image)
}

pub fn set(
    owner: &Owner,
    icon: TrayIcon,
    tree: &Tree,
    localizer: &Localizer,
    drawn: &DrawnValues,
) -> Result<(), TrayError> {
    let mtm = main_thread()?;
    let items = tray_items(tree, localizer);
    let name = NSString::from_str(&tooltip_text(tree, localizer));
    let image = symbol_image(StatusIcon::from(icon), &name)?;
    let mut tray = owner.tray(mtm).borrow_mut();
    let Tray { sink, status } = &mut *tray;
    let status = status.get_or_insert_with(|| {
        let item = NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
        let tracked = Rc::default();
        // SAFETY: AppKit's notification-name constants, never mutated.
        let (begin, end) = unsafe {
            (
                NSMenuDidBeginTrackingNotification,
                NSMenuDidEndTrackingNotification,
            )
        };
        Status {
            observers: vec![
                track(begin, true, item.clone(), Rc::clone(&tracked)),
                track(end, false, item.clone(), Rc::clone(&tracked)),
            ],
            item,
            current_target: None,
            retired_targets: Vec::new(),
            tracked,
        }
    });
    // Build a fresh MenuTarget for this specific menu generation so that
    // tags in an already-open menu never resolve against a subsequent menu's
    // rebuilt actions vector.
    let target = MenuTarget::new(mtm);
    *target.ivars().sink.borrow_mut() = sink.clone();
    let (entries, actions) = plan_menu(&items);
    let menu = build_menu(mtm, &target, &entries, drawn);
    *target.ivars().actions.borrow_mut() = actions;
    status.item.setMenu(Some(&menu));
    status
        .retired_targets
        .extend(status.current_target.replace(target));
    if status.tracked.borrow().is_none() {
        status.retired_targets.clear();
    }
    let button = status.item.button(mtm).ok_or_else(|| {
        TrayError::ServiceUnavailable(TrayFailure::Host(
            NativeError::StatusItemNoButton.to_string(),
        ))
    })?;
    button.setImage(Some(&image));
    button.setImagePosition(NSCellImagePosition::ImageOnly);
    // The image is the only visible content; VoiceOver reads the label.
    button.setToolTip(Some(&name));
    button.setAccessibilityLabel(Some(&name));
    Ok(())
}

pub fn remove(owner: &Owner) -> Result<(), TrayError> {
    let mtm = main_thread()?;
    // Dropped after the borrow ends: `Status::drop` takes the item off the bar.
    let status = owner.tray(mtm).borrow_mut().status.take();
    drop(status);
    Ok(())
}

mod inspect;
#[cfg(test)]
mod key_tests {
    use super::{PlanKey, appkit_key};

    #[test]
    fn named_keys_map_to_the_characters_appkit_reserves_for_them() {
        for (key, expected) in [
            (PlanKey::Return, "\r"),
            (PlanKey::Escape, "\u{1b}"),
            (PlanKey::Tab, "\t"),
            (PlanKey::BackSpace, "\u{8}"),
            (PlanKey::Delete, "\u{f728}"),
            (PlanKey::Left, "\u{f702}"),
            (PlanKey::PageUp, "\u{f72c}"),
            (PlanKey::Function(1), "\u{f704}"),
            (PlanKey::Function(12), "\u{f70f}"),
            (PlanKey::Char('t'), "t"),
        ] {
            assert_eq!(appkit_key(key), expected);
        }
    }
}

#[cfg(test)]
mod artwork_rendering {
    use super::*;
    use objc2_app_kit::{
        NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSBezierPath, NSColor,
        NSDeviceRGBColorSpace, NSGraphicsContext,
    };
    use tessera_ui::thumbnail::Thumbnail;

    pub(super) fn luminance(rgb: [u8; 3]) -> f64 {
        let linear = rgb.map(|value| {
            let s = f64::from(value) / 255.0;
            if s <= 0.04045 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2]
    }

    pub(super) fn rendered(
        image: &NSImage,
        side: u32,
        pixels: u32,
        background: [u8; 3],
        dark: bool,
    ) -> Thumbnail {
        use objc2_foundation::{NSPoint, NSRect};
        // SAFETY: null planes ask AppKit to allocate the specified RGBA image.
        let bitmap = unsafe {
            NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
                NSBitmapImageRep::alloc(), std::ptr::null_mut(), pixels as isize, pixels as isize,
                8, 4, true, false, NSDeviceRGBColorSpace, 0, 0,
            )
        }.unwrap();
        let size = NSSize::new(f64::from(side), f64::from(side));
        bitmap.setSize(size);
        let context = NSGraphicsContext::graphicsContextWithBitmapImageRep(&bitmap).unwrap();
        // SAFETY: these are immutable AppKit constants.
        let appearance = NSAppearance::appearanceNamed(unsafe {
            if dark {
                NSAppearanceNameDarkAqua
            } else {
                NSAppearanceNameAqua
            }
        })
        .unwrap();
        appearance.performAsCurrentDrawingAppearance(&block2::StackBlock::new(|| {
            NSGraphicsContext::saveGraphicsState_class();
            NSGraphicsContext::setCurrentContext(Some(&context));
            NSColor::colorWithSRGBRed_green_blue_alpha(
                f64::from(background[0]) / 255.0,
                f64::from(background[1]) / 255.0,
                f64::from(background[2]) / 255.0,
                1.0,
            )
            .setFill();
            NSBezierPath::fillRect(NSRect::new(NSPoint::new(0.0, 0.0), size));
            image.drawInRect(NSRect::new(NSPoint::new(0.0, 0.0), size));
            context.flushGraphics();
            NSGraphicsContext::restoreGraphicsState_class();
        }));
        let mut rgba = Vec::with_capacity((pixels * pixels * 4) as usize);
        for y in 0..pixels {
            for x in 0..pixels {
                let color = bitmap.colorAtX_y(x as isize, y as isize).unwrap();
                rgba.extend(
                    [
                        color.redComponent(),
                        color.greenComponent(),
                        color.blueComponent(),
                        color.alphaComponent(),
                    ]
                    .map(|c| (c * 255.0).round() as u8),
                );
            }
        }
        Thumbnail {
            width: pixels as usize,
            height: pixels as usize,
            rgba,
        }
    }
}

#[cfg(test)]
mod artwork_tests {
    use super::artwork_rendering::{luminance, rendered};
    use super::*;
    use objc2_app_kit::NSImageRep;
    use tessera_ui::preview::artwork::Playback;
    use tessera_ui::thumbnail::Thumbnail;
    use tessera_ui_test_support::conformance::assert_artwork_pixels;

    #[test]
    fn menu_bar_images_match_the_neutral_raster_and_contrast_in_both_appearances() {
        for (icon, state) in [
            (StatusIcon::TilingOn, TrayIcon::Enabled),
            (StatusIcon::TilingOff, TrayIcon::Disabled),
        ] {
            let image = symbol_image(icon, &NSString::from_str("Tessera")).unwrap();
            assert!(!image.isTemplate());
            let side = AppKitTable.metric(Measure::StatusItemSide);
            for scale in [1, 2] {
                let pixels = side * scale;
                let rep = image
                    .representations()
                    .iter()
                    .filter_map(|rep: Retained<NSImageRep>| rep.downcast::<NSBitmapImageRep>().ok())
                    .find(|rep| {
                        rep.pixelsWide() == pixels as isize && rep.pixelsHigh() == pixels as isize
                    })
                    .expect("scale-specific bitmap representation");
                let mut rgba = Vec::with_capacity((pixels * pixels * 4) as usize);
                for y in 0..pixels {
                    for x in 0..pixels {
                        let color = rep.colorAtX_y(x as isize, y as isize).unwrap();
                        rgba.extend(
                            [
                                color.redComponent(),
                                color.greenComponent(),
                                color.blueComponent(),
                                color.alphaComponent(),
                            ]
                            .map(|c| (c * 255.0).round() as u8),
                        );
                    }
                }
                let actual = Thumbnail {
                    width: pixels as usize,
                    height: pixels as usize,
                    rgba,
                };
                let expected = state
                    .artwork(side)
                    .frame(false, None, None, Playback::Still)
                    .unwrap()
                    .raster(pixels, pixels)
                    .unwrap();
                assert_artwork_pixels(&actual, &expected);
                let at = |x: usize, y: usize| {
                    let offset = (y * scale as usize * pixels as usize + x * scale as usize) * 4;
                    &actual.rgba[offset..offset + 4]
                };
                for (x, y) in [(3, 4), (14, 4), (8, 13)] {
                    assert_eq!(
                        at(x, y),
                        [255, 255, 255, 255],
                        "the full T must remain visible"
                    );
                }
                if matches!(icon, StatusIcon::TilingOn) {
                    for (x, y, colour) in [
                        (4, 2, [14, 147, 161, 255]),
                        (13, 2, [232, 89, 12, 255]),
                        (4, 15, [224, 69, 123, 255]),
                        (13, 15, [31, 157, 85, 255]),
                    ] {
                        assert_eq!(at(x, y), colour, "active mark colour");
                    }
                } else {
                    for (x, y) in [(4, 2), (13, 2), (4, 15), (13, 15)] {
                        assert_eq!(at(x, y), [109, 113, 114, 255], "monochrome inactive mark");
                    }
                }
                for (dark, background) in [(false, [255, 255, 255]), (true, [28, 28, 31])] {
                    let drawn = rendered(&image, side, pixels, background, dark);
                    let mut composed = expected.clone();
                    for pixel in composed.rgba.as_chunks_mut::<4>().0 {
                        let alpha = u16::from(pixel[3]);
                        for channel in 0..3 {
                            pixel[channel] = ((u16::from(pixel[channel]) * alpha
                                + u16::from(background[channel]) * (255 - alpha)
                                + 127)
                                / 255) as u8;
                        }
                        pixel[3] = 255;
                    }
                    assert_artwork_pixels(&drawn, &composed);
                    let bg = luminance(background);
                    let width = pixels as usize;
                    let rgba = actual.rgba.as_chunks::<4>().0;
                    let mut boundary_pixels = 0;
                    for (index, pixel) in
                        rgba.iter().enumerate().filter(|(_, pixel)| pixel[3] == 255)
                    {
                        let (x, y) = (index % width, index / width);
                        let boundary = y.saturating_sub(2)..=(y + 2).min(width - 1);
                        if !boundary.into_iter().any(|row| {
                            (x.saturating_sub(2)..=(x + 2).min(width - 1))
                                .any(|col| rgba[row * width + col][3] == 0)
                        }) {
                            continue;
                        }
                        let ink = luminance([pixel[0], pixel[1], pixel[2]]);
                        boundary_pixels += 1;
                        let contrast = (ink.max(bg) + 0.05) / (ink.min(bg) + 0.05);
                        assert!(
                            contrast >= 3.0,
                            "{icon:?} {scale}x {pixel:?} on {background:?}: {contrast}"
                        );
                    }
                    assert!(boundary_pixels > 0, "the mark must have a visible boundary");
                }
            }
        }
    }
}
