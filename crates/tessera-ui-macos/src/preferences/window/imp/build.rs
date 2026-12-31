// SPDX-License-Identifier: GPL-3.0-or-later
//! Building the pages and the window's controls.

use super::*;
use std::ptr::NonNull;

use block2::RcBlock;
use objc2::MainThreadOnly;
use objc2::rc::Weak as ObjcWeak;
use objc2::runtime::{AnyObject, NSObjectProtocol, ProtocolObject};
use objc2_app_kit::NSViewFrameDidChangeNotification;
use objc2_foundation::{NSNotification, NSNotificationCenter};
use tessera_ui::toolkit::component::NodeKind;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::layout::{self, LayoutSpec, Size, TranslationTable};

mod header;
mod sidebar;
pub(in crate::preferences::window::imp) use header::*;
pub(in crate::preferences::window::imp) use sidebar::*;

/// What a page is mounted with: the pane it fills and the space around it.
pub(in crate::preferences::window) struct PageKit {
    pub content: Retained<NSView>,
    pub top: Anchor,
    /// The space at each side of the page column: the page margin, or the compact inset.
    pub margin: f64,
    /// The space above the first group of the page: the padding of `.page`.
    pub page_top: f64,
}

/// The page the window shows: its scroller, the document it scrolls and its realized view.
pub(in crate::preferences::window) struct Mounted {
    pub scroller: Retained<NSView>,
    pub view: PageView,
    _document: Retained<NSView>,
    /// Fits the page again each time its column changes width.
    fit: Option<Retained<ProtocolObject<dyn NSObjectProtocol>>>,
}

impl Drop for Mounted {
    fn drop(&mut self) {
        if let Some(fit) = self.fit.take() {
            // SAFETY: `fit` came from `addObserverForName:...` on the default center.
            unsafe {
                NSNotificationCenter::defaultCenter()
                    .removeObserver(AsRef::<AnyObject>::as_ref(&*fit));
            }
        }
    }
}

#[cfg(debug_assertions)]
thread_local! {
    static REFITS: std::cell::RefCell<Vec<(f64, f64)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Each change of width of a page column that had the page fitted again since the last call: the
/// width before and after, oldest first.
#[cfg(debug_assertions)]
pub fn take_page_refits_for_test() -> Vec<(f64, f64)> {
    REFITS.take()
}

/// Fits the mounted page again, after the layout pass, each time `column` changes width: a
/// table whose cells stop fitting side by side, or fit again, changes form.
fn follow_width(column: &NSView) -> Retained<ProtocolObject<dyn NSObjectProtocol>> {
    column.setPostsFrameChangedNotifications(true);
    let weak = ObjcWeak::from_retained(&column.retain());
    let fitted_at = Cell::new(column.frame().size.width);
    let block = RcBlock::new(move |_notification: NonNull<NSNotification>| {
        let Some(column) = weak.load() else { return };
        let width = column.frame().size.width;
        let before = fitted_at.replace(width);
        if !tessera_ui::preferences::PreferencesWindowPolicy::needs_refit(before, width) {
            return;
        }
        #[cfg(debug_assertions)]
        REFITS.with_borrow_mut(|refits| refits.push((before, width)));
        crate::platform::runloop::once_after(
            Duration::ZERO,
            Box::new(|| {
                PREFS.with_borrow(|prefs| {
                    let Some(prefs) = prefs else { return };
                    if let Some(mounted) = prefs.mounted.borrow_mut().as_mut() {
                        let _ = mounted.view.fit();
                    }
                });
            }),
        );
    });
    // SAFETY: `NSViewFrameDidChangeNotification` is an AppKit constant; the block is `'static`
    // and touches only the main-thread view it holds weakly, on the thread that posts.
    unsafe {
        NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
            Some(NSViewFrameDidChangeNotification),
            Some(AsRef::<AnyObject>::as_ref(column)),
            None,
            &block,
        )
    }
}

/// Mounts the realized `view` in the pane of `kit`: the column the shell declares for the page
/// (`max_width`, `centered`), as wide as the room inside the margins, never wider than the cap,
/// in the middle of the page, under a scroll area.
pub(super) fn mount(
    kit: &PageKit,
    mut view: PageView,
    section: SectionId,
    mtm: MainThreadMarker,
) -> Mounted {
    let PageKit {
        content,
        top,
        margin,
        page_top,
    } = kit;
    let page = page_view(mtm);
    let mut line_top = page.topAnchor();
    if let Some(column) = view.page_view() {
        page.addSubview(&column);
        column.setTranslatesAutoresizingMaskIntoConstraints(false);
        let room = column
            .widthAnchor()
            .constraintEqualToAnchor_constant(&page.widthAnchor(), -2.0 * margin);
        // The window's width takes priority over filling the available room: once the column
        // reaches its cap, the unused room stays at its sides rather than shrinking the window.
        let hold = crate::peers::give_way(tessera_ui::toolkit::layout::GiveWay::Never);
        room.setPriority(hold);
        let most =
            f64::from(AppKitTable.metric(tessera_ui::toolkit::names::Measure::PageColumnMaxWidth));
        let cap = column
            .widthAnchor()
            .constraintLessThanOrEqualToConstant(most);
        crate::preferences::widgets::scroll::hold_column_cap(&page, &cap, most);
        let middle = column
            .centerXAnchor()
            .constraintEqualToAnchor(&page.centerXAnchor());
        middle.setPriority(hold + 0.5);
        crate::preferences::widgets::activate(&[
            column
                .topAnchor()
                .constraintEqualToAnchor_constant(&line_top, 0.0),
            column
                .leadingAnchor()
                .constraintGreaterThanOrEqualToAnchor_constant(&page.leadingAnchor(), *margin),
            column
                .trailingAnchor()
                .constraintLessThanOrEqualToAnchor_constant(&page.trailingAnchor(), -*margin),
            cap.clone(),
            room,
            middle,
        ]);
        line_top = column.bottomAnchor();
    }
    // The last body gives the document its height; the scroll area does the rest.
    close_column(&page, &line_top, f64::from(view.foot()));
    let scroller = scrollable(&page, mtm, *page_top);
    pin_below(&scroller, content, top, 0.0);
    let fit = view.page_view().map(|column| follow_width(&column));
    // Pictures ask for a frame once they are in the window, and one can be shown from the next turn
    // of the run loop on: the page takes its width now, and before the floating bar measures it.
    content.layoutSubtreeIfNeeded();
    if tessera_ui::preferences::page_composition::floating_scroller(section) {
        view.float_over(&scroller);
    }
    Mounted {
        scroller,
        view,
        _document: page,
        fit,
    }
}

/// The permissions page: it reports an OS grant, not a preference section, and the shell lists
/// its row only while the grant is missing.
fn permission_scroller(
    kit: &PageKit,
    localizer: &Localizer,
    drawn: DrawnValues,
    mtm: MainThreadMarker,
) -> (Retained<NSView>, Retained<NSView>, PermissionPanel) {
    let (page, panel) =
        permission_page(mtm, localizer, drawn, request_access, open_system_settings);
    let scroller = scrollable(&page, mtm, kit.page_top);
    pin_below(&scroller, &kit.content, &kit.top, 0.0);
    scroller.setHidden(true);
    (scroller, page, panel)
}

/// The window that shows the detail view beside the sidebar, with the title bar strip.
#[allow(clippy::too_many_arguments)] // the window parts are distinct; a struct would only rename them
fn window_of(
    localizer: &Localizer,
    sidebar: &Sidebar,
    sidebar_width: f64,
    titles: &[String],
    selected: usize,
    root: &Retained<NSView>,
    strip: Option<&Retained<NSView>>,
    compact: bool,
    size: Size,
    mtm: MainThreadMarker,
    drawn: DrawnValues,
) -> Window {
    let detail = NSViewController::new(mtm);
    detail.setView(root);
    if compact {
        // Without the sidebar the page alone sizes the window: it would shrink to the
        // narrowest the rows go instead of keeping the work area's width.
        root.setTranslatesAutoresizingMaskIntoConstraints(false);
        crate::preferences::widgets::fix_width(root, f64::from(size.width));
    }
    let title = localizer.text("ui-preferences-title");
    let window = Window::split(
        mtm,
        compact,
        titles.get(selected).map_or(title.as_str(), String::as_str),
        (f64::from(size.width), f64::from(size.height)),
        f64::from(WindowSpec::PREFERENCES.fit_min_height(size)),
        (sidebar.controller(), sidebar_width),
        &detail,
        super::window_closed,
        drawn,
    );
    sidebar.fit_column(sidebar_width);
    // The search takes the focus only from ⌘K or a click.
    window.set_initial_focus(sidebar.table());
    if let Some(strip) = strip {
        window.add_titlebar_accessory(mtm, strip);
    }
    window
}

/// The views the window keeps alive besides its own: the root, the page documents and the
/// organization strip.
fn kept_views(
    root: Retained<NSView>,
    documents: Vec<Retained<NSView>>,
    strip: Option<Retained<NSView>>,
) -> Vec<Retained<NSView>> {
    let mut views = vec![root];
    views.extend(documents);
    views.extend(strip);
    views
}

#[allow(clippy::too_many_arguments)] // the window parts are distinct; a struct would only rename them
pub(super) fn build(
    listing: Listing,
    ctx: &controls::Context,
    localizer: &Localizer,
    model: &PreferencesModel,
    (selected, compact, permission): (usize, bool, &SystemPermission),
    mtm: MainThreadMarker,
    size: Size,
) -> Prefs {
    let positions = listing.positions();
    let root = NSView::new(mtm);
    let content = view(mtm);
    let mut anchors = Vec::new();
    frame_content(&root, &content);
    // A failed save shows as a band under the description of the page shown and as a floating
    // notice; the window has no footer.
    let toast = Toast::new(mtm, &root, ctx);
    let (strip, header_kept) = organization_header(
        ctx,
        localizer,
        model,
        (compact, permission.borrow().listed()),
        &mut anchors,
        mtm,
    );
    let section_picker = compact_picker(mtm, compact);
    let margin = if compact {
        f64::from(AppKitTable.metric(tessera_ui::toolkit::names::Measure::CompactInset))
    } else {
        f64::from(AppKitTable.spacing(tessera_ui::toolkit::names::Spacing::Page))
    };
    let (search, results, focus_search, search_index, search_state) =
        search_bar(ctx, localizer, model, mtm, &root);
    let (head_title, top, picker_label) = place_head(
        &content,
        localizer,
        mtm,
        section_picker.as_ref(),
        (ctx.snapshot_provider)().drawn.page_heading_weight,
        margin,
        model.drawn.sidebar_caption_percent,
    );
    let kit = PageKit {
        content: content.clone(),
        top,
        margin,
        page_top: if compact {
            AppKitTable.page_top_compact()
        } else {
            AppKitTable.page_top()
        },
    };
    let Listing { rows, sections } = listing;
    let mut heads: Vec<String> = sections.iter().map(|s| s.heading.clone()).collect();
    let mut titles: Vec<String> = sections.iter().map(|s| s.title.clone()).collect();
    let mut picker_titles: Vec<String> = sections.iter().map(|s| s.picker.clone()).collect();

    let permission_title = localizer.text(tessera_ui::preferences::pages::permission::GROUP_TITLE);
    heads.push(permission_title.clone());
    titles.push(permission_title.clone());
    picker_titles.push(permission_title);
    let (permission_scroller, permission_document, permission_panel) =
        permission_scroller(&kit, localizer, (ctx.snapshot_provider)().drawn, mtm);
    show_selected(
        section_picker.as_ref(),
        &head_title,
        &heads,
        &picker_titles,
        selected,
    );
    let (sidebar, sidebar_width) = sidebar_of(mtm, localizer, &search, rows, selected, model.drawn);
    let window = window_of(
        localizer,
        &sidebar,
        sidebar_width,
        &titles,
        selected,
        &root,
        strip.as_ref(),
        compact,
        size,
        mtm,
        model.drawn,
    );
    Prefs {
        window,
        kit,
        mounted: RefCell::new(None),
        shown: Cell::new(None),
        heads: RefCell::new(heads),
        titles: RefCell::new(titles),
        picker_titles: RefCell::new(picker_titles),
        head_title,
        sections: RefCell::new(positions),
        permission_page: permission_panel,
        permission_scroller,
        parts: Parts {
            anchors,
            _header: header_kept,
            _buttons: vec![focus_search],
        },
        sidebar,
        search,
        results,
        section_picker,
        picker_label,
        search_state,
        search_index,
        _views: kept_views(root, vec![permission_document], strip),
        permission: Rc::clone(permission),
        toast,
        compact,
    }
}
