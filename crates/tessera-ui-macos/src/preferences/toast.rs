// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "macos")]
//! The notices of the preferences window: the toast that floats over the page and the band of
//! a failed save under the description of the page shown. `tessera-ui` keeps the state of both
//! (`NoticesState`, through the window's [`Context`]) and declares them as nodes; the peers of
//! `AppKitFactory` realize them. This file holds the layer the toast floats in, the drawing of
//! the band and the timer that ends a toast. The text, the kind, whether a notice is there and
//! how long it stays come from the nodes; the distance from the bottom edge and the colours come
//! from the drawn values.

use std::cell::{Cell, RefCell};
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::Arc;

use block2::RcBlock;
use objc2::ffi::{
    OBJC_ASSOCIATION_RETAIN_NONATOMIC, objc_getAssociatedObject, objc_setAssociatedObject,
};
use objc2::rc::{Retained, Weak as ObjcWeak};
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send};
use objc2_app_kit::{
    NSAppearanceCustomization, NSButton, NSFont, NSTextField, NSView,
    NSViewFrameDidChangeNotification,
};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSNotification, NSNotificationCenter, NSString};
use objc2_quartz_core::{CAAutoresizingMask, CALayer};
use tessera_ui::toolkit::component::{Level, NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::drawn::{DrawnValues, SchemeValues};
use tessera_ui::toolkit::event::EventSink;
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::{Anchor, SizeRule, TranslationTable};
use tessera_ui::toolkit::names::Measure;
use tessera_ui::toolkit::names::{Color, ColorSpec};
use tessera_ui::toolkit::realize::{Placement, Realizer};

use crate::peers::AppKitFactory;
use crate::preferences::widgets::rows::{Context, layer_id};
use crate::preferences::widgets::{activate, card_color, weighted_font};
use tessera_ui::toolkit::layout::child_form;
use tessera_ui_tables::macos::AppKitTable;

/// The scheme the view is drawn in: the one its appearance names.
fn scheme<'a>(drawn: &'a DrawnValues, view: &NSView) -> &'a SchemeValues {
    if crate::thumbnail::is_dark(&view.effectiveAppearance()) {
        &drawn.dark
    } else {
        &drawn.light
    }
}

/// The widest a toast grows: the measure of the size rule its node declares. A node that names
/// no cap gets none, so the toast takes what its content needs.
fn width_cap(toast: Option<&TreeNode>) -> Option<f64> {
    match toast.map(|toast| child_form(&toast.layout, false).size)? {
        SizeRule::AtMost(measure) => Some(f64::from(AppKitTable.metric(measure))),
        _ => None,
    }
}

/// The notice node `kind` stands for in `realizer`: the outermost view of its peer.
fn view_of(realizer: &RefCell<Realizer<AppKitFactory>>, id: &NodeId) -> Option<Retained<NSView>> {
    realizer.borrow().factory().view_of(id)
}

/// Brings `realizer` to the tree `root`, whose peers report nothing while they are brought to it.
fn bring(
    realizer: &RefCell<Realizer<AppKitFactory>>,
    guard: &Cell<bool>,
    root: TreeNode,
    drawn: &DrawnValues,
    ctx: &Context,
) {
    let tree = Tree::new(root).expect("a notice hangs under its layer");
    guard.set(true);
    realizer
        .borrow_mut()
        .realize(&tree, drawn, &ctx.spoken(), Placement::Containers)
        .expect("the containers of AppKit need no frame");
    guard.set(false);
}

/// Draws a toast's pill inverted: the label colour fills it and the window colour inks its
/// text, in the scheme `view` is drawn in, with the shadow under it. A failure keeps the
/// error fill so the level still reads. The only drawing of a toast: the peer of every toast
/// node calls it, wherever the toast stands.
pub(crate) fn draw_pill(view: &NSView, drawn: &DrawnValues, level: Level) {
    let scheme = scheme(drawn, view);
    let (fill, text) = match level {
        Level::Failure => (scheme.toast_fill(level), scheme.toast.text),
        _ => (
            ColorSpec::role(Color::Text),
            ColorSpec::role(Color::WindowBackground),
        ),
    };
    let values = &drawn.toast;
    view.setWantsLayer(true);
    if let Some(layer) = view.layer() {
        layer.setBackgroundColor(Some(&crate::peers::spec_color(fill).CGColor()));
        layer.setShadowColor(Some(
            &crate::thumbnail::srgb(
                [
                    values.shadow_color.0,
                    values.shadow_color.1,
                    values.shadow_color.2,
                ],
                1.0,
            )
            .CGColor(),
        ));
        layer.setShadowOpacity(f32::from(values.shadow_alpha_percent) / 100.0);
        // The shadow falls below the pill: AppKit's layer has y up, the drawn offset is down.
        layer.setShadowOffset(CGSize::new(0.0, -f64::from(values.shadow_offset_y)));
        // A CSS blur spreads twice as far as a layer's shadow radius.
        layer.setShadowRadius(f64::from(values.shadow_blur) / 2.0);
    }
    let ink = crate::peers::spec_color(text);
    for child in view.subviews() {
        if let Some(label) = child.downcast_ref::<NSTextField>() {
            label.setTextColor(Some(&ink));
        }
    }
}

/// Draws the action of a toast in the drawn values: no bezel, the round form of the pill, its
/// label at `action_weight` in the toast's ink, never lower than `action_min_height`, as wide as
/// its label and `action_padding_inline` on each side, filled with that ink at
/// `action_fill_alpha_percent`. The peer of an action calls it on each update; the least height
/// is set once, while the button still has its bezel.
pub(crate) fn draw_action(button: &NSButton, drawn: &DrawnValues) {
    let values = &drawn.toast;
    let text = scheme(drawn, button).toast.text;
    if button.isBordered() {
        activate(&[button
            .heightAnchor()
            .constraintGreaterThanOrEqualToConstant(f64::from(values.action_min_height))]);
    }
    button.setBordered(false);
    // A borderless button draws its title from the left edge; the pill's width is label + padding.
    button.setAlignment(objc2_app_kit::NSTextAlignment::Center);
    button.setFont(Some(&weighted_font(
        NSFont::systemFontSize(),
        values.action_weight.css().into(),
    )));
    pad_label(button, f64::from(values.action_padding_inline));
    button.setContentTintColor(Some(&crate::peers::spec_color(text)));
    button.setWantsLayer(true);
    if let Some(layer) = button.layer() {
        let share = f64::from(values.action_fill_alpha_percent) / 100.0;
        layer.setBackgroundColor(Some(
            &crate::peers::spec_color(text)
                .colorWithAlphaComponent(share)
                .CGColor(),
        ));
    }
    let pill_radius = f64::from(values.pill_radius);
    let min_height = f64::from(values.action_min_height);
    round_action(button, pill_radius, min_height);
    follow_action_radius(button, pill_radius, min_height);
}

/// Rounds `button` to `pill_radius`, capped at half its height (at least `min_height` before
/// layout) so the ends never turn elliptical.
fn round_action(button: &NSButton, pill_radius: f64, min_height: f64) {
    if let Some(layer) = button.layer() {
        let height = button.frame().size.height.max(min_height);
        layer.setCornerRadius(pill_radius.min(height / 2.0));
    }
}

static ACTION_RADIUS_KEY: u8 = 0;

struct ActionRadiusIvars {
    pill_radius: Cell<f64>,
    min_height: Cell<f64>,
    observer: RefCell<Option<Retained<ProtocolObject<dyn NSObjectProtocol>>>>,
}

define_class!(
    // SAFETY: `NSObject` is subclassed on the main thread; ivars are main-thread cells.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "TesseraToastActionRadiusObserver"]
    #[ivars = ActionRadiusIvars]
    struct ActionRadiusObserver;
);

impl Drop for ActionRadiusObserver {
    fn drop(&mut self) {
        if let Some(observer) = self.ivars().observer.borrow_mut().take() {
            // SAFETY: `observer` came from `addObserverForName:...` on the default center.
            unsafe {
                NSNotificationCenter::defaultCenter()
                    .removeObserver(AsRef::<AnyObject>::as_ref(&*observer));
            }
        }
    }
}

/// Keeps `button`'s corner radius matching its final height after AppKit lays out the toast.
fn follow_action_radius(button: &NSButton, pill_radius: f64, min_height: f64) {
    let raw_button: *mut AnyObject =
        (AsRef::<AnyObject>::as_ref(button) as *const AnyObject).cast_mut();
    let key = (&raw const ACTION_RADIUS_KEY).cast();
    // SAFETY: `raw_button` is a valid `NSButton`; `key` is a static address.
    let existing = unsafe { objc_getAssociatedObject(raw_button, key) };
    if !existing.is_null() {
        // SAFETY: the only object stored under `ACTION_RADIUS_KEY` is `ActionRadiusObserver`.
        let holder = unsafe { &*(existing.cast::<ActionRadiusObserver>()) };
        holder.ivars().pill_radius.set(pill_radius);
        holder.ivars().min_height.set(min_height);
        return;
    }
    button.setPostsFrameChangedNotifications(true);
    let mtm = MainThreadMarker::from(button);
    let holder = ActionRadiusObserver::alloc(mtm).set_ivars(ActionRadiusIvars {
        pill_radius: Cell::new(pill_radius),
        min_height: Cell::new(min_height),
        observer: RefCell::new(None),
    });
    // SAFETY: `holder` is a freshly allocated subclass of `NSObject`.
    let holder: Retained<ActionRadiusObserver> = unsafe { msg_send![super(holder), init] };
    let weak_button = ObjcWeak::from_retained(&button.retain());
    let weak_holder = ObjcWeak::from_retained(&holder);
    let block = RcBlock::new(move |_notification: NonNull<NSNotification>| {
        if let (Some(button), Some(holder)) = (weak_button.load(), weak_holder.load()) {
            round_action(
                &button,
                holder.ivars().pill_radius.get(),
                holder.ivars().min_height.get(),
            );
        }
    });
    // SAFETY: `NSViewFrameDidChangeNotification` is an AppKit constant; the block is `'static`
    // and only touches main-thread views via weak references on the posting thread.
    let observer = unsafe {
        NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
            Some(NSViewFrameDidChangeNotification),
            Some(AsRef::<AnyObject>::as_ref(button)),
            None,
            &block,
        )
    };
    *holder.ivars().observer.borrow_mut() = Some(observer);
    // SAFETY: retains `holder` on `button` until `button` is deallocated.
    unsafe {
        objc_setAssociatedObject(
            raw_button,
            key,
            (AsRef::<AnyObject>::as_ref(&*holder) as *const AnyObject).cast_mut(),
            OBJC_ASSOCIATION_RETAIN_NONATOMIC,
        );
    }
}

/// Makes `button` as wide as its label and `inline` on each side; the one constraint is found
/// again by its identifier and moved when the label changes.
fn pad_label(button: &NSButton, inline: f64) {
    let name = NSString::from_str("toast-action-width");
    let width = button.intrinsicContentSize().width + 2.0 * inline;
    let held = button.constraints().iter().find(|held| {
        held.identifier()
            .is_some_and(|id| id.isEqualToString(&name))
    });
    if let Some(held) = held {
        held.setConstant(width);
        return;
    }
    let held = button.widthAnchor().constraintEqualToConstant(width);
    held.setIdentifier(Some(&name));
    activate(&[held]);
}

/// The frame of a band a page holds: the corners and the card fill of the drawn strip, an outline
/// and the `bar` the band declares at its start, both in the colour of its `level` (the danger
/// colour of the scheme the band is drawn in for a failure, the system's colour for the rest,
/// the system accent for a band that only informs). The peer of the band calls it.
pub(crate) fn draw_band(view: &NSView, bar: Option<Measure>, level: Level, drawn: &DrawnValues) {
    // The layer keeps the colours it is given as they resolve now: resolve them in the appearance
    // the band is shown in, not the one the application happens to be drawing in.
    view.effectiveAppearance()
        .performAsCurrentDrawingAppearance(&block2::StackBlock::new(|| {
            paint_band(view, bar, level, drawn);
        }));
}

fn paint_band(view: &NSView, bar: Option<Measure>, level: Level, drawn: &DrawnValues) {
    let border_alpha = f64::from(drawn.banner_status_border_alpha_percent) / 100.0;
    let (ink, line) = match level {
        Level::Failure => {
            let danger = crate::peers::spec_color(scheme(drawn, view).danger).CGColor();
            (danger.clone(), danger)
        }
        Level::Success => {
            let color = crate::peers::spec_color(ColorSpec::role(Color::Success));
            (
                color.CGColor(),
                color.colorWithAlphaComponent(border_alpha).CGColor(),
            )
        }
        Level::Warning => {
            let color = crate::peers::spec_color(ColorSpec::role(Color::Warning));
            (
                color.CGColor(),
                color.colorWithAlphaComponent(border_alpha).CGColor(),
            )
        }
        Level::Info => {
            let accent = crate::peers::accent_color();
            (
                accent.CGColor(),
                accent.colorWithAlphaComponent(border_alpha).CGColor(),
            )
        }
    };
    view.setWantsLayer(true);
    let Some(layer) = view.layer() else { return };
    layer.setCornerRadius(f64::from(drawn.banner.radius));
    layer.setMasksToBounds(true);
    layer.setBorderWidth(f64::from(drawn.banner.border_width));
    layer.setBorderColor(Some(&line));
    layer.setBackgroundColor(Some(&card_color(drawn).CGColor()));
    let Some(width) = bar.map(|bar| f64::from(AppKitTable.metric(bar))) else {
        return;
    };
    let name = NSString::from_str("bar");
    // SAFETY: the sublayers of the band's own layer, read on the main thread.
    let bar = unsafe { layer.sublayers() }
        .and_then(|layers| {
            layers
                .iter()
                .find(|sub| sub.name().is_some_and(|n| n.isEqualToString(&name)))
        })
        .unwrap_or_else(|| {
            let bar = CALayer::new();
            bar.setName(Some(&name));
            bar.setAutoresizingMask(CAAutoresizingMask::LayerHeightSizable);
            layer.addSublayer(&bar);
            bar
        });
    bar.setFrame(CGRect::new(
        CGPoint::new(0.0, 0.0),
        CGSize::new(width, layer.bounds().size.height),
    ));
    bar.setBackgroundColor(Some(&ink));
}

/// The toast of one window: the layer it floats in over the pane. The core says when a toast
/// comes and goes (`ShowToast`, `HideToast`) and how long it lives; this holds the peer.
pub struct Toast {
    ctx: Context,
    drawn: DrawnValues,
    /// The pane the toast floats over.
    root: Retained<NSView>,
    toast: RefCell<Realizer<AppKitFactory>>,
    realizing: Cell<bool>,
    /// The view of the toast on screen, in `root`.
    placed: RefCell<Option<Retained<NSView>>>,
    /// The node last shown, so the layer can be told again what the reader should hear.
    node: RefCell<Option<TreeNode>>,
    /// The voice node the layer last told, so one announcement is heard once.
    voice: RefCell<Option<NodeId>>,
}

impl Toast {
    /// The toast layer of a window whose notices are `ctx`'s, floated over `root`.
    pub fn new(mtm: MainThreadMarker, root: &Retained<NSView>, ctx: &Context) -> Rc<Self> {
        let sink: EventSink = Rc::new(|event| {
            if let tessera_ui::toolkit::event::UiEvent::Control { node, input } = event {
                crate::preferences::window::history_input(
                    tessera_ui::preferences::window_controller::WindowInput::Edit(node, input),
                );
            }
        });
        let notices = Rc::new(Self {
            ctx: ctx.clone(),
            drawn: (ctx.snapshot_provider)().drawn,
            root: root.clone(),
            toast: RefCell::new(Realizer::new(AppKitFactory::new(
                mtm,
                Arc::new(tessera_ui::UnsupportedOpener),
                sink,
            ))),
            realizing: Cell::new(false),
            placed: RefCell::default(),
            node: RefCell::default(),
            voice: RefCell::default(),
        });
        // An empty layer first: the toast that comes next is a change, which the realizer
        // tells as a live node; the first draw of a surface tells nothing. The layer stands in
        // the pane with no size, so the toast is in the window when it is told, before it floats.
        notices.show(None);
        if let Some(layer) = view_of(&notices.toast, &layer_id()) {
            layer.setTranslatesAutoresizingMaskIntoConstraints(true);
            root.addSubview(&layer);
        }
        notices
    }

    pub(crate) fn action(&self, id: &NodeId) -> Option<Retained<NSView>> {
        view_of(&self.toast, id)
    }

    /// Whether a toast is on screen.
    pub fn shown(&self) -> bool {
        self.placed.borrow().is_some()
    }

    /// Brings the peer of the toast to the node the core declares (none: no toast), with what
    /// the core says a screen reader hears, and floats its view.
    pub fn show(&self, toast: Option<&TreeNode>) {
        self.node.replace(toast.cloned());
        self.voice.replace(self.ctx.voice().map(|voice| voice.id));
        let layer = TreeNode::new(layer_id(), NodeKind::Group)
            .with_children(toast.cloned())
            .with_children(self.ctx.voice());
        bring(&self.toast, &self.realizing, layer, &self.drawn, &self.ctx);
        let view = toast.and_then(|toast| view_of(&self.toast, &toast.id));
        let mut placed = self.placed.borrow_mut();
        let same = match (&*placed, &view) {
            (Some(old), Some(new)) => std::ptr::eq(&**old, &**new),
            (None, None) => true,
            _ => false,
        };
        if !same && let Some(old) = placed.take() {
            old.removeFromSuperview();
        }
        let Some(view) = view else { return };
        if !same {
            self.float(&view, toast);
            *placed = Some(view.clone());
        }
    }

    /// Brings the layer to the toast last shown again, with what the core says is heard now.
    pub fn refresh(&self) {
        if *self.voice.borrow() == self.ctx.voice().map(|voice| voice.id) {
            return;
        }
        let node = self.node.borrow().clone();
        self.show(node.as_ref());
    }

    /// Floats `view` over the window where the node's anchor says: centred across the whole
    /// window, the declared gap above its bottom edge, or centred over it in both directions.
    /// The anchor and the widest it grows are both the node's own.
    fn float(&self, view: &NSView, toast: Option<&TreeNode>) {
        let Some(anchor) = toast.and_then(|node| child_form(&node.layout, false).anchor) else {
            return;
        };
        let cap = width_cap(toast);
        let float = match anchor {
            Anchor::Center => crate::peers::native::Float::Center { cap },
            Anchor::TopCenter => crate::peers::native::Float::TopCenter { cap },
            Anchor::BottomCenter(gap) => crate::peers::native::Float::BottomCenter {
                gap: f64::from(gap.distance(&self.drawn)),
                cap,
            },
        };
        crate::peers::place::float_in(view, &self.root, float);
    }
}

/// The toast keeps to the width its node declares and to no width of its own: the core's toast
/// node says `AtMost(ToastMaxWidth)`, and that measure is the only cap the library applies.
#[cfg(test)]
mod tests {
    use super::width_cap;
    use tessera_ui::preferences::pages::notices;
    use tessera_ui::toolkit::component::{Level, TextRef};
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::toolkit::layout::TranslationTable;
    use tessera_ui::toolkit::names::Measure;
    use tessera_ui_tables::macos::AppKitTable;

    #[test]
    fn the_toast_keeps_to_the_width_its_node_declares() {
        let parent = NodeId::root(Surface::Preferences).child("window");
        let toast = notices::toast(
            &parent,
            "saved",
            Level::Success,
            TextRef::verbatim("saved"),
            None,
        );
        assert_eq!(
            width_cap(Some(&toast)),
            Some(f64::from(AppKitTable.metric(Measure::ToastMaxWidth)))
        );
    }

    /// A node that names no cap gets none: the library never invents a width.
    #[test]
    fn a_node_that_names_no_cap_gets_none() {
        let parent = NodeId::root(Surface::Preferences).child("window");
        let mut toast = notices::toast(
            &parent,
            "saved",
            Level::Success,
            TextRef::verbatim("saved"),
            None,
        );
        toast.layout.size = tessera_ui::toolkit::layout::SizeRule::Intrinsic;
        assert_eq!(width_cap(Some(&toast)), None);
    }
}
