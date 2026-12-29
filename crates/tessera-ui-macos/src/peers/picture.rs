// SPDX-License-Identifier: GPL-3.0-or-later
//! Pictures: diagrams and previews.

use objc2::rc::{Retained, Weak};
use objc2::{AnyThread, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSApplication, NSBox, NSGraphicsContext, NSImage,
    NSImageScaling, NSImageView, NSLayoutConstraintOrientation, NSLayoutPriorityDefaultHigh,
    NSLayoutPriorityRequired, NSWorkspace,
};
use objc2_core_foundation::CGSize;
use objc2_foundation::{NSBundle, NSData, NSString};
use tessera_ui::toolkit::component::{NodeKind, Symbol, SymbolInk};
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
#[derive(Default)]
pub(crate) struct PictureIvars {
    pub node: std::cell::RefCell<Option<ResolvedNode>>,
    pub timer: std::cell::RefCell<Option<crate::platform::runloop::Pending>>,
    pub entered: std::cell::Cell<bool>,
}

define_class!(
    // SAFETY: NSImageView is subclassed on the main thread with owned Rust ivars.
    #[unsafe(super(NSImageView))]
    #[thread_kind = MainThreadOnly]
    #[name = "TesseraPictureView"]
    #[ivars = PictureIvars]
    pub(crate) struct PictureView;
    impl PictureView {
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
            crate::preferences::pictures::picture_visibility_changed(self);
        }
    }
);

impl PictureView {
    pub(crate) fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(PictureIvars::default());
        // SAFETY: this is a freshly allocated NSImageView subclass.
        unsafe { msg_send![super(this), init] }
    }
}

/// The picture of a Mouse option: the diagram its control names (`diagram:<control id>` or the
/// `diagram` of the row of that control), drawn as the page draws it, at the grid of the drawn
/// values. `None` for a diagram of no known control.
fn diagram_image(
    mtm: MainThreadMarker,
    node: &ResolvedNode,
    playback: tessera_ui::preview::artwork::Playback,
) -> Option<Retained<NSImage>> {
    let diagram = node.diagram.clone()?;
    let size = (f64::from(diagram.width), f64::from(diagram.height));
    use tessera_ui::preview::artwork::PictureContext;
    if node
        .picture_artwork(PictureContext {
            dark: false,
            high_contrast: false,
            size,
            playback,
        })
        .is_some()
    {
        let node = node.clone();
        return Some(crate::thumbnail::drawn(size, false, move |rect| {
            let dark = crate::thumbnail::is_dark(&NSAppearance::currentDrawingAppearance());
            let high_contrast =
                NSWorkspace::sharedWorkspace().accessibilityDisplayShouldIncreaseContrast();
            if let Some(frame) = node.picture_artwork(PictureContext {
                dark,
                high_contrast,
                size,
                playback,
            }) {
                let image = NSImage::initWithData(
                    NSImage::alloc(),
                    &NSData::with_bytes(frame.svg().as_bytes()),
                )
                .expect("AppKit must decode the diagram artwork");
                image.drawInRect(rect);
            }
        }));
    }
    let view = crate::preferences::pictures::diagram::diagram_view(
        mtm,
        diagram,
        node.text.as_deref().unwrap_or(""),
        *node.drawn,
        playback,
        node.compact,
    );
    view.setFrameSize(CGSize::new(size.0, size.1));
    view.layoutSubtreeIfNeeded();
    // The image draws the view each time AppKit needs it, in the appearance it is drawn in:
    // the view has no window, so it takes that appearance itself.
    Some(crate::thumbnail::drawn(size, false, move |rect| {
        view.setAppearance(Some(&NSAppearance::currentDrawingAppearance()));
        if let Some(context) = NSGraphicsContext::currentContext() {
            view.displayRectIgnoringOpacity_inContext(rect, &context);
        }
    }))
}
fn animate_diagram(view: &NSImageView, node: &ResolvedNode, mtm: MainThreadMarker) {
    use std::time::{Duration, Instant};
    use tessera_ui::preview::artwork::{PictureContext, Playback};
    let Some(geometry) = &node.diagram else {
        return;
    };
    let Some(frame) = node.picture_artwork(PictureContext {
        dark: false,
        high_contrast: false,
        size: (f64::from(geometry.width), f64::from(geometry.height)),
        playback: Playback::At(0),
    }) else {
        return;
    };
    if frame.duration_ms == 0 || crate::preferences::widgets::motion::reduce_motion() {
        return;
    }
    let mut owner = view
        .image()
        .map(|image| std::ptr::from_ref(&*image) as usize);
    let mut entered = view.window().is_some();
    let view = Weak::from_retained(&view.retain());
    let node = node.clone();
    let start = Instant::now();
    crate::platform::runloop::every(
        Duration::from_millis(u64::from(frame.frame_ms)),
        Box::new(move || {
            let Some(view) = view.load() else {
                return false;
            };
            if view
                .image()
                .map(|image| std::ptr::from_ref(&*image) as usize)
                != owner
            {
                return false;
            }
            entered |= view.window().is_some();
            if entered && view.window().is_none() {
                return false;
            }
            let elapsed = u32::try_from(start.elapsed().as_millis()).unwrap_or(u32::MAX);
            let finished = elapsed >= frame.duration_ms
                || crate::preferences::widgets::motion::reduce_motion();
            let playback = if finished {
                Playback::Still
            } else {
                Playback::At(elapsed)
            };
            let image = diagram_image(mtm, &node, playback);
            owner = image
                .as_ref()
                .map(|image| std::ptr::from_ref(&**image) as usize);
            view.setImage(image.as_deref());
            !finished
        }),
    );
}

pub(super) fn update_diagram(view: &NSImageView, node: &ResolvedNode, mtm: MainThreadMarker) {
    let playback = tessera_ui::preview::artwork::Playback::at(
        0,
        crate::preferences::widgets::motion::reduce_motion(),
        false,
    );
    view.setImage(diagram_image(mtm, node, playback).as_deref());
    animate_diagram(view, node, mtm);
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
        let image = NSImageView::new(self.mtm);
        // A picture the node does not name is decoration: VoiceOver skips it.
        if node.accessible_name.is_none() {
            crate::preferences::widgets::decorative(&image);
        }
        // The application's own mark (About card, tray) is the real Tessera icon, never a
        // drawn stand-in: the bundle icon when bundled, else the shipped SVG.
        if node.diagram.is_none()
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
            && let Some(name) = node.symbol.and_then(super::controls::sf_symbol)
        {
            image.setImage(super::controls::system_symbol(name).as_deref());
            let stack = stack::stack(self.mtm, stack::Axis::Vertical, 0.0);
            if let Some(SymbolInk::Brand) = node.symbol_ink {
                image.setContentTintColor(Some(&scheme_color(&node.drawn, |_| {
                    ColorSpec::role(Color::Accent)
                })));
            }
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
        update_diagram(&image, node, self.mtm);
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
