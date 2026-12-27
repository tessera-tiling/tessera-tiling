// SPDX-License-Identifier: GPL-3.0-or-later
//! The source list of the preferences window: its rows, its data source and delegate, and
//! the sidebar that wraps it for the split view.

use std::cell::Cell;
use std::ptr::NonNull;
use std::rc::Rc;

use block2::RcBlock;
use objc2::rc::{Retained, Weak};
use objc2::runtime::ProtocolObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSAccessibility, NSAutoresizingMaskOptions, NSBox, NSBoxType, NSColor,
    NSControlTextEditingDelegate, NSFont, NSImageView, NSLayoutConstraintOrientation,
    NSLineBreakMode, NSResponder, NSScrollView, NSScroller, NSScrollerStyle, NSSplitViewController,
    NSTableCellView, NSTableColumn, NSTableRowView, NSTableView, NSTableViewDataSource,
    NSTableViewDelegate, NSTableViewStyle, NSTextField, NSView, NSViewController,
    NSVisualEffectMaterial, NSVisualEffectView,
};
use objc2_foundation::{
    NSIndexSet, NSInteger, NSNotification, NSNotificationCenter, NSObject, NSObjectProtocol,
    NSString,
};

use tessera_ui::toolkit::component::Level;
use tessera_ui::toolkit::layout::TranslationTable;
use tessera_ui::toolkit::names::{Color, Measure, Spacing};

use super::{activate, titlebar_height};
use tessera_ui::provider::Design;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_tables::macos::AppKitTable;

mod cell;
pub use cell::*;

/// The inset of a sidebar title and icon from the edge of its cell.
fn heading_indent() -> f64 {
    f64::from(AppKitTable.spacing(Spacing::HeadingIndent))
}

/// The inset of the sidebar header from the edges of the sidebar, and the gap under it.
fn panel_inset() -> f64 {
    f64::from(AppKitTable.spacing(Spacing::PanelInset))
}

/// One row of the sidebar list: a group header, a page, or the line before the untitled last
/// group.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SidebarRow {
    Group(String),
    Separator,
    Page {
        title: String,
        symbol: &'static str,
        page: usize,
        /// The shared badge the row carries, if any: its text and its level.
        badge: Option<(String, Level)>,
        /// The shared accessible name of the row, if any.
        accessible: Option<String>,
    },
}

define_class!(
    // SAFETY: `NSTableRowView` supports subclassing; the class stores only colour roles.
    #[unsafe(super(NSTableRowView, NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "TesseraAccentRowView"]
    #[ivars = Option<[Color; 2]>]
    pub struct AccentRowView;

    impl AccentRowView {
        #[unsafe(method(layout))]
        fn layout(&self) {
            // SAFETY: `layout` takes and returns nothing.
            let () = unsafe { msg_send![super(self), layout] };
            self.tint();
            self.update_badge_outline();
        }

        #[unsafe(method(setSelected:))]
        fn set_selected(&self, selected: bool) {
            // SAFETY: `setSelected:` takes a flag and returns nothing.
            let () = unsafe { msg_send![super(self), setSelected: selected] };
            self.update_badge_outline();
        }

        #[unsafe(method(setEmphasized:))]
        fn set_emphasized(&self, emphasized: bool) {
            // SAFETY: `setEmphasized:` takes a flag and returns nothing.
            let () = unsafe { msg_send![super(self), setEmphasized: emphasized] };
            self.tint();
            self.update_badge_outline();
        }

        #[unsafe(method(viewDidChangeEffectiveAppearance))]
        fn appearance_changed(&self) {
            // SAFETY: `viewDidChangeEffectiveAppearance` takes and returns nothing.
            let () = unsafe { msg_send![super(self), viewDidChangeEffectiveAppearance] };
            self.tint();
        }
    }
);

impl AccentRowView {
    /// Fills the selection with the user accent while one is in force. The source list selects
    /// through a material view in the system accent, which takes no colour; a view inside it,
    /// clipped to its rounded shape, carries the accent. A window that is not key keeps the
    /// system's grey.
    fn tint(&self) {
        let Some(selection) = self.subviews().iter().find_map(|view| {
            view.downcast::<NSVisualEffectView>()
                .ok()
                .filter(|view| view.material() == NSVisualEffectMaterial::Selection)
        }) else {
            return;
        };
        let accent = crate::peers::user_accent_color().filter(|_| self.isEmphasized());
        let fill = selection.subviews().firstObject();
        let fill = match (fill, &accent) {
            (Some(fill), _) => fill,
            (None, None) => return,
            (None, Some(_)) => {
                let fill = NSView::initWithFrame(NSView::alloc(self.mtm()), selection.bounds());
                fill.setAutoresizingMask(
                    NSAutoresizingMaskOptions::ViewWidthSizable
                        | NSAutoresizingMaskOptions::ViewHeightSizable,
                );
                fill.setWantsLayer(true);
                selection.addSubview(&fill);
                fill
            }
        };
        fill.setHidden(accent.is_none());
        if let (Some(accent), Some(layer)) = (accent, fill.layer()) {
            layer.setBackgroundColor(Some(&accent.CGColor()));
        }
    }

    fn update_badge_outline(&self) {
        if let Some(roles) = self.ivars() {
            cell::outline_selected(self, roles[usize::from(self.isEmphasized())]);
        }
    }

    /// The row view of a sidebar row: the delegate hands it to the table for every row.
    pub(crate) fn new(mtm: MainThreadMarker, outline_ink: Option<[Color; 2]>) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(outline_ink);
        // SAFETY: `NSView`'s `init` is valid for a freshly allocated subclass instance.
        unsafe { msg_send![super(this), init] }
    }

    /// Fills the selection of every row `table` shows again, in the accent in force now.
    pub fn repaint(table: &NSTableView) {
        for row in 0..table.numberOfRows() {
            if let Some(view) = table
                .rowViewAtRow_makeIfNecessary(row, false)
                .and_then(|view| view.downcast::<Self>().ok())
            {
                view.tint();
            }
        }
    }
}

pub struct SidebarIvars {
    rows: std::cell::RefCell<Vec<SidebarRow>>,
    on_select: Box<dyn Fn(usize)>,
    reloading: std::cell::Cell<bool>,
    drawn: DrawnValues,
}

define_class!(
    // SAFETY: `NSObject` has no subclassing requirements; the class adds only an ivar and
    // no `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "TesseraPrefsSidebarSource"]
    #[ivars = SidebarIvars]
    pub struct SidebarSource;

    // SAFETY: `NSObjectProtocol` has no extra requirements.
    unsafe impl NSObjectProtocol for SidebarSource {}

    // SAFETY: the data source method below matches its protocol signature.
    unsafe impl NSTableViewDataSource for SidebarSource {
        #[unsafe(method(numberOfRowsInTableView:))]
        fn number_of_rows(&self, _table: &NSTableView) -> NSInteger {
            NSInteger::try_from(self.ivars().rows.borrow().len()).unwrap_or(NSInteger::MAX)
        }
    }

    // SAFETY: `NSControlTextEditingDelegate` only has optional methods.
    unsafe impl NSControlTextEditingDelegate for SidebarSource {}

    // SAFETY: the delegate methods below match their protocol signatures.
    unsafe impl NSTableViewDelegate for SidebarSource {
        #[unsafe(method(tableView:viewForTableColumn:row:))]
        fn view_for_row(
            &self,
            table: &NSTableView,
            _column: Option<&NSTableColumn>,
            row: NSInteger,
        ) -> *mut NSView {
            let mtm = self.mtm();
            let rows = self.ivars().rows.borrow();
            let Some(row) = usize::try_from(row).ok().and_then(|row| rows.get(row)) else {
                return std::ptr::null_mut();
            };
            let cell = match row {
                SidebarRow::Group(title) => sidebar_cell(mtm, title, None, None, None),
                SidebarRow::Separator => separator_cell(mtm, table.intercellSpacing().height),
                SidebarRow::Page {
                    title,
                    symbol,
                    badge,
                    accessible,
                    ..
                } => sidebar_cell(
                    mtm,
                    title,
                    Some(symbol),
                    badge
                        .as_ref()
                        .map(|(text, level)| (text.as_str(), *level, &self.ivars().drawn)),
                    accessible.as_deref(),
                ),
            };
            // The caller owns nothing: hand the view over autoreleased.
            Retained::autorelease_return(Retained::into_super(cell))
        }

        // A header is not an AppKit group row: a source list draws a group row without the row
        // inset and in its own fainter ink, while caption lines up with the
        // icons in the muted ink the cell sets. It is never selected, nor is the separator.
        #[unsafe(method(tableView:rowViewForRow:))]
        fn row_view_for_row(&self, _table: &NSTableView, _row: NSInteger) -> *mut NSTableRowView {
            let drawn = &self.ivars().drawn;
            let outline_ink = [false, true].map(|emphasized| drawn.badge_outline_ink(emphasized));
            Retained::autorelease_return(Retained::into_super(AccentRowView::new(
                self.mtm(),
                Some(outline_ink),
            )))
        }

        #[unsafe(method(tableView:shouldSelectRow:))]
        fn should_select_row(&self, _table: &NSTableView, row: NSInteger) -> bool {
            !self.group_at(row)
        }

        #[unsafe(method(tableViewSelectionDidChange:))]
        fn selection_changed(&self, notification: &NSNotification) {
            if self.ivars().reloading.get() {
                return;
            }
            let Some(table) = notification
                .object()
                .and_then(|object| object.downcast::<NSTableView>().ok())
            else {
                return;
            };
            let page = usize::try_from(table.selectedRow()).ok().and_then(|row| {
                match self.ivars().rows.borrow().get(row) {
                    Some(SidebarRow::Page { page, .. }) => Some(*page),
                    _ => None,
                }
            });
            if let Some(page) = page {
                (self.ivars().on_select)(page);
            }
        }
    }
);

impl SidebarSource {
    fn group_at(&self, row: NSInteger) -> bool {
        usize::try_from(row)
            .ok()
            .and_then(|row| {
                self.ivars()
                    .rows
                    .borrow()
                    .get(row)
                    .map(|row| matches!(row, SidebarRow::Group(_) | SidebarRow::Separator))
            })
            .unwrap_or(false)
    }
}

/// The system source list of the preferences window: an `NSTableView` in the sidebar style
/// with group rows, symbols and names, under a `header` (the search). The sidebar split item
/// gives it the system material.
pub struct Sidebar {
    controller: Retained<NSViewController>,
    table: Retained<NSTableView>,
    scroll: Retained<NSScrollView>,
    /// The table keeps its data source and delegate weakly.
    _source: Retained<SidebarSource>,
    /// Row of each page, by page index.
    row_of_page: std::cell::RefCell<Vec<usize>>,
    /// The column width the rows need, before any scroller.
    column: Rc<Cell<f64>>,
    /// Watches the system's scroller style (a mouse is attached or removed).
    observer: Retained<ProtocolObject<dyn NSObjectProtocol>>,
}

/// Gives the sidebar item of `controller` the width `base` plus the scroller the list shows
/// when the rows exceed the window: a legacy scroller takes its width from the column and
/// wraps the longest name, which the column is sized to hold on one line.
fn fit_item(
    controller: &NSViewController,
    scroll: &NSScrollView,
    base: f64,
    mtm: MainThreadMarker,
) {
    let scroller = if scroll.scrollerStyle() == NSScrollerStyle::Legacy {
        NSScroller::scrollerWidthForControlSize_scrollerStyle(
            objc2_app_kit::NSControlSize::Regular,
            NSScrollerStyle::Legacy,
            mtm,
        )
    } else {
        0.0
    };
    let Some(split) = controller
        .parentViewController()
        .and_then(|parent| parent.downcast::<NSSplitViewController>().ok())
    else {
        return;
    };
    if let Some(item) = split.splitViewItemForViewController(controller) {
        item.setMinimumThickness(base + scroller);
        item.setMaximumThickness(base + scroller);
    }
}

impl Drop for Sidebar {
    fn drop(&mut self) {
        // SAFETY: `observer` came from `addObserverForName:...` on the default center.
        unsafe {
            NSNotificationCenter::defaultCenter()
                .removeObserver(AsRef::<objc2::runtime::AnyObject>::as_ref(&*self.observer));
        }
    }
}

impl Sidebar {
    /// `on_select(page)` runs when the user picks a page; `selected` is shown at start.
    pub fn new(
        mtm: MainThreadMarker,
        label: &str,
        header: Option<&NSView>,
        rows: Vec<SidebarRow>,
        selected: usize,
        drawn: DrawnValues,
        on_select: impl Fn(usize) + 'static,
    ) -> Self {
        let row_of_page = rows_of_pages(&rows);
        let source: Retained<SidebarSource> = {
            let this = SidebarSource::alloc(mtm).set_ivars(SidebarIvars {
                rows: std::cell::RefCell::new(rows),
                on_select: Box::new(on_select),
                reloading: std::cell::Cell::new(false),
                drawn,
            });
            // SAFETY: `NSObject`'s `init` is valid for a freshly allocated subclass instance.
            unsafe { msg_send![super(this), init] }
        };
        let table = NSTableView::new(mtm);
        // The row is as tall as its cell asks.
        table.setUsesAutomaticRowHeights(true);
        table.setStyle(NSTableViewStyle::SourceList);
        table.setHeaderView(None);
        table.setAccessibilityLabel(Some(&NSString::from_str(label)));
        table.setAllowsEmptySelection(false);
        let column = NSTableColumn::initWithIdentifier(
            NSTableColumn::alloc(mtm),
            &NSString::from_str("page"),
        );
        table.addTableColumn(&column);
        // SAFETY: `source` implements both protocols; the `Sidebar` keeps it alive as long
        // as the table, which holds it weakly.
        unsafe {
            table.setDataSource(Some(ProtocolObject::from_ref(&*source)));
            table.setDelegate(Some(ProtocolObject::from_ref(&*source)));
        }
        let scroll = NSScrollView::new(mtm);
        scroll.setDocumentView(Some(&table));
        scroll.setHasVerticalScroller(true);
        // As Finder's sidebar: no scroller while the rows fit, so it never narrows the column.
        scroll.setAutohidesScrollers(true);
        scroll.setDrawsBackground(false);
        let side = NSView::new(mtm);
        side.addSubview(&scroll);
        scroll.setTranslatesAutoresizingMaskIntoConstraints(false);
        let top = if let Some(header) = header {
            side.addSubview(header);
            header.setTranslatesAutoresizingMaskIntoConstraints(false);
            activate(&[
                // Sidebar keeps its search 10 pt under the title bar: the
                // padding of the sidebar (8) and the margin of the search box (2).
                header.topAnchor().constraintEqualToAnchor_constant(
                    &side.topAnchor(),
                    titlebar_height() + f64::from(AppKitTable.spacing(Spacing::PanelInset)),
                ),
                header
                    .leadingAnchor()
                    .constraintEqualToAnchor_constant(&side.leadingAnchor(), panel_inset()),
                header
                    .trailingAnchor()
                    .constraintEqualToAnchor_constant(&side.trailingAnchor(), -panel_inset()),
            ]);
            scroll
                .topAnchor()
                .constraintEqualToAnchor_constant(&header.bottomAnchor(), panel_inset())
        } else {
            scroll
                .topAnchor()
                .constraintEqualToAnchor(&side.topAnchor())
        };
        activate(&[
            top,
            scroll
                .bottomAnchor()
                .constraintEqualToAnchor(&side.bottomAnchor()),
            scroll
                .leadingAnchor()
                .constraintEqualToAnchor(&side.leadingAnchor()),
            scroll
                .trailingAnchor()
                .constraintEqualToAnchor(&side.trailingAnchor()),
        ]);
        let controller = NSViewController::new(mtm);
        controller.setView(&side);
        let column = Rc::new(Cell::new(0.0));
        let observer = {
            let (controller, scroll, column) = (
                Weak::from_retained(&controller),
                Weak::from_retained(&scroll),
                Rc::clone(&column),
            );
            let block = RcBlock::new(move |_: NonNull<NSNotification>| {
                if let (Some(controller), Some(scroll)) = (controller.load(), scroll.load()) {
                    fit_item(&controller, &scroll, column.get(), mtm);
                }
            });
            // SAFETY: the block is `'static`, touches only main-thread objects held weakly,
            // and runs on the thread that posts (the main one).
            unsafe {
                NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
                    Some(objc2_app_kit::NSPreferredScrollerStyleDidChangeNotification),
                    None,
                    None,
                    &block,
                )
            }
        };
        let this = Self {
            controller,
            table,
            scroll,
            _source: source,
            column,
            observer,
            row_of_page: std::cell::RefCell::new(row_of_page),
        };
        this.select_page(selected);
        this
    }

    /// Sets the column to `base` wide, the width its rows need, and keeps the room of the
    /// scroller the system draws beside them.
    pub fn fit_column(&self, base: f64) {
        self.column.set(base);
        fit_item(
            &self.controller,
            &self.scroll,
            base,
            MainThreadMarker::from(&*self.controller),
        );
    }
    /// The page of each row that opens one, top to bottom.
    pub fn pages(&self) -> Vec<usize> {
        self._source
            .ivars()
            .rows
            .borrow()
            .iter()
            .filter_map(|row| match row {
                SidebarRow::Page { page, .. } => Some(*page),
                SidebarRow::Group(_) | SidebarRow::Separator => None,
            })
            .collect()
    }
    /// Whether the list already shows `rows`: a live refresh skips the reload then.
    pub fn shows_rows(&self, rows: &[SidebarRow]) -> bool {
        *self._source.ivars().rows.borrow() == *rows
    }

    /// Fills the selected row again in the accent in force now.
    pub fn repaint_selection(&self) {
        AccentRowView::repaint(&self.table);
    }

    /// The controller to give the sidebar split item.
    pub fn controller(&self) -> &NSViewController {
        &self.controller
    }

    /// The list of pages: the view the window starts with the keyboard focus on.
    pub fn table(&self) -> &NSView {
        &self.table
    }

    /// The table row that shows `page`.
    pub fn row_of(&self, page: usize) -> Option<usize> {
        self.row_of_page.borrow().get(page).copied()
    }

    /// Highlights the row of `page`.
    pub fn select_page(&self, page: usize) {
        if let Some(row) = self.row_of_page.borrow().get(page) {
            self.table
                .selectRowIndexes_byExtendingSelection(&NSIndexSet::indexSetWithIndex(*row), false);
        }
    }

    /// Select the shown page in the new listing without reporting a user pick.
    pub fn speak(&self, label: &str, rows: Vec<SidebarRow>, shown: usize) {
        self._source.ivars().reloading.set(true);
        self.table
            .setAccessibilityLabel(Some(&NSString::from_str(label)));
        *self.row_of_page.borrow_mut() = rows_of_pages(&rows);
        *self._source.ivars().rows.borrow_mut() = rows;
        self.table.reloadData();
        self.select_page(shown);
        self._source.ivars().reloading.set(false);
    }
}

/// The row of each page, by page index.
fn rows_of_pages(rows: &[SidebarRow]) -> Vec<usize> {
    let mut row_of_page = Vec::new();
    for (position, row) in rows.iter().enumerate() {
        if let SidebarRow::Page { page, .. } = row {
            if row_of_page.len() <= *page {
                row_of_page.resize(page + 1, 0);
            }
            row_of_page[*page] = position;
        }
    }
    row_of_page
}
