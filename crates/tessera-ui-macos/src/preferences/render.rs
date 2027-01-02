// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "macos")]
//! The native realization of one page: the [`PageRenderer`] of AppKit.
//!
//! The core controller owns the page (its state, its requests, its effects); this file only
//! brings the tree the page declares to `AppKitFactory` peers and reports what a peer says as a
//! [`WindowInput`]. Three things of the page are native presentation and nothing else: the bar
//! of the Areas page that floats over its scroll area, the page sheet and the
//! sheet that carries a shortcut recording.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use objc2::rc::Retained;
use objc2::{MainThreadMarker, Message};
use objc2_app_kit::{
    NSAccessibility, NSLayoutConstraint, NSLayoutPriorityDefaultHigh, NSScrollView, NSView,
    NSWindow,
};
use objc2_foundation::{NSArray, NSEdgeInsets, NSSize, NSString};
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::page_composition;
use tessera_ui::preferences::pages::dialogs;
use tessera_ui::preferences::pages::driver::{PageRenderer, PreferencesPage, active_sheet};
use tessera_ui::preferences::pages::shortcuts::{page_id as shortcuts_page, search_id};
use tessera_ui::preferences::pages::state::Escape;
use tessera_ui::preferences::window_controller::WindowInput;
use tessera_ui::toolkit::component::{NodeKind, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::event::reorder::ordered_rows;
use tessera_ui::toolkit::event::{EventSink, UiEvent};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{
    Hang, Size, TranslationTable, floated_reserve, hung_reserve, page_foot,
};
use tessera_ui::toolkit::names::Measure;
use tessera_ui::toolkit::realize::{Placement, RealizeError, Realizer};
use tessera_ui::toolkit::recorder::RecordingSheet;
use tessera_ui_tables::macos::AppKitTable;

use crate::peers::{AppKitFactory, EscapeHook, begin_capture, editable_field, focus_in};
use crate::preferences::widgets::holds_focus;
use crate::preferences::widgets::rows::{Context, content_id};

mod sheets;

/// Where the page sends what its peers report: the window's input funnel.
pub(crate) type Post = Rc<dyn Fn(WindowInput)>;

/// The node the pages hang under.
fn window_id() -> NodeId {
    NodeId::root(Surface::Preferences).child("window")
}

/// The sheet that carries a recording of a page row.
struct Sheet {
    target: NodeId,
    /// Keeps the peers of the sheet alive.
    _body: Realizer<AppKitFactory>,
    window: Retained<NSWindow>,
}

/// One page, realized.
pub(crate) struct PageView {
    ctx: Context,
    post: Post,
    section: SectionId,
    mtm: MainThreadMarker,
    body: Realizer<AppKitFactory>,
    /// The bar of the selection and the notice of the last move, over the scroll area.
    float: Option<Realizer<AppKitFactory>>,
    /// The tree the floating part was last brought to.
    floating: Option<Tree>,
    over: Option<Retained<NSView>>,
    hung: Vec<Retained<NSLayoutConstraint>>,
    /// Set while the peers are brought to a tree: what they report then is the program's own doing.
    realizing: Rc<Cell<bool>>,
    /// The page recorder represented by the sheet.
    recording: Rc<RefCell<Option<NodeId>>>,
    sheet: Option<Sheet>,
    /// The sheet currently attached to the window.
    editor_id: Option<NodeId>,
    events: EventSink,
    escape: EscapeHook,
    page: NodeId,
    /// The space the page keeps under its last row (`page_foot`).
    foot: u32,
    /// The tree the body was last brought to, for the anchors the search jumps to.
    tree: Option<Tree>,
    /// The size each peer last measured, kept for the peers the compact form of a table
    /// removes: the core decides the form from the sizes of the wide form.
    measured: HashMap<NodeId, Size>,
    /// Set while the page is realized again in the form the core answered.
    fitting: bool,
}

impl PageView {
    /// The view of `section`, in the compact form or not, reporting through `post`.
    pub(crate) fn new(
        ctx: &Context,
        post: &Post,
        section: SectionId,
        compact: bool,
        mtm: MainThreadMarker,
    ) -> Self {
        let realizing = Rc::new(Cell::new(false));
        let recording: Rc<RefCell<Option<NodeId>>> = Rc::default();
        let events: EventSink = {
            let (post, realizing, recording) = (
                Rc::clone(post),
                Rc::clone(&realizing),
                Rc::clone(&recording),
            );
            Rc::new(move |event| {
                if realizing.get() {
                    return;
                }
                match event {
                    UiEvent::Control { node, input } => {
                        let input =
                            RecordingSheet::control(recording.borrow().as_ref(), &node, input);
                        post(input);
                    }
                    UiEvent::Reorder { node, arrow } => post(WindowInput::Reorder { node, arrow }),
                    UiEvent::Drop { node, onto } => post(WindowInput::Drop { node, onto }),
                    _ => {}
                }
            })
        };
        let escape: EscapeHook = {
            let post = Rc::clone(post);
            Rc::new(move || {
                post(WindowInput::Escape);
                // The window decides what Escape does: the box has nothing left to answer.
                Escape::Closed
            })
        };
        let make = |titleless: bool| {
            let mut factory = AppKitFactory::new(
                mtm,
                Arc::new(tessera_ui::UnsupportedOpener),
                Rc::clone(&events),
            )
            .with_localizer(ctx.spoken())
            .with_escape(Rc::clone(&escape));
            if titleless {
                factory = factory.without_page_title(&page_node(section));
            }
            let mut realizer = Realizer::new(factory);
            realizer.set_compact(compact);
            realizer
        };
        let float = page_composition::separate_floating_tree(section).then(|| make(false));
        Self {
            ctx: ctx.clone(),
            post: Rc::clone(post),
            section,
            mtm,
            body: make(true),
            float,
            floating: None,
            over: None,
            hung: Vec::new(),
            realizing,
            recording,
            sheet: None,
            editor_id: None,
            events,
            escape,
            page: page_node(section),
            foot: 0,
            tree: None,
            measured: HashMap::new(),
            fitting: false,
        }
    }

    /// Brings the peers to the tree `page` declares now, with the failure band of the window
    /// and the dialog the page holds.
    pub(crate) fn render_page(
        &mut self,
        page: &dyn PreferencesPage,
        tree: Tree,
    ) -> Result<(), RealizeError> {
        self.page = page.tree().root().id.clone();
        let tree = Self::tree_of(page, tree);
        self.render_tree(&tree)?;
        self.follow_editor(active_sheet(None, Some(page)));
        Ok(())
    }

    fn tree_of(page: &dyn PreferencesPage, banded: Tree) -> Tree {
        page_composition::with_page_dialog(
            page.section(),
            banded,
            active_sheet(None, Some(page)).map(Tree::root),
            &window_id(),
            &content_id(),
        )
    }

    fn render_tree(&mut self, tree: &Tree) -> Result<(), RealizeError> {
        let drawn = (self.ctx.snapshot_provider)().drawn;
        let spoken = self.ctx.spoken();
        self.realizing.set(true);
        let (outcome, foot) = if let Some(float) = &mut self.float {
            let (body, over) = page_composition::split_page_float(tree);
            let done = self
                .body
                .realize(&body, &drawn, &spoken, Placement::Containers)
                .and_then(|()| float.realize(&over, &drawn, &spoken, Placement::Containers));
            self.floating = Some(over);
            (done, page_foot(body.root()))
        } else {
            (
                self.body
                    .realize(tree, &drawn, &spoken, Placement::Containers),
                page_foot(tree.root()),
            )
        };
        self.realizing.set(false);
        outcome?;
        self.foot = foot;
        self.tree = Some(tree.clone());
        self.name_tools();
        match self.section {
            SectionId::Session => self.hang(),
            SectionId::Shortcuts => {
                self.size_search();
                self.settle_dialog(tree);
            }
            _ => {}
        }
        self.fit()
    }

    /// Asks the core which tables of the page take the compact form at the width the page has
    /// now, with the sizes its peers measure, and realizes the page again when the answer
    /// changed. The window calls it again each time the page changes width.
    pub(crate) fn fit(&mut self) -> Result<(), RealizeError> {
        let (Some(tree), Some(page)) = (self.tree.clone(), self.page_view()) else {
            return Ok(());
        };
        let width = page.frame().size.width;
        if width < 1.0 {
            return Ok(());
        }
        if self.fitting {
            return Ok(());
        }
        // A view answers by solving its whole subtree, and the core asks for few of the nodes: each
        // is measured when it is first asked for. Only a peer that is gone keeps its last size.
        let mut kept = std::mem::take(&mut self.measured);
        kept.retain(|id, _| self.view(id).is_none());
        let sizes = RefCell::new(kept);
        let body = self.body.factory().views();
        let float = self.float.as_ref().map(|float| float.factory().views());
        let drawn = (self.ctx.snapshot_provider)().drawn;
        let changed =
            self.body
                .fold_tables(&tree, &AppKitTable, width as u32, &drawn, |node, limit| {
                    let known = sizes.borrow().get(&node.id).copied();
                    let size = known.unwrap_or_else(|| {
                        let view = body(&node.id)
                            .or_else(|| float.as_ref().and_then(|view_of| view_of(&node.id)));
                        let size = view.map_or(
                            Size {
                                width: 0,
                                height: 0,
                            },
                            |view| {
                                let size = view.fittingSize();
                                Size {
                                    width: size.width.ceil() as u32,
                                    height: size.height.ceil() as u32,
                                }
                            },
                        );
                        sizes.borrow_mut().insert(node.id.clone(), size);
                        size
                    });
                    Size {
                        width: size.width.min(limit),
                        height: size.height,
                    }
                });
        self.measured = sizes.into_inner();
        if changed {
            self.fitting = true;
            let outcome = self.render_tree(&tree);
            self.fitting = false;
            outcome?;
        }
        Ok(())
    }

    /// The view of the page node: what the window puts where the body goes.
    pub(crate) fn page_view(&self) -> Option<Retained<NSView>> {
        self.view(&self.page)
    }

    /// The tree the page was last brought to.
    pub(crate) fn tree(&self) -> Option<&Tree> {
        self.tree.as_ref()
    }

    /// The native view of the node `id`, once it has a peer.
    pub(crate) fn view(&self, id: &NodeId) -> Option<Retained<NSView>> {
        self.body
            .factory()
            .view_of(id)
            .or_else(|| self.float.as_ref()?.factory().view_of(id))
    }

    /// The row the reader puts in order that holds the keyboard focus, on itself or on a control
    /// in it.
    pub(crate) fn focused_order_row(&self) -> Option<NodeId> {
        ordered_rows(self.tree.as_ref()?)
            .find(|row| self.view(&row.id).is_some_and(|view| holds_focus(&view)))
            .map(|row| row.id.clone())
    }

    /// The space the page keeps under its last row.
    pub(crate) fn foot(&self) -> u32 {
        self.foot
    }

    /// The nodes the search and a focus plan jump to: each anchor of the tree with its view.
    pub(crate) fn anchors(&self) -> Vec<(String, Retained<NSView>)> {
        self.tree
            .iter()
            .flat_map(Tree::nodes)
            .filter_map(|node| Some((node.anchor.clone()?, self.view(&node.id)?)))
            .collect()
    }

    /// The scroll area the page is in: the floating part of the Areas page hangs over it, and
    /// the toasts of the body float over it.
    pub(crate) fn float_over(&mut self, over: &NSView) {
        let Some(float) = &self.float else {
            self.body.factory().float_over(over);
            return;
        };
        float.factory().float_over(over);
        if let Some(bar) = float.factory().view_of(&self.page) {
            over.addSubview(&bar);
            self.over = Some(over.retain());
            self.hang();
        }
    }

    /// The window the page is in.
    pub(crate) fn window(&self) -> Option<Retained<NSWindow>> {
        self.page_view()?.window()
    }

    /// Names each tool switch by its wire name, which the node carries in its key: the switch
    /// has no text of its own, so a screen reader would read it with no name.
    fn name_tools(&self) {
        for record in self.body.factory().peers() {
            if let Some(tool) = record.id.key("tool")
                && let Some(view) = record
                    .object
                    .as_ref()
                    .and_then(|object| object.downcast_ref::<NSView>())
            {
                view.setAccessibilityLabel(Some(&NSString::from_str(tool)));
            }
        }
    }

    /// The search field of the Shortcuts page is the height the core's table gives a search
    /// field: the system's own search field is shorter.
    fn size_search(&self) {
        let Some(field) = self.view(&search_id(&shortcuts_page(&content_id()))) else {
            return;
        };
        let name = NSString::from_str("shortcuts-search-height");
        let height = field
            .constraints()
            .iter()
            .find(|constraint| constraint.identifier().as_deref() == Some(&*name))
            .unwrap_or_else(|| {
                let made = field.heightAnchor().constraintEqualToConstant(f64::from(
                    AppKitTable.metric(Measure::SearchHeight),
                ));
                made.setIdentifier(Some(&name));
                made
            });
        height.setActive(true);
    }
}

impl PageRenderer for PageView {
    fn render(&mut self, tree: &Tree) -> Result<(), RealizeError> {
        self.render_tree(tree)
    }

    fn refresh(&mut self, node: &NodeId) {
        // The box ends its edit, so the confirmed value replaces the text typed in it.
        let field = self.view(node).as_deref().and_then(editable_field);
        if let Some(field) = &field {
            field.abortEditing();
        }
        self.realizing.set(true);
        self.body.refresh(node);
        self.realizing.set(false);
        if let Some(field) = field {
            focus_in(&field);
        }
    }
}

/// The node of the page of `section`.
fn page_node(section: SectionId) -> NodeId {
    content_id().keyed("page", section.id())
}

/// Leaves `room` under the content of the scroll view in the scroll area `over`.
fn reserve(over: &NSView, room: f64) {
    let Some(scroll) = over
        .subviews()
        .iter()
        .find_map(|view| view.downcast::<NSScrollView>().ok())
    else {
        return;
    };
    let at = scroll.contentInsets();
    scroll.setAutomaticallyAdjustsContentInsets(false);
    scroll.setContentInsets(NSEdgeInsets { bottom: room, ..at });
}

/// The sheet window of a realized question: the one native window its peers hold.
pub(crate) fn sheet_of(body: &Realizer<AppKitFactory>) -> Option<Retained<NSWindow>> {
    body.factory().peers().iter().find_map(|record| {
        record
            .object
            .as_ref()?
            .downcast_ref::<NSWindow>()
            .map(|window| window.retain())
    })
}

/// A page realized on its own, for the native runner: the view of the page node and what keeps
/// its peers alive.
pub struct PageForTest {
    pub view: Retained<NSView>,
    page: Box<dyn PreferencesPage>,
    keep: PageView,
}

impl PageForTest {
    /// Fits the page to the width it has now, as the window does each time the page changes
    /// width.
    ///
    /// # Panics
    ///
    /// The page cannot be realized again.
    pub fn fit(&mut self) {
        self.keep.fit().expect("the page realizes");
    }

    /// How many nodes of the page have a view, and how many of those views the last fit measured.
    pub fn viewed_and_measured(&self) -> (usize, usize) {
        let viewed = self
            .keep
            .tree
            .iter()
            .flat_map(Tree::nodes)
            .filter(|node| self.keep.view(&node.id).is_some())
            .count();
        (viewed, self.keep.measured.len())
    }

    /// Each view the last fit measured, with the size it used.
    pub fn measured(&self) -> Vec<(Retained<NSView>, NSSize)> {
        let sizes = self.keep.measured.iter();
        sizes
            .filter_map(|(id, size)| {
                let size = NSSize::new(f64::from(size.width), f64::from(size.height));
                Some((self.keep.view(id)?, size))
            })
            .collect()
    }

    /// The anchor of every control the page draws now.
    pub fn anchors(&self) -> Vec<String> {
        self.keep
            .anchors()
            .into_iter()
            .map(|(anchor, _)| anchor)
            .collect()
    }

    /// Opens the fold above the control `anchor` names, as a search hit does, and says whether
    /// the page draws that control afterwards.
    pub fn reveal(&mut self, anchor: &str) -> bool {
        let effects = self.page.reveal(anchor);
        if effects.iter().any(|effect| {
            matches!(
                effect,
                tessera_ui::preferences::pages::driver::PageEffect::Realize
            )
        }) {
            self.keep
                .render_page(&*self.page, self.page.tree().clone())
                .expect("the page realizes");
        }
        self.keep.anchors().iter().any(|(name, _)| name == anchor)
    }
}

/// Opens the page of `section` over `model` and realizes it, in the compact form or not.
///
/// # Panics
///
/// The page cannot be opened or realized.
pub fn page_for_test(
    model: tessera_ui::preferences::PreferencesModel,
    section: SectionId,
    compact: bool,
    mtm: MainThreadMarker,
) -> PageForTest {
    let localizer = Rc::new(tessera_i18n::Localizer::with_locale(model.locale));
    let ctx = crate::preferences::widgets::rows::context(
        localizer,
        Rc::new(|_| Ok(())),
        Rc::new(move || model.clone()),
    )
    // The session lists windows: the Areas page draws its list and the search finds it.
    .with_open_windows(Rc::new(|| {
        tessera_ui::preferences::OpenWindows::Listed(Vec::new())
    }));
    let pages =
        tessera_ui::preferences::pages::page_set::PageSet::<crate::profile::AppKitProfile>::new(
            ctx.clone(),
            window_id(),
            content_id(),
        );
    let page = pages.open(section).expect("the page opens");
    let post: Post = Rc::new(|_| {});
    let mut view = PageView::new(&ctx, &post, section, compact, mtm);
    view.render_page(&*page, page.tree().clone())
        .expect("the page realizes");
    PageForTest {
        view: view.page_view().expect("the page node has its peer"),
        page,
        keep: view,
    }
}

#[test]
fn contributed_page_sheet() {
    tessera_ui_test_support::test_support::extension::assert_page_sheet(|page| {
        PageView::tree_of(page, page.tree().clone())
            .nodes()
            .find(|n| n.kind == NodeKind::Sheet)
            .cloned()
    });
}

#[cfg(test)]
mod tests;
