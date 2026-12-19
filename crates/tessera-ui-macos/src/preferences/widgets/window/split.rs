// SPDX-License-Identifier: GPL-3.0-or-later
//! The split view of a window: the sidebar and the detail column it holds.

use super::*;

impl Window {
    /// A window of content size `size` on the system sidebar chrome: an
    /// `NSSplitViewController` (the OS draws the sidebar material, Liquid Glass on macOS 26)
    /// with `sidebar` (at least `sidebar_width` wide) and `detail`, under a unified toolbar
    /// and a full-size content view. The width `size.0` is fixed; the height starts at
    /// `size.1` and the user may shrink it down to `min_height`.
    #[allow(clippy::too_many_arguments)] // the window parts are distinct; a struct would only rename them
    pub fn split(
        mtm: MainThreadMarker,
        collapsed: bool,
        title: &str,
        size: (f64, f64),
        min_height: f64,
        sidebar: (&NSViewController, f64),
        detail: &NSViewController,
        on_close: impl Fn() + 'static,
        drawn: DrawnValues,
    ) -> Self {
        // How firmly the window holds the width the core declares and the sidebar its share
        // of it: above every priority the page content holds its widths at, so the content
        // wraps or truncates instead.
        let hold = crate::peers::give_way(tessera_ui::toolkit::layout::GiveWay::Never);
        let split = NSSplitViewController::new(mtm);
        let side = NSSplitViewItem::sidebarWithViewController(sidebar.0);
        side.setMinimumThickness(sidebar.1);
        // The column is as wide as the core says for this locale's names, and never dragged.
        side.setMaximumThickness(sidebar.1);
        // The page content holds its widths up to 750: with the default 260 of a sidebar item,
        // a tall page narrowed the page and the sidebar took the rest up to its maximum.
        side.setHoldingPriority(hold);
        // The width is fixed and nothing in the window toggles the sidebar: a window snapped to
        // a taller frame (double click on its edge) would otherwise end its live resize by
        // collapsing the sidebar item.
        side.setCanCollapse(false);
        // The compact form has no sidebar item at all: collapsing one shrinks the window by it.
        if !collapsed {
            split.addSplitViewItem(&side);
        }
        let content = NSSplitViewItem::splitViewItemWithViewController(detail);
        content.setTitlebarSeparatorStyle(NSTitlebarSeparatorStyle::None);
        split.addSplitViewItem(&content);
        let style = NSWindowStyleMask::Titled
            | NSWindowStyleMask::Closable
            | NSWindowStyleMask::Miniaturizable
            | NSWindowStyleMask::Resizable
            | NSWindowStyleMask::FullSizeContentView;
        let locked = !tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.maximizable();
        let this = Self::make(mtm, title, size, min_height, style, locked, on_close);
        // The window keeps the controller alive.
        this.window.setContentViewController(Some(&split));
        // The controller sized the window to its view; the content size is ours to choose.
        this.window.setContentSize(CGSize::new(size.0, size.1));
        this.window
            .setContentMinSize(CGSize::new(size.0, min_height));
        this.window.setContentMaxSize(CGSize::new(size.0, f64::MAX));
        // The content must not pick the width: with content-size constraints above the priority
        // that keeps a window as it is, a layout pass resized the window to whatever the page
        // and the locale asked for (775 to 985 pt), through the declared limits.
        // NSSplitViewController ties the split view to its own view at 749 only, below the 750
        // the page content holds its widths at, so a tall page also moved the columns off the
        // window edges: the split holds the window edges as firmly as the width.
        let view = split.view();
        let columns = split.splitView();
        let held = [
            view.widthAnchor().constraintEqualToConstant(size.0),
            columns
                .leadingAnchor()
                .constraintEqualToAnchor(&view.leadingAnchor()),
            columns
                .trailingAnchor()
                .constraintEqualToAnchor(&view.trailingAnchor()),
        ];
        // The page content holds its widths at `Required - 1` (a row's least width, a wrapped
        // label): the window holds its own half a step above, or the many content constraints
        // of the same priority outweigh the one that fixes the width.
        for constraint in &held {
            constraint.setPriority(hold + 0.5);
        }
        activate(&held);
        let toolbar = NSToolbar::initWithIdentifier(
            NSToolbar::alloc(mtm),
            &NSString::from_str("app.tesseratiling.prefs.toolbar"),
        );
        // The compact toolbar is the shortest the system draws (40 pt); title
        // bar is `titlebar_height`, which the content and the sidebar reserve themselves. No
        // separator and the page color behind it: the bar reads as part of the content.
        this.window.setToolbar(Some(&toolbar));
        this.window
            .setToolbarStyle(NSWindowToolbarStyle::UnifiedCompact);
        this.window.setTitlebarAppearsTransparent(true);
        this.window
            .setTitlebarSeparatorStyle(NSTitlebarSeparatorStyle::None);
        this.window.setBackgroundColor(Some(&page_color(&drawn)));
        this.window.center();
        this
    }
}
