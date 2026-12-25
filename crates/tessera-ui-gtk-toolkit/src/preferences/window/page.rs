// SPDX-License-Identifier: GPL-3.0-or-later
//! The native realization of one page: the [`PageRenderer`] of GTK.
//!
//! The core [`WindowController`](tessera_ui::preferences::window_controller::WindowController)
//! owns the page (its state, its requests, its effects); this file only brings the tree the page
//! declares to the peers of the look, names what the search and the accessibility tree find by,
//! and reports what a peer says as a [`WindowInput`]. What it adds is native presentation and
//! nothing else: the key controller of the Layouts gallery, the page sheet with
//! the key caps of its order hint, and the names the parts of a page are told apart by.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::rc::{Rc, Weak};

use gtk4::gdk::{Key, ModifierType};
use gtk4::glib;
use gtk4::glib::Propagation;
use gtk4::prelude::*;
use tessera_ui::integration::{IntegrationAction, action_anchor};
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::about::{Action, action_of};
use tessera_ui::preferences::pages::cards::card_id;
use tessera_ui::preferences::pages::dialogs::{anchored_footer, default_button};
use tessera_ui::preferences::pages::driver::{PageRenderer, PreferencesPage, active_sheet};
use tessera_ui::preferences::pages::integration;
use tessera_ui::preferences::pages::layouts::{detail_id, remove_id};
use tessera_ui::preferences::pages::rules::new_id;
use tessera_ui::preferences::pages::shortcuts::{
    BASES_ANCHOR, SEARCH_ANCHOR, base_key_anchor, base_key_id, bases_toggle_id, chip_anchor,
    chip_id, command_anchor, filter_key, recorder_id, search_id,
};
use tessera_ui::preferences::sections::ShortcutFilter;
use tessera_ui::preferences::window_controller::WindowInput;
use tessera_ui::preferences::{OrderArrow, Segment, WindowSession};
use tessera_ui::toolkit::component::{Look, NodeKind, NodeState, Tree, TreeNode};
use tessera_ui::toolkit::event::{EventSink, UiEvent};
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::{Size, TranslationTable, ends_in_list};
use tessera_ui::toolkit::names::Spacing;
use tessera_ui::toolkit::realize::{Placement, RealizeError};

use super::super::chrome::{DialogHost, GtkLook, PageFrame, TreeRealizer};
use super::super::sheet::Sheet;
use super::super::widgets::common::find_where;
use crate::peers::{LookTable, px};

mod names;
use names::*;

mod editor;
mod keys;

/// Where the page sends what its peers report: the window's input funnel.
pub(super) type Post = Rc<dyn Fn(WindowInput)>;

/// The widget name of the Session page root, the handle the page tests find it by. It is not a
/// control anchor, so it does not start with the section prefix the core names its anchors by.
pub const AREAS_ROOT_NAME: &str = "tessera-areas-root";

/// The class of a page frame that ends in a bare list.
pub const BARE_END_CLASS: &str = "tessera-page-bare-end";

/// The name of the editor's sheet, which the search and the tests find the form by.
const RULE_EDITOR_NAME: &str = "rules.editor";
/// Widget name of the keys of the order hint, to find them again when the hint is drawn anew.
const ORDER_KEYS: &str = "tessera-rules-order-keys";

/// The application a page's factory is made for: the default one the window belongs to. The
/// factory only needs it for the surfaces of its own, which a page has none of.
pub(super) fn page_application() -> gtk4::Application {
    gtk4::gio::Application::default()
        .and_downcast::<gtk4::Application>()
        .unwrap_or_else(|| {
            gtk4::Application::builder()
                .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
                .build()
        })
}

/// Names `widget` as the control the anchor of a search result hands the reader to: the widget
/// name is the one record of the anchor (`focus::find_anchor`).
fn register_anchor(anchor: &str, widget: &impl IsA<gtk4::Widget>) {
    widget.set_widget_name(anchor);
}

/// Names the widget of every node of `tree` that carries a search anchor, by that anchor: the
/// tree says which node a search result lands on, so no page keeps a list of them. The anchor
/// goes on the node's control, not on the box around it. The page registers them again after
/// each realization: a node the tree dropped takes its widget with it.
fn register_tree_anchors(realizer: &dyn TreeRealizer, tree: &Tree) {
    for node in tree.nodes() {
        if let (Some(anchor), Some(widget)) = (&node.anchor, realizer.control(&node.id)) {
            register_anchor(anchor, &widget);
        }
    }
}

/// Marks the `page` frame whose tree ends in a bare list: it keeps the tail without the margin
/// of a titled group (`page_foot`), which the look's style takes from this class.
fn keep_foot(page: &gtk4::Widget, tree: &Tree) {
    if ends_in_list(tree.root()) {
        page.add_css_class(BARE_END_CLASS);
    }
}

/// The page sheet and the peers that realize its form.
struct Editor {
    /// The peers of the editor's tree. The window of the editor stays, hidden, between two
    /// openings: its form is shown in a sheet over the window of the page.
    realizer: RefCell<Box<dyn TreeRealizer>>,
    host: Rc<dyn DialogHost>,
    /// The sheet that shows the form while the page has an editor open.
    sheet: RefCell<Option<EditorSheet>>,
    choices: Rc<EditorChoices>,
}

/// The sheet and its node ids survive a close. Pending selections belong to one opening.
#[derive(Default)]
struct EditorChoices(RefCell<VecDeque<WindowInput>>);

impl EditorChoices {
    fn defer(self: &Rc<Self>, post: &Post, choice: WindowInput) {
        let mut pending = self.0.borrow_mut();
        pending.push_back(choice);
        if pending.len() == 1 {
            let (choices, post) = (Rc::clone(self), Rc::clone(post));
            glib::idle_add_local_once(move || choices.flush(&post));
        }
    }

    fn flush(&self, post: &Post) {
        // Posting can end the sheet and discard any remaining choices.
        for choice in std::iter::from_fn(|| self.0.borrow_mut().pop_front()) {
            post(choice);
        }
    }

    fn clear(&self) {
        self.0.borrow_mut().clear();
    }
}

struct EditorSheet {
    id: NodeId,
    sheet: Rc<Sheet>,
    /// A close signal from a replaced sheet must not dismiss its successor.
    active: Rc<Cell<bool>>,
}

/// One page, realized.
pub(super) struct PageView {
    section: SectionId,
    session: WindowSession,
    post: Post,
    frame: Box<dyn PageFrame>,
    body: RefCell<Box<dyn TreeRealizer>>,
    editor: Editor,
    /// Set while the peers are brought to a tree: what they report then is the program's own
    /// doing.
    realizing: Rc<Cell<bool>>,
    compact: Cell<bool>,
    /// The look's tight spacing, used between the order-hint key caps.
    order_key_gap: i32,
    /// The table of the look, which the core lays the tables of the page out with.
    table: LookTable,
    /// The natural size of each node the page realized: a node a form drops keeps the size it
    /// had, so the answer of the core does not swing between the forms.
    measured: RefCell<HashMap<NodeId, Size>>,
    /// Set while the page lays its tables out again: that realization asks nothing.
    fitting: Cell<bool>,
    /// The width the tables were last laid out for.
    fitted: Cell<i32>,
    /// The order hint the page last drew, drawn again when the tables are laid out again.
    order_hint: RefCell<Vec<Segment>>,
    /// The tree the body was last brought to, for the keys of the gallery.
    tree: RefCell<Option<Tree>>,
    /// The widget the key controller of the Layouts gallery is on.
    keyed: RefCell<Option<glib::WeakRef<gtk4::Widget>>>,
    me: Weak<PageView>,
}

impl PageView {
    /// The view of `section`, drawn with `look`, reporting through `post`.
    pub(super) fn new(
        look: &dyn GtkLook,
        app: &gtk4::Application,
        session: &WindowSession,
        post: &Post,
        section: SectionId,
    ) -> Rc<Self> {
        let realizing = Rc::new(Cell::new(false));
        let sink = |choices: Option<Rc<EditorChoices>>| -> EventSink {
            let (post, realizing) = (Rc::clone(post), Rc::clone(&realizing));
            Rc::new(move |event| {
                if realizing.get() {
                    return;
                }
                let (node, input) = match event {
                    UiEvent::Control { node, input } => (node, input),
                    // A drop reports from inside the drag: the rows are realized again after it.
                    UiEvent::Drop { node, onto } => {
                        let post = Rc::clone(&post);
                        glib::idle_add_local_once(move || post(WindowInput::Drop { node, onto }));
                        return;
                    }
                    _ => return,
                };
                // A drop-down reports from inside its own selection: realizing the tree again
                // then frees the widget GTK is still using.
                if let Some(choices) = &choices {
                    if matches!(input, Edit::Choice(_)) {
                        choices.defer(&post, WindowInput::Edit(node, input));
                        return;
                    }
                    // A press (in particular Save) must see the preceding selection.
                    choices.flush(&post);
                } else if matches!(input, Edit::Choice(_)) {
                    let post = Rc::clone(&post);
                    glib::idle_add_local_once(move || post(WindowInput::Edit(node, input)));
                    return;
                }
                post(WindowInput::Edit(node, input));
            })
        };
        let body = look.realizer(app, session.spoken(), sink(None));
        let choices = Rc::new(EditorChoices::default());
        let editor = Editor {
            realizer: RefCell::new(look.realizer(
                app,
                session.spoken(),
                sink(Some(Rc::clone(&choices))),
            )),
            choices,
            host: look.dialogs(),
            sheet: RefCell::new(None),
        };
        let table = LookTable::for_design(look.design());
        let view = Rc::new_cyclic(|me| Self {
            section,
            session: session.clone(),
            post: Rc::clone(post),
            frame: look.page(),
            body: RefCell::new(body),
            editor,
            realizing,
            compact: Cell::new(false),
            order_key_gap: px(table.spacing(Spacing::Tight)),
            table,
            measured: RefCell::new(HashMap::new()),
            fitting: Cell::new(false),
            fitted: Cell::new(0),
            order_hint: RefCell::new(Vec::new()),
            tree: RefCell::new(None),
            keyed: RefCell::new(None),
            me: me.clone(),
        });
        follow_width(&view);
        follow_text_style(&view);
        view
    }

    /// The widget the window shows for the section.
    pub(super) fn widget(&self) -> gtk4::Widget {
        self.frame.widget()
    }

    /// The widget of the node `id`, once it is realized.
    pub(super) fn native(&self, id: &NodeId) -> Option<gtk4::Widget> {
        self.body
            .try_borrow()
            .ok()?
            .native(id)
            .or_else(|| self.editor.realizer.try_borrow().ok()?.native(id))
    }

    /// The control of the node `id`, once it is realized.
    pub(super) fn control(&self, id: &NodeId) -> Option<gtk4::Widget> {
        self.body
            .try_borrow()
            .ok()?
            .control(id)
            .or_else(|| self.editor.realizer.try_borrow().ok()?.control(id))
    }

    /// The page lays its containers out in the narrow form or the wide one.
    pub(super) fn set_compact(&self, compact: bool) {
        self.compact.set(compact);
        if let Ok(body) = self.body.try_borrow() {
            body.set_compact(compact);
        }
    }

    /// Brings the peers to the tree `page` declares now, with the failure band of the window,
    /// and the sheet to the dialog the page holds.
    ///
    /// # Errors
    ///
    /// The peers could not place the tree.
    pub(super) fn render_page(
        &self,
        page: &dyn PreferencesPage,
        tree: Tree,
    ) -> Result<(), RealizeError> {
        self.realize(&tree)?;
        *self.order_hint.borrow_mut() = page.order_hint();
        self.name(&tree);
        self.follow_editor(&self.editor, page);
        *self.tree.borrow_mut() = Some(tree);
        self.fit()
    }

    /// Asks the core which tables of the page fold at the width the page has now, with the
    /// natural sizes of its widgets, and realizes the tree again when the answer changed.
    ///
    /// # Errors
    ///
    /// The peers could not place the tree.
    pub(super) fn fit(&self) -> Result<(), RealizeError> {
        let width = self.frame.widget().width();
        let Some(tree) = self.tree.borrow().clone() else {
            return Ok(());
        };
        if self.fitting.get() || width < 1 {
            return Ok(());
        }
        self.fitted.set(width);
        let drawn = (self.session.snapshot_provider)().drawn;
        let changed = {
            let Ok(mut body) = self.body.try_borrow_mut() else {
                return Ok(());
            };
            let mut measured = self.measured.borrow_mut();
            for node in tree.nodes() {
                if let Some(widget) = body.native(&node.id) {
                    let (_, wide, _, _) = widget.measure(gtk4::Orientation::Horizontal, -1);
                    let (_, high, _, _) = widget.measure(gtk4::Orientation::Vertical, wide);
                    let size = |value: i32| u32::try_from(value).unwrap_or(0);
                    measured.insert(
                        node.id.clone(),
                        Size {
                            width: size(wide),
                            height: size(high),
                        },
                    );
                }
            }
            let measure = |node: &TreeNode, limit: u32| {
                measured.get(&node.id).map_or(
                    Size {
                        width: 0,
                        height: 0,
                    },
                    |size| Size {
                        width: size.width.min(limit),
                        height: size.height,
                    },
                )
            };
            body.fold_tables(
                &tree,
                &self.table,
                u32::try_from(width).unwrap_or(0),
                &drawn,
                &measure,
            )
        };
        if !changed {
            return Ok(());
        }
        self.fitting.set(true);
        let outcome = self.realize(&tree);
        self.fitting.set(false);
        outcome?;
        self.name(&tree);
        Ok(())
    }

    fn realize(&self, tree: &Tree) -> Result<(), RealizeError> {
        let drawn = (self.session.snapshot_provider)().drawn;
        let spoken = self.session.spoken();
        let Ok(mut body) = self.body.try_borrow_mut() else {
            return Ok(());
        };
        self.realizing.set(true);
        let outcome = body.realize(tree, &drawn, &spoken, Placement::Containers);
        if outcome.is_ok() {
            if matches!(
                self.section,
                SectionId::Application | SectionId::Spacing | SectionId::Mouse | SectionId::Session
            ) {
                body.show_miniatures(tree);
            }
            // New containers are made in the wide form: the narrow window stacks them again.
            body.set_compact(self.compact.get());
        }
        self.realizing.set(false);
        outcome?;
        // The root of the page goes into the frame once: a peer the tree dropped takes its
        // widget with it, and the root is the one node that stays.
        if let Some(root) = body.native(&tree.root().id)
            && root.parent().is_none()
        {
            self.frame.append(&root);
        }
        body.mounted();
        keep_foot(&self.frame.widget(), tree);
        Ok(())
    }

    /// Names the page and the nodes the search and the accessibility tree find by anchor.
    fn name(&self, tree: &Tree) {
        let Ok(body) = self.body.try_borrow() else {
            return;
        };
        let realizer: &dyn TreeRealizer = &**body;
        let root_id = tree.root().id.clone();
        let root = realizer.native(&root_id);
        let name_root = |name: &str| {
            if let Some(root) = &root {
                root.set_widget_name(name);
            }
        };
        match self.section {
            SectionId::Application | SectionId::Spacing | SectionId::Mouse => {
                // Named by the id of its node, as the About page is: the peers made what it holds.
                name_root(&root_id.to_string());
                register_tree_anchors(realizer, tree);
            }
            SectionId::Session => {
                // The tree factory built what is under this widget; the page tests tell it by
                // the name.
                name_root(AREAS_ROOT_NAME);
                name_areas(realizer, tree);
            }
            SectionId::Layouts => {
                register_tree_anchors(realizer, tree);
                if let Some(root) = &root {
                    self.install_keys(root);
                }
            }
            SectionId::Shortcuts => {
                // The page tests tell what the tree factory built by this name.
                name_root("tessera-shortcuts-page");
                name_shortcuts(realizer, tree);
            }
            SectionId::Rules => {
                // Not an anchor: a name under `rules.` would be one the page tests expect in
                // the table.
                name_root("tessera-rules-page");
                name_rules(realizer, tree);
                self.draw_order_hint(realizer, &root_id, self.order_hint.borrow().clone());
            }
            SectionId::About => {
                name_root(&root_id.to_string());
                name_about(realizer, tree, &root_id);
            }
            SectionId::Contributed(_) => {
                name_root(&root_id.to_string());
                register_tree_anchors(realizer, tree);
            }
        }
    }
}

/// Re-measure the page when GTK changes text or theme, even at the same width.
fn follow_text_style(view: &Rc<PageView>) {
    let Some(settings) = gtk4::Settings::default() else {
        return;
    };
    let remeasure = {
        let view = Rc::downgrade(view);
        move || {
            let view = Weak::clone(&view);
            glib::idle_add_local_once(move || {
                let Some(view) = view.upgrade() else {
                    return;
                };
                let Some(tree) = view.tree.borrow().clone() else {
                    return;
                };
                if let Ok(body) = view.body.try_borrow() {
                    body.remeasure(&tree);
                }
            });
        }
    };
    let handlers = [
        settings.connect_gtk_xft_dpi_notify({
            let remeasure = remeasure.clone();
            move |_| remeasure()
        }),
        settings.connect_gtk_font_name_notify({
            let remeasure = remeasure.clone();
            move |_| remeasure()
        }),
        settings.connect_gtk_theme_name_notify({
            let remeasure = remeasure.clone();
            move |_| remeasure()
        }),
        settings.connect_gtk_application_prefer_dark_theme_notify(move |_| remeasure()),
    ];
    let settings = settings.downgrade();
    let handlers = RefCell::new(Some(handlers));
    view.widget().connect_destroy(move |_| {
        if let (Some(settings), Some(handlers)) = (settings.upgrade(), handlers.borrow_mut().take())
        {
            for handler in handlers {
                settings.disconnect(handler);
            }
        }
    });
}

/// Lays the tables of `view` out again whenever the width of its page changes. It listens to the
/// layout phase of the frame clock, which runs only when something was allocated: a tick callback
/// would keep the clock running on every frame for as long as the page is realized.
fn follow_width(view: &Rc<PageView>) {
    let widget = view.widget();
    let handler: Rc<RefCell<Option<(gtk4::gdk::FrameClock, glib::SignalHandlerId)>>> =
        Rc::default();
    let me = Rc::downgrade(view);
    widget.connect_realize({
        let handler = Rc::clone(&handler);
        move |page| {
            let Some(clock) = page.frame_clock() else {
                return;
            };
            let (me, page) = (me.clone(), page.downgrade());
            let id = clock.connect_layout(move |_| {
                let (Some(view), Some(page)) = (me.upgrade(), page.upgrade()) else {
                    return;
                };
                if page.width() != view.fitted.get() {
                    // Laid out between two frames, not inside the one the clock draws.
                    let me = Rc::downgrade(&view);
                    glib::idle_add_local_once(move || {
                        if let Some(view) = me.upgrade() {
                            let _ = view.fit();
                        }
                    });
                    view.fitted.set(page.width());
                }
            });
            if let Some((clock, id)) = handler.replace(Some((clock, id))) {
                clock.disconnect(id);
            }
        }
    });
    widget.connect_unrealize(move |_| {
        if let Some((clock, id)) = handler.take() {
            clock.disconnect(id);
        }
    });
}

impl Drop for PageView {
    /// The sheet is a layer of the window: it goes with the view that opened it.
    fn drop(&mut self) {
        self.end_sheets();
    }
}

impl PageView {
    /// Brings the control `node` back to the value its tree holds: the box shows the confirmed
    /// value again, and what was typed in it goes.
    pub(super) fn refresh_control(&self, node: &NodeId) {
        self.realizing.set(true);
        if let Ok(mut body) = self.body.try_borrow_mut() {
            body.refresh(node);
        }
        if let Ok(mut form) = self.editor.realizer.try_borrow_mut() {
            form.refresh(node);
        }
        self.realizing.set(false);
    }
}

impl PageRenderer for PageView {
    fn render(&mut self, tree: &Tree) -> Result<(), RealizeError> {
        self.realize(tree)
    }

    fn refresh(&mut self, node: &NodeId) {
        self.refresh_control(node);
    }
}

fn editor_name(section: SectionId, root: &TreeNode) -> &str {
    if section == SectionId::Rules {
        RULE_EDITOR_NAME
    } else {
        root.id.key("sheet").unwrap_or("page-editor")
    }
}

#[test]
fn contributed_page_sheet() {
    tessera_ui_test_support::test_support::extension::assert_page_sheet(|page| {
        let root = active_sheet(None, Some(page))?.root();
        assert_eq!(
            Some(editor_name(page.section(), root)),
            root.id.key("sheet")
        );
        Some(root.clone())
    });
}
