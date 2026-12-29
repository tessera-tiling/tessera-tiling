// SPDX-License-Identifier: GPL-3.0-or-later
//! The list of the sidebar: an `NSTableView` whose rows are the pages.

use std::cell::RefCell;

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSControlTextEditingDelegate, NSScrollView, NSScrollerStyle, NSTableCellView, NSTableColumn,
    NSTableRowView, NSTableView, NSTableViewDataSource, NSTableViewDelegate, NSTableViewStyle,
    NSView,
};
use objc2_foundation::{
    NSIndexSet, NSInteger, NSNotification, NSObject, NSObjectProtocol, NSSize, NSString,
};
use tessera_ui::toolkit::component::NodeKind;
use tessera_ui::toolkit::factory::ResolvedNode;
use tessera_ui::toolkit::layout::TranslationTable;

use super::board::hint_of;
use super::factory::AppKitFactory;
use super::native::{Built, Native, Slot};
use super::peer::AppKitPeer;
use crate::preferences::widgets::{self};
use crate::preferences::window::nav_symbol;

/// The rows of the sidebar table: the table keeps its data source weakly, so the sidebar peer
/// holds this one.
pub(super) struct NavIvars {
    pub(super) cells: RefCell<Vec<Retained<NSTableCellView>>>,
    /// The row of the page the core shows (its node is `Checked(true)`).
    shown: RefCell<Option<Retained<NSTableCellView>>>,
}

define_class!(
    // SAFETY: `NSObject` has no subclassing requirements; the class adds only an ivar and no
    // `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "TesseraNavSource"]
    #[ivars = NavIvars]
    pub(super) struct NavSource;

    // SAFETY: `NSObjectProtocol` has no extra requirements.
    unsafe impl NSObjectProtocol for NavSource {}

    // SAFETY: the data source method below matches its protocol signature.
    unsafe impl NSTableViewDataSource for NavSource {
        #[unsafe(method(numberOfRowsInTableView:))]
        fn number_of_rows(&self, _table: &NSTableView) -> NSInteger {
            NSInteger::try_from(self.ivars().cells.borrow().len()).unwrap_or(NSInteger::MAX)
        }
    }

    // SAFETY: `NSControlTextEditingDelegate` only has optional methods.
    unsafe impl NSControlTextEditingDelegate for NavSource {}

    // SAFETY: the delegate method below matches its protocol signature.
    unsafe impl NSTableViewDelegate for NavSource {
        #[unsafe(method(tableView:viewForTableColumn:row:))]
        fn view_for_row(
            &self,
            _table: &NSTableView,
            _column: Option<&NSTableColumn>,
            row: NSInteger,
        ) -> *mut NSView {
            let cells = self.ivars().cells.borrow();
            let Some(cell) = usize::try_from(row).ok().and_then(|row| cells.get(row)) else {
                return std::ptr::null_mut();
            };
            // The caller owns nothing: hand the view over autoreleased.
            Retained::autorelease_return(Retained::into_super(cell.clone()))
        }

        #[unsafe(method(tableView:rowViewForRow:))]
        fn row_view_for_row(&self, _table: &NSTableView, _row: NSInteger) -> *mut NSTableRowView {
            Retained::autorelease_return(Retained::into_super(widgets::AccentRowView::new(
                self.mtm(),
                None,
            )))
        }

        #[unsafe(method(tableViewSelectionDidChange:))]
        fn selection_changed(&self, _notification: &NSNotification) {}
    }
);

impl NavSource {
    pub(super) fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(NavIvars {
            cells: RefCell::new(Vec::new()),
            shown: RefCell::new(None),
        });
        // SAFETY: `NSObject`'s `init` is valid for a freshly allocated subclass instance.
        unsafe { msg_send![super(this), init] }
    }

    /// Puts `cell` at `index`, or last when the sidebar has fewer rows.
    pub(super) fn insert(&self, cell: &Retained<NSTableCellView>, index: usize) {
        let mut cells = self.ivars().cells.borrow_mut();
        let index = index.min(cells.len());
        cells.insert(index, cell.clone());
    }

    pub(super) fn take(&self, cell: &NSTableCellView) {
        self.ivars()
            .cells
            .borrow_mut()
            .retain(|held| !std::ptr::eq(&**held, cell));
    }

    /// Records whether the core shows the page of `cell` (`Checked(on)`) and selects its row.
    pub(super) fn show(&self, cell: &Retained<NSTableCellView>, on: bool, table: &NSTableView) {
        let mut shown = self.ivars().shown.borrow_mut();
        if on {
            *shown = Some(cell.clone());
        } else if shown.as_ref().is_some_and(|held| held == cell) {
            *shown = None;
        }
        drop(shown);
        self.select(table);
    }

    /// Selects the row of the page the core shows; the table never picks one itself.
    pub(super) fn select(&self, table: &NSTableView) {
        let shown = self.ivars().shown.borrow();
        if let Some(row) = shown.as_ref().and_then(|shown| {
            self.ivars()
                .cells
                .borrow()
                .iter()
                .position(|held| held == shown)
        }) {
            table.selectRowIndexes_byExtendingSelection(&NSIndexSet::indexSetWithIndex(row), false);
        }
    }
}

impl AppKitFactory {
    /// The list of the sidebar: the scrolled source list, whose rows are the nav items. The
    /// sidebar around it holds the search above it.
    pub(super) fn sidebar_list_of(&mut self, node: &ResolvedNode) -> AppKitPeer {
        let table = NSTableView::new(self.mtm);
        table.setHeaderView(None);
        // The row is as tall as its cell asks.
        table.setUsesAutomaticRowHeights(true);
        table.setStyle(NSTableViewStyle::SourceList);
        table.setAllowsEmptySelection(false);
        // The rows stand the gap the list declares apart, as the children of any list do.
        let gap = hint_of(node)
            .and_then(|hint| hint.gap)
            .map_or(0.0, |name| f64::from(self.table.spacing(name)));
        table.setIntercellSpacing(NSSize::new(table.intercellSpacing().width, gap));
        let source = NavSource::new(self.mtm);
        let column = NSTableColumn::initWithIdentifier(
            NSTableColumn::alloc(self.mtm),
            &NSString::from_str("page"),
        );
        table.addTableColumn(&column);
        // SAFETY: the source is kept alive by the list peer, as the table holds it weakly.
        unsafe {
            table.setDataSource(Some(ProtocolObject::from_ref(&*source)));
            table.setDelegate(Some(ProtocolObject::from_ref(&*source)));
        }
        let scroll = NSScrollView::new(self.mtm);
        scroll.setDocumentView(Some(&table));
        scroll.setHasVerticalScroller(true);
        // As Finder's sidebar: no scroller while the rows fit, so it never narrows the column.
        // Overlay, as the page's: a legacy scroller (a mouse, or "always show scroll bars")
        // would take its width from the rows once they overflow.
        scroll.setScrollerStyle(NSScrollerStyle::Overlay);
        scroll.setAutohidesScrollers(true);
        scroll.setDrawsBackground(false);
        scroll.setTranslatesAutoresizingMaskIntoConstraints(false);
        let built = Built {
            native: Native::SourceList {
                scroll,
                table: table.clone(),
            },
            slot: Some(Slot::Rows {
                source: source.clone(),
                table,
            }),
            owner: Some(Box::new(source)),
        };
        self.peer(node, NodeKind::List, built)
    }

    pub(super) fn realize_nav_item(&mut self, node: &ResolvedNode) -> AppKitPeer {
        let symbol = node.symbol.and_then(nav_symbol);
        self.realize_nav_row(node, NodeKind::NavItem, symbol)
    }

    /// The caption of a sidebar group: a header row of the source list, as tall as the core
    /// counts it, so the pages under it stand where the core puts them.
    pub(super) fn realize_nav_group(&mut self, node: &ResolvedNode) -> AppKitPeer {
        self.realize_nav_row(node, NodeKind::Info, None)
    }

    /// The line before the untitled last group of the sidebar: a row of the source list that
    /// holds the system separator.
    pub(super) fn realize_nav_separator(&mut self, node: &ResolvedNode) -> AppKitPeer {
        let spacing = match self
            .scene
            .borrow()
            .slots
            .get(node.parent.as_ref().unwrap_or(&node.id))
        {
            Some(Slot::Rows { table, .. }) => table.intercellSpacing().height,
            _ => 0.0,
        };
        let cell = widgets::separator_cell(self.mtm, spacing);
        self.realize_nav_cell(node, NodeKind::Separator, cell)
    }

    fn realize_nav_row(
        &mut self,
        node: &ResolvedNode,
        kind: NodeKind,
        symbol: Option<&'static str>,
    ) -> AppKitPeer {
        let cell = widgets::sidebar_cell(self.mtm, "", symbol, None, None);
        if let Some(icon) = unsafe { cell.imageView() }
            && let Some(image) = super::symbol::image(node, &icon)
        {
            icon.setImage(Some(&image));
        }
        self.realize_nav_cell(node, kind, cell)
    }

    fn realize_nav_cell(
        &mut self,
        node: &ResolvedNode,
        kind: NodeKind,
        cell: Retained<NSTableCellView>,
    ) -> AppKitPeer {
        let native = match self
            .scene
            .borrow()
            .slots
            .get(node.parent.as_ref().unwrap_or(&node.id))
        {
            Some(Slot::Rows { source, table }) => Native::Row {
                cell: cell.clone(),
                source: source.clone(),
                table: table.clone(),
            },
            _ => Native::View(Retained::into_super(cell)),
        };
        self.peer(
            node,
            kind,
            Built {
                native,
                slot: None,
                owner: None,
            },
        )
    }
}
