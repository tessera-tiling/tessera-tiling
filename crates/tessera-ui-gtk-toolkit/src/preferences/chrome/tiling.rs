// SPDX-License-Identifier: GPL-3.0-or-later
//! The tiling state the chrome shows: its parts, the header end and how it follows the core's tiling nodes.

use super::*;

/// What the window hands its chrome: already localized texts and the widgets
/// it built.
pub struct ChromeParts {
    /// The window title.
    pub title: String,
    /// The language of the window, for the texts the chrome words itself.
    pub localizer: Rc<Localizer>,
    /// The width the window is held at ([`hold_width`]) and the height it opens at.
    pub size: (i32, i32),
    /// Presented modal: a tiling session never claims a modal window, so a
    /// test that owns its geometry sets this before the window appears.
    pub modal: bool,
    /// Brought forward (with the focus) when shown; `false` maps a window rebuilt for a reload
    /// that came from outside without taking the focus.
    pub forward: bool,
    /// The section list.
    pub navigation: gtk4::Widget,
    /// The search field with its shortcut hint inside: the top of the sidebar, above the section
    /// list; a chrome with no sidebar in a narrow window keeps it on screen above its selector.
    pub search: gtk4::Widget,
    /// The title and description of the open section.
    pub section_header: gtk4::Widget,
    /// The label that holds the name of the open section: it keeps the heading of the page and
    /// follows the section on screen. A chrome whose header shows the section name follows its
    /// text (both chromes of the GTK family do).
    pub section_title: gtk4::Label,
    /// The stack of the sections.
    pub body: gtk4::Widget,
    /// The organization switch the header carries at its end, when the window has one.
    pub tiling: Option<TilingState>,
    /// Reports the width of the window in logical pixels, once per change; the core derives the
    /// form from it and answers whether it is the narrow one. The chrome applies that form.
    pub report_width: Rc<dyn Fn(u32) -> bool>,
    /// The drawn values the core hands the window, which the peers of the shell are drawn with.
    pub drawn: DrawnValues,
}

/// A part of the window that follows the session: told whether the session organizes windows
/// and why it may be paused, it answers whether it is still interested.
pub type Observer = Box<dyn Fn(bool, Option<tessera_i18n::Message>) -> bool>;

/// A part of the window that follows its form: told whether the window is narrow.
pub type Fitter = Box<dyn Fn(bool)>;

/// The organization switch of the window header, as the window hands it to its chrome: the
/// state the shell tree is built with, what to do when the reader flips the switch, and how the
/// switch follows the session.
///
/// The chrome draws the switch from the shell tree ([`shell`]); it holds no rule about it. A
/// flip reaches `toggle` as the command the tray and the shortcut run; the session decides, and
/// `follow` brings the answer back, so a refused toggle puts the switch where the session is.
#[derive(Clone)]
pub struct TilingState {
    /// Why the switch is temporarily unavailable.
    pub pause_reason: Option<tessera_i18n::Message>,
    pub waiting_for_answer: Rc<dyn Fn() -> bool>,
    pub integration_reason: Rc<dyn Fn() -> Option<tessera_i18n::Message>>,
    /// Whether the session organizes windows when the window opens.
    pub enabled: bool,
    /// The reader flipped the switch to the given state: runs the command and tells the window
    /// the session changed.
    pub toggle: Rc<dyn Fn(bool)>,
    /// Registers `observer`, called with whether the session organizes windows each time the
    /// session changes; it answers whether it is still interested.
    pub follow: Rc<dyn Fn(Observer)>,
    /// Registers `observer`, called now and each time the window turns narrow or wide.
    pub narrow: Rc<dyn Fn(Fitter)>,
}

/// The header end a chrome that draws its own header takes from [`ChromeParts::header_end`].
pub struct HeaderEnd {
    /// The switch and its state text, drawn from the shell tree.
    pub widget: gtk4::Widget,
    /// The state text beside the switch; it hides itself in the narrow form.
    pub state: Option<gtk4::Label>,
}

impl ChromeParts {
    /// The organization switch of the header, realized from the shell tree, for a chrome that
    /// has a header of its own (the libadwaita one). `None` when the window has no switch.
    pub fn header_end(&self, app: &gtk4::Application) -> Option<HeaderEnd> {
        let tiling = self.tiling.as_ref()?;
        let reason = Rc::clone(&tiling.integration_reason);
        let waiting = Rc::clone(&tiling.waiting_for_answer);
        let header_of = move |on: bool, pause_reason| {
            let tree = shell_with(
                |_| false,
                SectionId::all()[0],
                Some(on),
                &ShellOptions {
                    pause_reason,
                    waiting_for_answer: waiting(),
                    integration_reason: reason(),
                    ..ShellOptions::default()
                },
            );
            Tree::of(child(tree.root(), NodeKind::Header).clone())
        };
        let tree = header_of(tiling.enabled, tiling.pause_reason);
        let (switch, state) = tiling_nodes(tree.root());
        let end = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        let mut factory = GtkFactory::new(app, Rc::clone(&self.localizer), tiling_sink(tiling));
        factory.adopt_header_end(tree.root().id.clone(), &end);
        let mut realizer = Realizer::new(factory);
        realizer
            .realize(&tree, &self.drawn, &self.localizer, Placement::Containers)
            .expect("the header realizes with container placement");
        let label = realizer
            .factory()
            .native(&state)
            .and_downcast::<gtk4::Label>();
        let realizer = Rc::new(RefCell::new(Some(realizer)));
        follow_tiling(
            tiling,
            &realizer,
            header_of,
            switch,
            &self.localizer,
            self.drawn,
        );
        if let Some(label) = &label {
            keep_state_text(label, tiling);
        }
        // The realization lives as long as the observer the session holds for it, which the
        // window drops when it is destroyed.
        Some(HeaderEnd {
            widget: end.upcast(),
            state: label,
        })
    }
}

/// The switch and the state text of the header `node` of the shell tree.
pub(super) fn tiling_nodes(node: &TreeNode) -> (NodeId, NodeId) {
    (
        child(node, NodeKind::Switch).id.clone(),
        child(node, NodeKind::Info).id.clone(),
    )
}

/// Where the peers of the header report: a flip of the switch is the toggle command.
pub(super) fn tiling_sink(tiling: &TilingState) -> EventSink {
    let toggle = Rc::clone(&tiling.toggle);
    Rc::new(move |event| {
        if let UiEvent::Control {
            node,
            input: Edit::Toggle(on),
        } = event
            && node.key("row") == Some(ControlId::Tiling.id())
        {
            toggle(on);
        }
    })
}

/// Brings the switch to the state of the session each time it changes: the tree is built again
/// with the new state, and the switch is shown again from it, so a toggle the session refused
/// puts the switch back (the tree did not change, the control did).
pub(super) fn follow_tiling(
    tiling: &TilingState,
    realizer: &Rc<RefCell<Option<Realizer<GtkFactory>>>>,
    tree_of: impl Fn(bool, Option<tessera_i18n::Message>) -> Tree + 'static,
    switch: NodeId,
    localizer: &Rc<Localizer>,
    drawn: DrawnValues,
) {
    let (realizer, localizer) = (Rc::clone(realizer), Rc::clone(localizer));
    (tiling.follow)(Box::new(move |on, pause_reason| {
        let mut held = realizer.borrow_mut();
        let Some(realizer) = held.as_mut() else {
            return false;
        };
        let _ = realizer.realize(
            &tree_of(on, pause_reason),
            &drawn,
            &localizer,
            Placement::Containers,
        );
        realizer.refresh(&switch);
        true
    }));
}

/// Sizes the state text and hides it where it cannot be read whole: in the narrow form, and at
/// a large desktop text scale, where the title of the page keeps the header (WCAG 1.4.4). The
/// switch keeps its accessible name and tooltip. The text sits before the switch.
pub(super) fn keep_state_text(label: &gtk4::Label, tiling: &TilingState) {
    label.set_widget_name("application.tiling-state");
    label.add_css_class("tessera-tiling-state");
    label.set_wrap(false);
    label.set_max_width_chars(px(GnomeHig.metric(Measure::StateTextChars)));
    label.set_margin_end(row_spacing());
    if let Some(parent) = label.parent().and_downcast::<gtk4::Box>() {
        parent.reorder_child_after(label, None::<&gtk4::Widget>);
    }
    let narrow = Rc::new(Cell::new(false));
    let show = {
        let (label, narrow) = (label.downgrade(), Rc::clone(&narrow));
        move || {
            let large = gtk4::Settings::default().is_some_and(|settings| {
                settings.gtk_xft_dpi() >= Text::LARGE_TEXT_THRESHOLD_DPI as i32 * 1024
            });
            if let Some(label) = label.upgrade() {
                label.set_visible(PreferencesWindowPolicy::show_organization_status(
                    narrow.get(),
                    large,
                ));
            }
        }
    };
    (tiling.narrow)(Box::new({
        let show = show.clone();
        move |now| {
            narrow.set(now);
            show();
        }
    }));
    if let Some(settings) = gtk4::Settings::default() {
        let handler = settings.connect_gtk_xft_dpi_notify(move |_| show());
        let settings = settings.downgrade();
        // The settings outlive the window: the handler goes with the label.
        let handler = Rc::new(RefCell::new(Some(handler)));
        label.connect_destroy(move |_| {
            if let (Some(settings), Some(handler)) =
                (settings.upgrade(), handler.borrow_mut().take())
            {
                settings.disconnect(handler);
            }
        });
    }
}

/// The gap between the state text and the switch.
pub(super) fn row_spacing() -> i32 {
    px(GnomeHig.spacing(Spacing::Related))
}
