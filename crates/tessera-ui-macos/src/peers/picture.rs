// SPDX-License-Identifier: GPL-3.0-or-later
//! Pictures: diagrams and previews.

use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, NSObjectProtocol, ProtocolObject};
use objc2::{
    AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send,
};
use objc2_app_kit::{
    NSApplication, NSBox, NSImage, NSImageScaling, NSImageView, NSLayoutConstraintOrientation,
    NSLayoutPriorityDefaultHigh, NSLayoutPriorityRequired, NSView, NSWorkspace,
};
use objc2_core_foundation::CGSize;
use objc2_foundation::{NSBundle, NSData, NSNotification, NSNotificationCenter, NSString};
use tessera_ui::toolkit::component::{NodeKind, Symbol};
use tessera_ui::toolkit::factory::ResolvedNode;
use tessera_ui::toolkit::layout::{SizeRule, TranslationTable};
use tessera_ui::toolkit::names::{Color, ColorSpec, Measure};

use super::chip::scheme_color;
use super::factory::AppKitFactory;
use super::native::{Built, Slot};
use super::peer::AppKitPeer;
use crate::peers::helpers::child;
use crate::preferences::widgets::stack;
use crate::preferences::widgets::{self};
static VISIBILITY_CONTEXT: u8 = 0;

thread_local! {
    /// Whether a container lays its children out only to measure them.
    static MEASURING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Runs `measure`, during which the pictures ask for no frame at the sizes they are given: a size
/// tried by a measure is never on the screen. They still answer the measure with the height they
/// need at each width. Then each picture under `container` tells its player the size it has; inside
/// another measure, the outer one does that.
pub(super) fn settle_after<T>(container: &NSView, measure: impl FnOnce() -> T) -> T {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            MEASURING.set(self.0);
        }
    }
    let restore = Restore(MEASURING.replace(true));
    let measured = measure();
    drop(restore);
    if !measuring() {
        tell_sizes(container);
    }
    measured
}

/// Whether a size given now is only tried.
pub(crate) fn measuring() -> bool {
    MEASURING.get()
}

/// Tells the player of every picture under `view` the size the picture has now.
fn tell_sizes(view: &NSView) {
    if let Some(picture) = view.downcast_ref::<PictureView>() {
        crate::preferences::pictures::picture_resized(picture);
    }
    for child in view.subviews() {
        tell_sizes(&child);
    }
}

#[derive(Default)]
pub(crate) struct PictureIvars {
    pub node: std::cell::RefCell<Option<ResolvedNode>>,
    pub timer: std::cell::RefCell<Option<crate::platform::runloop::Pending>>,
    #[cfg(debug_assertions)]
    pub entered: std::cell::Cell<bool>,
    pub observer: std::cell::RefCell<Option<Retained<ProtocolObject<dyn NSObjectProtocol>>>>,
    pub motion_observer: std::cell::RefCell<Option<Retained<ProtocolObject<dyn NSObjectProtocol>>>>,
    pub observed_window: std::cell::RefCell<Option<Weak<objc2_app_kit::NSWindow>>>,
    pub point_size: std::cell::Cell<Option<(f64, f64)>>,
    /// The size, in points, the player was last told.
    pub told: std::cell::Cell<Option<(f64, f64)>>,
    #[cfg(debug_assertions)]
    pub told_log: std::cell::RefCell<Vec<(f64, f64)>>,
    pub player: Box<std::cell::RefCell<tessera_ui::preview::artwork::PicturePlayer>>,
    pub receiver: std::cell::RefCell<
        Option<std::sync::mpsc::Receiver<crate::preferences::pictures::PreparedPicture>>,
    >,
    pub budget_wait: std::cell::RefCell<Option<tessera_ui::preview::artwork::PictureBudgetWait>>,
    pub budget_wake: std::cell::RefCell<Option<tessera_ui::WakeRegistration>>,
    pub clock: std::cell::OnceCell<std::time::Instant>,
    #[cfg(debug_assertions)]
    pub clock_override: std::cell::Cell<Option<u64>>,
    #[cfg(debug_assertions)]
    pub scale_override: std::cell::Cell<Option<f64>>,
    #[cfg(debug_assertions)]
    pub visibility_override: std::cell::Cell<Option<(bool, bool)>>,
}

define_class!(
    // SAFETY: NSImageView is subclassed on the main thread with owned Rust ivars.
    #[unsafe(super(NSImageView))]
    #[thread_kind = MainThreadOnly]
    #[name = "TesseraPictureView"]
    #[ivars = PictureIvars]
    pub(crate) struct PictureView;
    impl PictureView {
        #[unsafe(method(intrinsicContentSize))]
        fn intrinsic_content_size(&self) -> CGSize {
            if let Some((width, height)) = self.ivars().point_size.get() {
                CGSize::new(width, height)
            } else {
                // SAFETY: NSImageView provides its intrinsic content size.
                unsafe { msg_send![super(self), intrinsicContentSize] }
            }
        }
        #[unsafe(method(setFrameSize:))]
        fn set_frame_size(&self, size: CGSize) {
            let changed = self.frame().size != size;
            // SAFETY: NSView accepts a size for its frame.
            let _: () = unsafe { msg_send![super(self), setFrameSize: size] };
            if changed {
                crate::preferences::pictures::picture_resized(self);
            }
        }
        #[unsafe(method(viewDidHide))]
        fn did_hide(&self) {
            // SAFETY: NSView declares this no-argument lifecycle method.
            let _: () = unsafe { msg_send![super(self), viewDidHide] };
            crate::preferences::pictures::picture_visibility_changed(self);
        }
        #[unsafe(method(viewDidUnhide))]
        fn did_unhide(&self) {
            // SAFETY: NSView declares this no-argument lifecycle method.
            let _: () = unsafe { msg_send![super(self), viewDidUnhide] };
            crate::preferences::pictures::picture_visibility_changed(self);
        }
        #[unsafe(method(viewDidMoveToWindow))]
        fn did_move_to_window(&self) {
            // SAFETY: NSView declares this no-argument lifecycle method.
            let _: () = unsafe { msg_send![super(self), viewDidMoveToWindow] };
            self.observe_window();
            crate::preferences::pictures::picture_visibility_changed(self);
        }
        #[unsafe(method(viewWillDraw))]
        fn will_draw(&self) {
            crate::preferences::pictures::picture_will_draw(self);
            // SAFETY: NSView declares this no-argument drawing method.
            let _: () = unsafe { msg_send![super(self), viewWillDraw] };
        }
        #[unsafe(method(viewDidChangeBackingProperties))]
        fn did_change_backing(&self) {
            // SAFETY: NSView declares this no-argument lifecycle method.
            let _: () = unsafe { msg_send![super(self), viewDidChangeBackingProperties] };
            crate::preferences::pictures::picture_input_changed(self, tessera_ui::preview::artwork::PictureEvent::ScaleChanged);
        }
        #[unsafe(method(viewDidChangeEffectiveAppearance))]
        fn did_change_appearance(&self) {
            // SAFETY: NSView declares this no-argument lifecycle method.
            let _: () = unsafe { msg_send![super(self), viewDidChangeEffectiveAppearance] };
            crate::preferences::pictures::picture_input_changed(self, tessera_ui::preview::artwork::PictureEvent::ThemeChanged);
        }
        #[unsafe(method(observeValueForKeyPath:ofObject:change:context:))]
        fn observe_window_visibility(&self, key: &NSString, object: &AnyObject, change: &AnyObject, context: *mut std::ffi::c_void) {
            if context == std::ptr::from_ref(&VISIBILITY_CONTEXT).cast_mut().cast() {
                crate::preferences::pictures::picture_visibility_changed(self);
            } else {
                // SAFETY: forward observations owned by the superclass unchanged.
                let _: () = unsafe { msg_send![super(self), observeValueForKeyPath: key, ofObject: object, change: change, context: context] };
            }
        }
    }
);

impl Drop for PictureView {
    fn drop(&mut self) {
        self.remove_window_observer();
        if let Some(observer) = self.ivars().motion_observer.borrow_mut().take() {
            // SAFETY: this observer was registered with the workspace notification center.
            unsafe {
                NSWorkspace::sharedWorkspace()
                    .notificationCenter()
                    .removeObserver(AsRef::<AnyObject>::as_ref(&*observer));
            }
        }
    }
}

impl PictureView {
    pub(crate) fn now_ms(&self) -> u128 {
        #[cfg(debug_assertions)]
        if let Some(now) = self.ivars().clock_override.get() {
            return u128::from(now);
        }
        self.ivars()
            .clock
            .get_or_init(std::time::Instant::now)
            .elapsed()
            .as_millis()
    }

    pub(crate) fn set_picture_size(&self, size: (f64, f64)) {
        if self.ivars().point_size.replace(Some(size)) != Some(size) {
            self.invalidateIntrinsicContentSize();
        }
    }

    fn remove_window_observer(&self) {
        if let Some(window) = self
            .ivars()
            .observed_window
            .borrow_mut()
            .take()
            .and_then(|window| window.load())
        {
            // SAFETY: this view registered the visible key on this window.
            let _: () = unsafe {
                msg_send![&*window, removeObserver: self, forKeyPath: &*NSString::from_str("visible"), context: std::ptr::from_ref(&VISIBILITY_CONTEXT).cast_mut().cast::<std::ffi::c_void>()]
            };
        }
        if let Some(observer) = self.ivars().observer.borrow_mut().take() {
            // SAFETY: the observer was registered with the default notification center.
            unsafe {
                NSNotificationCenter::defaultCenter()
                    .removeObserver(AsRef::<AnyObject>::as_ref(&*observer));
            }
        }
    }

    fn observe_window(&self) {
        self.remove_window_observer();
        let Some(window) = self.window() else {
            return;
        };
        // SAFETY: the view unregisters before it or the window leaves this relationship.
        let _: () = unsafe {
            msg_send![&*window, addObserver: self, forKeyPath: &*NSString::from_str("visible"), options: 0usize, context: std::ptr::from_ref(&VISIBILITY_CONTEXT).cast_mut().cast::<std::ffi::c_void>()]
        };
        *self.ivars().observed_window.borrow_mut() = Some(Weak::from_retained(&window));
        let view = Weak::from_retained(&self.retain());
        let block = block2::RcBlock::new(move |_: std::ptr::NonNull<NSNotification>| {
            if let Some(view) = view.load() {
                crate::preferences::pictures::picture_occlusion_changed(&view);
            }
        });
        // SAFETY: AppKit posts window notifications on the main thread, and the block holds a weak view.
        let observer = unsafe {
            NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
                Some(objc2_app_kit::NSWindowDidChangeOcclusionStateNotification),
                Some(AsRef::<AnyObject>::as_ref(&*window)),
                None,
                &block,
            )
        };
        *self.ivars().observer.borrow_mut() = Some(observer);
        crate::preferences::pictures::picture_occlusion_changed(self);
    }

    pub(crate) fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(PictureIvars::default());
        // SAFETY: the view is freshly allocated and has initialized ivars.
        let this: Retained<Self> = unsafe { msg_send![super(this), init] };
        let weak = Weak::from_retained(&this);
        let block = block2::RcBlock::new(move |_: std::ptr::NonNull<NSNotification>| {
            if let Some(view) = weak.load() {
                crate::preferences::pictures::picture_input_changed(
                    &view,
                    tessera_ui::preview::artwork::PictureEvent::MotionChanged(
                        crate::preferences::widgets::motion::reduce_motion(),
                    ),
                );
            }
        });
        // SAFETY: the main operation queue keeps the view callback on the main thread.
        let observer = unsafe {
            NSWorkspace::sharedWorkspace()
                .notificationCenter()
                .addObserverForName_object_queue_usingBlock(
                    Some(
                        objc2_app_kit::NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification,
                    ),
                    None,
                    Some(&objc2_foundation::NSOperationQueue::mainQueue()),
                    &block,
                )
        };
        *this.ivars().motion_observer.borrow_mut() = Some(observer);
        this
    }
}

/// The icon of the installed application with the bundle id `id`; `None` when no bundle has it
/// (an application the system knows by its executable name).
fn application_icon(id: &str) -> Option<Retained<NSImage>> {
    let workspace = NSWorkspace::sharedWorkspace();
    let url = workspace.URLForApplicationWithBundleIdentifier(&NSString::from_str(id))?;
    let path = url.path()?;
    Some(workspace.iconForFile(&path))
}

/// The real Tessera icon: the bundle's icon when the process runs bundled, else the shipped
/// SVG (`tessera_ui::ICON_SVG`). Never the system's generic application icon.
pub(crate) fn tessera_icon(mtm: MainThreadMarker) -> Option<Retained<NSImage>> {
    let bundled = NSBundle::mainBundle()
        .bundleIdentifier()
        .is_some_and(|id| id.to_string() == tessera_ui::APPLICATION_ID);
    if bundled {
        return NSApplication::sharedApplication(mtm).applicationIconImage();
    }
    shipped_icon()
}

/// The shipped icon asset decoded as an image.
fn shipped_icon() -> Option<Retained<NSImage>> {
    NSImage::initWithData(
        NSImage::alloc(),
        &NSData::with_bytes(tessera_ui::ICON_SVG.as_bytes()),
    )
}

/// `pub` only for the native runner: the icon the factory draws for the
/// application's own mark (bundle icon when bundled, else the shipped SVG).
pub fn tessera_icon_for_native_test(mtm: MainThreadMarker) -> Option<Retained<NSImage>> {
    tessera_icon(mtm)
}

impl AppKitFactory {
    pub(super) fn realize_diagram(&mut self, node: &ResolvedNode) -> AppKitPeer {
        let image = Retained::into_super(PictureView::new(self.mtm));
        // A picture the node does not name is decoration: VoiceOver skips it.
        if node.accessible_name.is_none() {
            crate::preferences::widgets::decorative(&image);
        }
        // The application's own mark (About card, tray) is the real Tessera icon, never a
        // drawn stand-in: the bundle icon when bundled, else the shipped SVG.
        if node.diagram.is_none()
            && node.id.surface() == tessera_ui::toolkit::id::Surface::Hud
            && matches!(
                node.symbol,
                Some(Symbol::OwnApplication | Symbol::BrandMark)
            )
        {
            image.setImage(tessera_icon(self.mtm).as_deref());
            image.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
            if let SizeRule::Metric(side) = child(node).size {
                let side = f64::from(self.table.metric(side));
                image.setTranslatesAutoresizingMaskIntoConstraints(false);
                widgets::activate(&[
                    image.widthAnchor().constraintEqualToConstant(side),
                    image.heightAnchor().constraintEqualToConstant(side),
                ]);
            }
            return self.peer(node, NodeKind::Diagram, Built::view(image));
        }
        // The icon of the application a window belongs to: the system's own, in the tile the
        // core sizes. An id that names no bundle keeps the glyph below.
        if node.diagram.is_none()
            && matches!(node.symbol, Some(Symbol::Application(_)))
            && let Some(icon) = node.text.as_deref().and_then(application_icon)
        {
            image.setImage(Some(&icon));
            image.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
            let side = f64::from(self.table.metric(Measure::AppTileSize));
            image.setTranslatesAutoresizingMaskIntoConstraints(false);
            widgets::activate(&[
                image.widthAnchor().constraintEqualToConstant(side),
                image.heightAnchor().constraintEqualToConstant(side),
            ]);
            return self.peer(node, NodeKind::Diagram, Built::view(image));
        }
        // A diagram with no grid is the system symbol its node names (a handle, the target of
        // a verdict, the mark of an application), led into a stack: the nodes it holds (the
        // place of a rule beside its handle) follow the symbol, as a row's parts follow its
        // label.
        if node.diagram.is_none()
            && let Some(symbol_image) = super::symbol::image(node, &image).or_else(|| {
                node.symbol
                    .and_then(crate::translation::SfSymbol::of)
                    .and_then(super::controls::system_symbol)
            })
        {
            image.setImage(Some(&symbol_image));
            let stack = stack::stack(self.mtm, stack::Axis::Vertical, 0.0);
            image.setContentTintColor(None);
            let leading = node.look == tessera_ui::toolkit::component::Look::IconTile;
            if leading || matches!(node.symbol, Some(Symbol::Application(_))) {
                // An application with no bundle keeps its glyph, in the brand tile the core
                // sizes for the icon of an application (`.app-ic`), as the bundle's icon stands.
                let tile = NSBox::new(self.mtm);
                let values = node.drawn.icon_tile();
                let (fill, ink, radius, side) = if leading {
                    (
                        super::helpers::dynamic_spec_color(move |_| values.fill),
                        super::helpers::dynamic_spec_color(move |_| values.ink),
                        values.radius,
                        values.side,
                    )
                } else {
                    (
                        scheme_color(&node.drawn, |scheme| scheme.accent_soft),
                        scheme_color(&node.drawn, |_| ColorSpec::role(Color::Accent)),
                        node.drawn.areas.tile_radius,
                        self.table.metric(Measure::AppTileSize),
                    )
                };
                let edge = (leading
                    && NSWorkspace::sharedWorkspace().accessibilityDisplayShouldIncreaseContrast())
                .then_some((f64::from(values.edge), &*ink));
                widgets::style_surface(&tile, Some(&fill), edge, Some(f64::from(radius)));
                image.setContentTintColor(Some(&ink));
                tile.setContentView(Some(&image));
                let side = f64::from(side);
                tile.setTranslatesAutoresizingMaskIntoConstraints(false);
                widgets::activate(&[
                    tile.widthAnchor().constraintEqualToConstant(side),
                    tile.heightAnchor().constraintEqualToConstant(side),
                ]);
                stack.addArrangedSubview(&tile);
            } else {
                // A symbol that stands for words (the regular-expression mark of a rule) shows
                // its name as a help tag, as an unlabelled toolbar icon does.
                if let Some(name) = &node.accessible_name {
                    image.setToolTip(Some(&NSString::from_str(name)));
                }
                // Above the stack's own edge pins (250): the symbol keeps its size, and no
                // second layout fits the stack.
                for orientation in [
                    NSLayoutConstraintOrientation::Horizontal,
                    NSLayoutConstraintOrientation::Vertical,
                ] {
                    image.setContentHuggingPriority_forOrientation(251.0, orientation);
                }
                stack.addArrangedSubview(&image);
            }
            // The stack is as wide as the symbol: the room beside it goes to its siblings.
            stack.setHuggingPriority_forOrientation(
                NSLayoutPriorityDefaultHigh,
                NSLayoutConstraintOrientation::Horizontal,
            );
            stack.setHuggingPriority_forOrientation(
                NSLayoutPriorityDefaultHigh,
                NSLayoutConstraintOrientation::Vertical,
            );
            let built = Built::view(stack.clone()).with_slot(Slot::Titled(stack));
            return self.peer(node, NodeKind::Diagram, built);
        }
        crate::preferences::pictures::show_picture(&image, node);
        // A picture is the grid the core declares: the row never shrinks it to its image's
        // intrinsic fit.
        if let Some(grid) = &node.diagram {
            image.setTranslatesAutoresizingMaskIntoConstraints(false);
            // An explicit width rule (the Pro artwork's `Metric`) owns the width.
            if !matches!(child(node).size, SizeRule::Metric(_) | SizeRule::Control(_)) {
                widgets::activate(&[image
                    .widthAnchor()
                    .constraintEqualToConstant(f64::from(grid.width))]);
            }
            widgets::activate(&[image
                .heightAnchor()
                .constraintEqualToConstant(f64::from(grid.height))]);
        }
        // A picture draws at its grid: a row that hugs its height (750) never squeezes it.
        image.setContentCompressionResistancePriority_forOrientation(
            NSLayoutPriorityRequired - 1.0,
            NSLayoutConstraintOrientation::Vertical,
        );
        // A row's leading picture is as wide as it draws: the row's slack goes to its text.
        if child(node).before_title {
            image.setContentHuggingPriority_forOrientation(
                NSLayoutPriorityRequired - 1.0,
                NSLayoutConstraintOrientation::Horizontal,
            );
        }
        self.peer(node, NodeKind::Diagram, Built::view(image))
    }

    /// A preview is one picture, but a preview that declares no frame is a card its own nodes
    /// draw (the notice preview).
    pub(super) fn realize_preview(&mut self, node: &ResolvedNode) -> AppKitPeer {
        let Some(frame) = node.preview else {
            // The preview of a layout card draws the miniature its node carries, on a picture
            // its holder keeps.
            if node.miniature.is_some() {
                let stack = stack::stack(self.mtm, stack::Axis::Vertical, 0.0);
                let picture = PictureView::new(self.mtm);
                widgets::decorative(&picture);
                for orientation in [
                    NSLayoutConstraintOrientation::Horizontal,
                    NSLayoutConstraintOrientation::Vertical,
                ] {
                    picture.setContentCompressionResistancePriority_forOrientation(
                        1000.0,
                        orientation,
                    );
                }
                stack.addArrangedSubview(&picture);
                let built = Built::view(stack.clone()).with_slot(Slot::Stack(stack));
                return self.peer(node, NodeKind::Preview, built);
            }
            return self.container(node, NodeKind::Preview);
        };
        let image = PictureView::new(self.mtm);
        crate::preferences::pictures::show_picture(&image, node);
        // A card narrower than the picture shows it smaller instead of widening the page.
        image.setImageScaling(NSImageScaling::ScaleProportionallyDown);
        image.setContentCompressionResistancePriority_forOrientation(
            1.0,
            NSLayoutConstraintOrientation::Horizontal,
        );
        if let Some(cap) = frame.cap_width {
            image.setTranslatesAutoresizingMaskIntoConstraints(false);
            image
                .widthAnchor()
                .constraintLessThanOrEqualToConstant(cap)
                .setActive(true);
            // Shown smaller, the picture keeps its proportions: the view is as tall as what it
            // draws, not as the full-size image, so no empty band stands above or below it.
            image
                .heightAnchor()
                .constraintEqualToAnchor_multiplier(&image.widthAnchor(), frame.aspect)
                .setActive(true);
            // A thumbnail, capped under the width of its area, keeps the box the core declares:
            // the text beside it wraps instead.
            if cap < f64::from(node.drawn.preview.area.width()) {
                image.setContentCompressionResistancePriority_forOrientation(
                    999.0,
                    NSLayoutConstraintOrientation::Horizontal,
                );
            }
        }
        self.peer(
            node,
            NodeKind::Preview,
            Built::view(Retained::into_super(image)),
        )
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn own_mark_is_the_real_icon_asset() {
        let image = super::shipped_icon().expect("the shipped SVG decodes");
        let pixels = tessera_ui_test_support::macos::thumbnail::pixels(&image);
        let colours: std::collections::HashSet<_> = pixels
            .iter()
            .filter(|pixel| pixel[3] == 255)
            .copied()
            .collect();
        assert!(
            colours.len() >= 4,
            "the stained-glass icon paints several colours"
        );
    }
}
