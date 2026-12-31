// SPDX-License-Identifier: GPL-3.0-or-later
//! The seams a look plugs into: the page frame, the dialog host, the look and its factory, the tree realizer and the window chrome.

use super::*;

/// What a [`WindowChrome`] calls to show the window it built: with `forward`, brings it
/// forward; without, maps it without asking for the focus, so a window rebuilt for a reload that
/// came from outside does not take the focus from the window the reader is in. An X11 manager
/// focuses a new window unless its `_NET_WM_USER_TIME` is 0 (the HUD maps the same way);
/// elsewhere the compositor decides.
pub fn present_window(window: &impl IsA<gtk4::Window>, forward: bool) {
    if forward {
        window.present();
        return;
    }
    let window = window.upcast_ref::<gtk4::Window>();
    WidgetExt::realize(window);
    if let Some(x11) = window
        .surface()
        .and_then(|surface| surface.downcast::<gdk4_x11::X11Surface>().ok())
    {
        x11.set_user_time(0);
    }
    window.set_visible(true);
}

/// What a page puts its realized tree in: the frame of a look around one section.
pub trait PageFrame {
    /// Puts the realized root of the page in the frame.
    fn append(&self, child: &gtk4::Widget);
    /// The widget the window shows for the section.
    fn widget(&self) -> gtk4::Widget;
}

/// A look's own modal dialog around a form: every look has one.
pub trait DialogHost {
    /// A modal dialog holding `body`, shown over the preferences window. The `node` declares
    /// the size of the dialog: the look reads it with
    /// [`dialog_size`](tessera_ui::toolkit::layout::dialog_size) and its own measures.
    fn dialog(
        &self,
        node: &TreeNode,
        title: &str,
        name: &str,
        body: &gtk4::Widget,
    ) -> Rc<dyn NativeDialog<gtk4::Widget>>;

    /// A modal dialog hosted inside the preferences window. Other looks retain their native host.
    fn owner_dialog(
        &self,
        node: &TreeNode,
        title: &str,
        name: &str,
        body: &gtk4::Widget,
    ) -> Rc<dyn NativeDialog<gtk4::Widget>> {
        self.dialog(node, title, name, body)
    }
}

/// One look of the GTK family: the frame of the pages and the chrome of the
/// window, chosen together.
///
/// The window receives its look instead of choosing one.
pub trait GtkLook {
    /// The frame every section of the window is realized in: the plain look's column, which the
    /// page node of the shell scrolls.
    fn page(&self) -> Box<dyn PageFrame> {
        Box::new(PlainPage::new(self.design()))
    }
    /// The modal dialogs of this look, shown over the preferences window; the plain look shows
    /// them as modal windows of the preferences window.
    fn dialogs(&self) -> Rc<dyn DialogHost> {
        Rc::new(PlainDialogs)
    }
    /// The frame of the window, built once per window.
    fn chrome(&self) -> Rc<dyn WindowChrome>;
    /// Dresses a window of this look: the marks and the sheets that its rules need. The window of
    /// the first start and Preferences both take them, so both are drawn alike.
    fn dress(&self, window: &gtk4::ApplicationWindow, _drawn: &DrawnValues) {
        crate::preferences::style::mark_design(window, self.design());
    }
    /// The design this look draws: its table gives the measures of the peers. GNOME by default.
    fn design(&self) -> Design {
        Design::Gnome
    }
    /// Whether the page draws the open section's name as a big title of its own. A look whose
    /// header already names the section ([`ChromeParts::section_title`]) answers `false`: the
    /// title stays in the tree for the reader and the accessibility tree, but is not drawn.
    fn draws_page_title(&self) -> bool {
        true
    }
    /// The realizer of the node tree of a page that is built from one: the peers of the look.
    /// The plain look makes the GTK ones; a look with components of its own wraps them.
    fn realizer(
        &self,
        app: &gtk4::Application,
        localizer: Rc<Localizer>,
        sink: EventSink,
    ) -> Box<dyn TreeRealizer> {
        Box::new(Realizer::new(
            GtkFactory::new(app, localizer, sink)
                .with_design(self.design())
                .with_table(LookTable::for_design(self.design())),
        ))
    }
}

/// A factory of peers whose widgets the window reads: what [`TreeRealizer`] needs of it.
pub trait LookFactory: ToolkitFactory {
    /// The native widget of the node `id`, once its peer is made.
    fn native(&self, id: &NodeId) -> Option<gtk4::Widget>;
    /// The control the node `id` realizes, which is the widget itself unless a row holds the
    /// control in a box of its own; a look that builds no such box keeps this answer.
    fn control(&self, id: &NodeId) -> Option<gtk4::Widget> {
        self.native(id)
    }
    /// The look's own modal dialog of the question node `id`, once its peer is made: a look with
    /// a dialog component of its own holds the question in it. `None`: the window of the peer
    /// is the dialog.
    fn dialog(&self, id: &NodeId) -> Option<Rc<dyn NativeDialog<gtk4::Widget>>>;
    /// Moves every container of the realization to the compact form, or back to the wide one.
    fn set_compact(&self, compact: bool);
    /// Draws the miniature each preview node of `tree` carries.
    fn show_miniatures(&self, tree: &Tree);
    /// A page root was attached to its frame; GTK relations can now target its widgets.
    fn mounted(&mut self) {}
}

impl LookFactory for GtkFactory {
    fn native(&self, id: &NodeId) -> Option<gtk4::Widget> {
        Self::native(self, id)
    }

    fn control(&self, id: &NodeId) -> Option<gtk4::Widget> {
        Self::control_of(self, id)
    }

    fn dialog(&self, _id: &NodeId) -> Option<Rc<dyn NativeDialog<gtk4::Widget>>> {
        None
    }

    fn set_compact(&self, compact: bool) {
        Self::set_compact(self, compact);
    }

    fn show_miniatures(&self, tree: &Tree) {
        Self::show_miniatures(self, tree);
    }
    fn mounted(&mut self) {
        self.relate();
        self.show_pending_grids();
    }
}

/// The realization of one tree of the window, whatever factory a look makes it with.
pub trait TreeRealizer {
    /// Brings the peers to `tree` ([`Realizer::realize`]).
    ///
    /// # Errors
    ///
    /// The tree cannot be placed: nothing was created or changed.
    fn realize(
        &mut self,
        tree: &Tree,
        drawn: &DrawnValues,
        localizer: &Localizer,
        placement: Placement<'_>,
    ) -> Result<(), RealizeError>;
    /// Shows the node `id` on its peer again ([`Realizer::refresh`]).
    fn refresh(&mut self, id: &NodeId);
    /// The native widget of the node `id`.
    fn native(&self, id: &NodeId) -> Option<gtk4::Widget>;
    /// The control the node `id` realizes: what an anchor names.
    fn control(&self, id: &NodeId) -> Option<gtk4::Widget>;
    /// See [`LookFactory::dialog`].
    fn dialog(&self, id: &NodeId) -> Option<Rc<dyn NativeDialog<gtk4::Widget>>>;
    /// See [`LookFactory::set_compact`].
    fn set_compact(&self, compact: bool);
    /// Asks the core which tables of `tree` fold at `width` ([`Realizer::fold_tables`]); the
    /// next [`TreeRealizer::realize`] lays them out in the compact form.
    fn fold_tables(
        &mut self,
        tree: &Tree,
        table: &LookTable,
        width: u32,
        drawn: &DrawnValues,
        measure: &dyn Fn(&TreeNode, u32) -> Size,
    ) -> bool;
    /// See [`LookFactory::show_miniatures`].
    fn show_miniatures(&self, tree: &Tree);
    /// Re-measures the rooted peers after the desktop changes text or style.
    fn remeasure(&self, _tree: &Tree) {}
    /// The page root was attached to its frame.
    fn mounted(&mut self) {}
}

impl<F: LookFactory> TreeRealizer for Realizer<F> {
    fn realize(
        &mut self,
        tree: &Tree,
        drawn: &DrawnValues,
        localizer: &Localizer,
        placement: Placement<'_>,
    ) -> Result<(), RealizeError> {
        Self::realize(self, tree, drawn, localizer, placement)
    }

    fn refresh(&mut self, id: &NodeId) {
        Self::refresh(self, id);
    }

    fn native(&self, id: &NodeId) -> Option<gtk4::Widget> {
        self.factory().native(id)
    }

    fn control(&self, id: &NodeId) -> Option<gtk4::Widget> {
        self.factory().control(id)
    }
    fn dialog(&self, id: &NodeId) -> Option<Rc<dyn NativeDialog<gtk4::Widget>>> {
        self.factory().dialog(id)
    }

    fn set_compact(&self, compact: bool) {
        self.factory().set_compact(compact);
    }

    fn fold_tables(
        &mut self,
        tree: &Tree,
        table: &LookTable,
        width: u32,
        drawn: &DrawnValues,
        measure: &dyn Fn(&TreeNode, u32) -> Size,
    ) -> bool {
        Self::fold_tables(self, tree, table, width, drawn, measure)
    }

    fn show_miniatures(&self, tree: &Tree) {
        self.factory().show_miniatures(tree);
    }
    fn remeasure(&self, tree: &Tree) {
        self.factory().realized(tree);
        LookFactory::show_miniatures(self.factory(), tree);
    }
    fn mounted(&mut self) {
        self.factory_mut().mounted();
    }
}

/// Places the parts of the preferences window in a toplevel of its look.
///
/// The window builds the parts and leaves the frame to the chrome. The chrome presents
/// the window, owns the width handling and reports a change between the
/// narrow and the wide form through [`ChromeParts::report_width`].
pub trait WindowChrome {
    /// Builds and presents the window of `app` around `parts`. The chrome presents it through
    /// [`present_window`] with [`ChromeParts::forward`], so a window rebuilt for a reload is
    /// not brought forward.
    fn build(&self, app: &gtk4::Application, parts: ChromeParts) -> ChromeWindow;
}
