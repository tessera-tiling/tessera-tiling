// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "macos")]
//! The list of search hits of the preferences window: a borderless panel
//! child of the window, hung under the search box as the core's `hung_rect` says, with one
//! flat button per hit (the label on the left, its page in grey on the right) or, when
//! nothing matches, the sentence that says where to look.

use std::cell::{OnceCell, RefCell};
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send};
use objc2_app_kit::{
    NSApplicationDidResignActiveNotification, NSBackingStoreType, NSColor, NSLayoutConstraint,
    NSPanel, NSStackView, NSView, NSWindow, NSWindowDidResignKeyNotification, NSWindowOrderingMode,
    NSWindowStyleMask, NSWindowWillCloseNotification, NSWindowWillMiniaturizeNotification,
};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSNotification, NSNotificationCenter, NSObjectProtocol};
use tessera_i18n::Localizer;

use crate::peers::AppKitFactory;
use crate::preferences::widgets::stack::{Axis, add_wide, clear, stack};
use crate::preferences::widgets::{
    Button, activate, card, help_label, line_label, pad_content, push_button,
    set_accessibility_label, view,
};
use tessera_core::geometry::Rect as ScreenRect;
use tessera_ui::UnsupportedOpener;
use tessera_ui::preferences::navigation::{SearchHitRow, result_to_open};
use tessera_ui::toolkit::component::{NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::design_values::DesignValues;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::event::EventSink;
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::{LayoutSpec, TranslationTable, hung_rect};
use tessera_ui::toolkit::names::Spacing;
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui_tables::macos::AppKitTable;

/// Gap between the search box and the list, and padding of the list inside its card: the
/// tight space of the table.
fn tight() -> f64 {
    f64::from(AppKitTable.spacing(DesignValues::SEARCH_POPUP_INSET))
}

/// The screen rect of the field, with y growing downwards (the axis of the core's
/// `hung_rect`, which only adds to it), in whole points; `None` for an empty one.
#[allow(clippy::cast_possible_truncation)] // screen points fit an i32
fn screen_rect(field: CGRect) -> Option<ScreenRect> {
    ScreenRect::new(
        field.origin.x.round() as i32,
        -(field.origin.y + field.size.height).round() as i32,
        whole(field.size.width),
        whole(field.size.height),
    )
}

/// `points` rounded up to whole points.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a size on a screen
fn whole(points: f64) -> u32 {
    points.ceil().max(0.0) as u32
}

/// An inset of a hit row, by its name in the table.
fn pad(name: Spacing) -> f64 {
    f64::from(AppKitTable.spacing(name))
}

pub struct PanelIvars {
    /// What Escape does while the list has the keyboard.
    escape: Rc<dyn Fn()>,
}

define_class!(
    // SAFETY: `NSPanel` has no subclassing requirements; `ResultsWindow` adds only an ivar and
    // no `Drop`.
    #[unsafe(super(NSPanel))]
    #[thread_kind = MainThreadOnly]
    #[name = "TesseraSearchResults"]
    #[ivars = PanelIvars]
    struct ResultsWindow;

    impl ResultsWindow {
        // A panel that never activates the app can still take the keys, so the reader can
        // walk the hits.
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key(&self) -> bool {
            true
        }

        #[unsafe(method(cancelOperation:))]
        fn cancel(&self, _sender: Option<&AnyObject>) {
            (self.ivars().escape)();
        }
    }
);

/// One hit: its label, the page it is on and what opening it does.
pub struct Item {
    pub label: String,
    pub page: String,
    pub run: Rc<dyn Fn()>,
}

/// The list, built when it is first needed and filled for each query. Its panel is a window of
/// its own, which costs the opening of the preferences window when built with it.
pub struct Results {
    built: OnceCell<List>,
    mtm: MainThreadMarker,
    escape: Rc<dyn Fn()>,
    buttons: RefCell<Vec<Button>>,
    runs: RefCell<Vec<Rc<dyn Fn()>>>,
    /// The observations that take the list away when the window or the app loses the keys.
    watching: RefCell<Vec<Retained<ProtocolObject<dyn NSObjectProtocol>>>>,
    /// The node the live ones hang under and the colours they are drawn in.
    popup: NodeId,
    drawn: DrawnValues,
    /// A language to realize no text in: forgetting draws no node.
    empty_language: Localizer,
}

/// The panel of the list and what stands in it.
struct List {
    panel: Retained<ResultsWindow>,
    column: Retained<NSStackView>,
    width: Retained<NSLayoutConstraint>,
    /// The peers of the nodes the core declares live in the popup (the count, the message): the
    /// realizer tells VoiceOver each change of their text.
    live: RefCell<Realizer<AppKitFactory>>,
}

impl List {
    fn new(
        mtm: MainThreadMarker,
        popup: &NodeId,
        escape: Rc<dyn Fn()>,
        drawn: DrawnValues,
        localizer: &Localizer,
    ) -> Self {
        let this = ResultsWindow::alloc(mtm).set_ivars(PanelIvars { escape });
        let rect = CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(0.0, 0.0));
        let style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
        // SAFETY: `initWithContentRect:styleMask:backing:defer:` is valid for a freshly
        // allocated `NSPanel` subclass with a buffered backing store.
        let panel: Retained<ResultsWindow> = unsafe {
            msg_send![super(this),
                initWithContentRect: rect,
                styleMask: style,
                backing: NSBackingStoreType::Buffered,
                defer: false]
        };
        // SAFETY: the panel is owned by `Results`, not by AppKit, so closing it must not
        // release it.
        unsafe { panel.setReleasedWhenClosed(false) };
        panel.setOpaque(false);
        panel.setBackgroundColor(Some(&NSColor::clearColor()));
        panel.setHasShadow(true);
        let surface = card(mtm, &drawn);
        surface.setTranslatesAutoresizingMaskIntoConstraints(true);
        panel.setContentView(Some(&surface));
        let column = stack(
            mtm,
            Axis::Vertical,
            f64::from(AppKitTable.spacing(DesignValues::SEARCH_RESULTS_GAP)),
        );
        surface.addSubview(&column);
        let width = column.widthAnchor().constraintEqualToConstant(0.0);
        activate(&[
            width.clone(),
            column
                .topAnchor()
                .constraintEqualToAnchor_constant(&surface.topAnchor(), tight()),
            column
                .leadingAnchor()
                .constraintEqualToAnchor_constant(&surface.leadingAnchor(), tight()),
        ]);
        // No live node answers an input: the sink has nothing to hear.
        let sink: EventSink = Rc::new(|_| {});
        let mut live = Realizer::new(AppKitFactory::new(mtm, Arc::new(UnsupportedOpener), sink));
        // The popup, empty, is the first draw: the live node that comes next is a change.
        Results::bring(&mut live, popup, Vec::new(), &drawn, localizer);
        // The views of the live nodes stand in the panel, clipped to no size: VoiceOver finds
        // them in the window the list is in, and nothing of them is drawn.
        let host = view(mtm);
        host.setTranslatesAutoresizingMaskIntoConstraints(true);
        host.setWantsLayer(true);
        if let Some(layer) = host.layer() {
            layer.setMasksToBounds(true);
        }
        surface.addSubview(&host);
        if let Some(popup_view) = live.factory().view_of(popup) {
            host.addSubview(&popup_view);
        }
        Self {
            panel,
            column,
            width,
            live: RefCell::new(live),
        }
    }
}

impl Results {
    /// The list for the popup node `popup`; `localizer` is the language the live nodes of the
    /// popup are first drawn in.
    pub fn new(
        mtm: MainThreadMarker,
        popup: NodeId,
        escape: impl Fn() + 'static,
        drawn: DrawnValues,
        localizer: &Localizer,
    ) -> Self {
        Self {
            built: OnceCell::new(),
            mtm,
            escape: Rc::new(escape),
            buttons: RefCell::default(),
            runs: RefCell::default(),
            watching: RefCell::default(),
            popup,
            drawn,
            empty_language: Localizer::with_locale(localizer.locale()),
        }
    }

    /// The panel, built now if no query has needed it yet.
    fn list(&self) -> &List {
        self.built.get_or_init(|| {
            List::new(
                self.mtm,
                &self.popup,
                Rc::clone(&self.escape),
                self.drawn,
                &self.empty_language,
            )
        })
    }

    /// The panel, when it is on the screen.
    fn shown(&self) -> Option<&List> {
        self.built.get().filter(|list| list.panel.isVisible())
    }

    /// Brings `live` to the popup node holding `nodes`.
    fn bring(
        live: &mut Realizer<AppKitFactory>,
        popup: &NodeId,
        nodes: Vec<TreeNode>,
        drawn: &DrawnValues,
        localizer: &Localizer,
    ) {
        let tree = Tree::of(TreeNode::new(popup.clone(), NodeKind::Group).with_children(nodes));
        live.realize(&tree, drawn, localizer, Placement::Containers)
            .expect("the containers of AppKit need no frame");
    }

    /// Forgets what the list said, so the same result shown again is told again.
    fn forget(&self) {
        let Some(list) = self.built.get() else {
            return;
        };
        Self::bring(
            &mut list.live.borrow_mut(),
            &self.popup,
            Vec::new(),
            &self.drawn,
            &self.empty_language,
        );
    }

    /// Tells what the core declares live in the popup, `nodes` (none while the list is away): a
    /// change of their text is told once, as the realizer does for every live node.
    pub fn tell(&self, nodes: Vec<TreeNode>, localizer: &Localizer) {
        if nodes.is_empty() && self.built.get().is_none() {
            return;
        }
        Self::bring(
            &mut self.list().live.borrow_mut(),
            &self.popup,
            nodes,
            &self.drawn,
            localizer,
        );
    }

    /// Lists `items` under `anchor`.
    pub fn show_items(&self, mtm: MainThreadMarker, anchor: &NSView, items: &[Item]) {
        self.fill(anchor, |column, buttons, runs| {
            for item in items {
                let button = row(mtm, item, self.drawn);
                add_wide(column, button.view());
                buttons.push(button);
                runs.push(Rc::clone(&item.run));
            }
        });
    }

    /// Shows `text`, a notice, under `anchor`.
    pub fn show_message(&self, mtm: MainThreadMarker, anchor: &NSView, text: &str) {
        self.fill(anchor, |column, _, _| {
            let holder = view(mtm);
            pad_content(
                &holder,
                &help_label(mtm, text),
                pad(Spacing::TextInset),
                pad(Spacing::Related),
            );
            add_wide(column, &holder);
        });
    }

    fn fill(
        &self,
        anchor: &NSView,
        build: impl FnOnce(&NSStackView, &mut Vec<Button>, &mut Vec<Rc<dyn Fn()>>),
    ) {
        let Some(window) = anchor.window() else {
            return;
        };
        let list = self.list();
        clear(&list.column);
        let (mut buttons, mut runs) = (Vec::new(), Vec::new());
        build(&list.column, &mut buttons, &mut runs);
        *self.buttons.borrow_mut() = buttons;
        *self.runs.borrow_mut() = runs;
        let field = window.convertRectToScreen(anchor.convertRect_toView(anchor.bounds(), None));
        let (Some(from), Some(hang)) = (
            screen_rect(field),
            LayoutSpec::of(NodeKind::SearchPopup).hang,
        ) else {
            return;
        };
        // The width first: the column wraps to it, and its height is the list's.
        let (_, size) = hung_rect(hang, from, 1, &AppKitTable);
        list.width
            .setConstant(f64::from(size.width) - 2.0 * tight());
        list.column.layoutSubtreeIfNeeded();
        let height = whole(list.column.fittingSize().height + 2.0 * tight());
        let (corner, size) = hung_rect(hang, from, height, &AppKitTable);
        // The core's corner has y growing downwards, as `screen_rect` gave it; AppKit's origin
        // is the bottom left.
        list.panel.setFrame_display(
            CGRect::new(
                CGPoint::new(
                    f64::from(corner.x),
                    -f64::from(corner.y) - f64::from(height),
                ),
                CGSize::new(f64::from(size.width), f64::from(size.height)),
            ),
            true,
        );
        // A window nobody can see gets a list nobody can see.
        if window.alphaValue() == 0.0 {
            list.panel.setAlphaValue(0.0);
            list.panel.setIgnoresMouseEvents(true);
        }
        if list.panel.parentWindow().is_none() {
            // SAFETY: the panel is a live window that is not a child of any other.
            unsafe { window.addChildWindow_ordered(&list.panel, NSWindowOrderingMode::Above) };
        }
        if self.watching.borrow().is_empty() {
            *self.watching.borrow_mut() = watch(&list.panel, &window);
        }
    }

    /// Takes the list away. What it said is forgotten: the same result, shown again, is told.
    pub fn hide(&self) {
        if let Some(list) = self.built.get() {
            take_away(&list.panel);
        }
        // Nothing is told while the list goes away: no node, so the realizer has no change.
        self.forget();
    }

    /// What Return opens, as the core says; `None` when the list has no hit or is not on screen.
    /// Returned, not run, so the caller runs it with nothing of its own borrowed. The hits
    /// stay after [`Results::hide`]: opening one hides the list while its action runs.
    pub fn first_run(&self) -> Option<Rc<dyn Fn()>> {
        self.shown()?;
        result_to_open(&self.runs.borrow(), None).cloned()
    }

    /// Gives the keyboard to the first hit; `false` when the list has none, is not on screen
    /// or the hit cannot take the keys (Full Keyboard Access off): the box keeps them then.
    pub fn focus_first(&self) -> bool {
        let buttons = self.buttons.borrow();
        let Some(first) = buttons.first() else {
            return false;
        };
        let Some(list) = self.shown() else {
            return false;
        };
        if !list.panel.makeFirstResponder(Some(first.view())) {
            return false;
        }
        list.panel.makeKeyAndOrderFront(None);
        true
    }

    /// Whether the list has the keyboard.
    pub fn has_keys(&self) -> bool {
        self.built
            .get()
            .is_some_and(|list| list.panel.isKeyWindow())
    }

    pub(crate) fn visible(&self) -> bool {
        self.shown().is_some()
    }
}

impl Drop for Results {
    fn drop(&mut self) {
        // A rebuild in place keeps the window: the list must not stay a child of it, showing
        // hits whose actions belong to the page that is dropped.
        if let Some(list) = self.built.get() {
            take_away(&list.panel);
        }
        for observer in self.watching.get_mut().iter() {
            // SAFETY: `observer` came from `addObserverForName:...` on the default center.
            unsafe {
                NSNotificationCenter::defaultCenter()
                    .removeObserver(AsRef::<AnyObject>::as_ref(&**observer));
            }
        }
    }
}

/// Takes the panel off its window and the screen.
fn take_away(panel: &NSPanel) {
    if let Some(parent) = panel.parentWindow() {
        parent.removeChildWindow(panel);
    }
    panel.orderOut(None);
}

/// Takes the list away when the window or the app stops being the one with the keys. A turn
/// later, so the hand-over to the list itself (the down arrow) is not taken for a loss. Before
/// the window closes or goes to the Dock it goes at once: AppKit would give the list the keys.
fn watch(
    panel: &Retained<ResultsWindow>,
    window: &NSWindow,
) -> Vec<Retained<ProtocolObject<dyn NSObjectProtocol>>> {
    let check = {
        let (panel, window) = (panel.clone(), window.retain());
        Rc::new(move || {
            let (panel, window) = (panel.clone(), window.clone());
            crate::platform::runloop::once_after(
                Duration::ZERO,
                Box::new(move || {
                    if !window.isKeyWindow() && !panel.isKeyWindow() {
                        take_away(&panel);
                    }
                }),
            );
        })
    };
    let center = NSNotificationCenter::defaultCenter();
    let mut observers = Vec::new();
    // SAFETY: these are AppKit constants.
    let (resign_key, resign_active) = unsafe {
        (
            NSWindowDidResignKeyNotification,
            NSApplicationDidResignActiveNotification,
        )
    };
    for (name, object) in [
        (resign_key, Some(window as &AnyObject)),
        (resign_key, Some(&***panel as &AnyObject)),
        (resign_active, None),
    ] {
        let check = Rc::clone(&check);
        let block = RcBlock::new(move |_notification: NonNull<NSNotification>| check());
        // SAFETY: the block is `'static` and touches only the main-thread objects it owns,
        // and runs on the thread that posts (the main one, for window and app events).
        observers.push(unsafe {
            center.addObserverForName_object_queue_usingBlock(Some(name), object, None, &block)
        });
    }
    // SAFETY: these are AppKit constants.
    let leaving = unsafe {
        [
            NSWindowWillCloseNotification,
            NSWindowWillMiniaturizeNotification,
        ]
    };
    for name in leaving {
        let panel = panel.clone();
        let block = RcBlock::new(move |_notification: NonNull<NSNotification>| take_away(&panel));
        // SAFETY: as above.
        observers.push(unsafe {
            center.addObserverForName_object_queue_usingBlock(
                Some(name),
                Some(window as &AnyObject),
                None,
                &block,
            )
        });
    }
    observers
}

/// The flat button of a hit: its label on the left, its page on the right.
fn row(mtm: MainThreadMarker, item: &Item, drawn: DrawnValues) -> Button {
    let run = Rc::clone(&item.run);
    let button = push_button(mtm, "", move || run());
    let flat = button.view();
    flat.setBordered(false);
    set_accessibility_label(
        flat,
        &SearchHitRow::accessible_name(&item.label, &item.page),
    );
    let name = line_label(
        mtm,
        &item.label,
        tessera_ui_tables::macos::font_size(SearchHitRow::NAME_TEXT),
    );
    let page = line_label(
        mtm,
        &item.page,
        tessera_ui_tables::macos::font_size(SearchHitRow::SECTION_TEXT),
    );
    page.setTextColor(Some(&crate::peers::search_section_color(drawn)));
    for text in [&name, &page] {
        text.setTranslatesAutoresizingMaskIntoConstraints(false);
        flat.addSubview(text);
    }
    // The page keeps its size; the label gives way.
    name.setContentCompressionResistancePriority_forOrientation(
        AppKitTable.metric(SearchHitRow::NAME_RESISTANCE) as f32,
        objc2_app_kit::NSLayoutConstraintOrientation::Horizontal,
    );
    activate(&[
        flat.heightAnchor()
            .constraintEqualToConstant(f64::from(AppKitTable.metric(SearchHitRow::HEIGHT))),
        name.leadingAnchor()
            .constraintEqualToAnchor_constant(&flat.leadingAnchor(), pad(SearchHitRow::INSET)),
        name.centerYAnchor()
            .constraintEqualToAnchor(&flat.centerYAnchor()),
        page.trailingAnchor()
            .constraintEqualToAnchor_constant(&flat.trailingAnchor(), -pad(SearchHitRow::INSET)),
        page.centerYAnchor()
            .constraintEqualToAnchor(&flat.centerYAnchor()),
        name.trailingAnchor()
            .constraintLessThanOrEqualToAnchor_constant(
                &page.leadingAnchor(),
                -pad(SearchHitRow::LABEL_GAP),
            ),
    ]);
    button
}
