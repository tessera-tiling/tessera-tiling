// SPDX-License-Identifier: GPL-3.0-or-later
use crate::common::settle;
use crate::common::spin;
use std::rc::Rc;

use objc2::rc::Retained;
use objc2::{MainThreadMarker, Message};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSBox, NSButton, NSScrollView, NSSearchField, NSSwitch,
    NSTableView, NSTextField, NSView, NSWindow,
};

use tessera_i18n::Localizer;
use tessera_ui::{ChangeFailure, Design, PreferencesHost};
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::sections::section_header_description_id;
use tessera_ui::preferences::{OpenWindows, PreferencesChange, PreferencesModel};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::layout::TranslationTable;
use tessera_ui::toolkit::names::{Measure, Spacing};
use tessera_ui_macos::AppKitRuntimeAdapter;
use tessera_ui_tables::macos::AppKitTable;

fn head_gap() -> f64 {
    f64::from(AppKitTable.spacing(Spacing::Head))
}

fn model() -> PreferencesModel {
    let mut model = crate::common::mac_model(&Localizer::with_locale("en"));
    // The design the app binds on macOS (`wiring::drawn`): the shared block before any
    // binding would leave the rows the shared `--row-pad` (13/16) instead of the
    // platform's (10/12), six points too tall each.
    model.drawn = DrawnValues::for_design(Design::MacOs);
    // The system has not asked yet: the page shows its untitled access group.
    model.general.notification_access = tessera_ui::notification::NotificationAccess::NotDetermined;
    model
}

fn text_of(view: &NSView) -> Option<String> {
    view.downcast_ref::<NSTextField>()
        .map(|field| field.stringValue().to_string())
}

fn find(view: &NSView, matches: &dyn Fn(&NSView) -> bool) -> Option<Retained<NSView>> {
    crate::common::find_any(view, matches)
}

fn open(adapter: &AppKitRuntimeAdapter, section: SectionId) -> Retained<NSWindow> {
    let mtm = MainThreadMarker::new().expect("the test owns the main thread");
    let window = crate::common::present_invisibly(adapter, mtm, section);
    settle(&window);
    window
}

/// The box of the search field of the sidebar: the surface input is.
/// The pages hold search fields of their own (a filter over a list), so the box is the
/// one of the sidebar, above its table.
fn sidebar_search(content: &NSView) -> Retained<NSView> {
    let table = find(content, &|view| {
        view.downcast_ref::<NSTableView>().is_some() && !view.isHiddenOrHasHiddenAncestor()
    })
    .expect("the sidebar has a table");
    // The table is the document of the scroll view of the sidebar.
    let scroll = find(content, &|view| {
        view.downcast_ref::<NSScrollView>().is_some_and(|scroll| {
            scroll
                .documentView()
                .is_some_and(|document| std::ptr::eq(&*document, &*table))
        })
    })
    .expect("the table is the document of a scroll view");
    // SAFETY: a plain getter of a view of the window, on the main thread.
    let sidebar = unsafe { scroll.superview() }.expect("the scroll view sits in the sidebar");
    let field = find(&sidebar, &|view| {
        view.downcast_ref::<NSSearchField>().is_some() && !view.isHiddenOrHasHiddenAncestor()
    })
    .expect("the sidebar has a search field");
    // The field sits in the box that draws the surface, two levels up: the box keeps its
    // own view for the field.
    let mut up = field.clone();
    loop {
        // SAFETY: a plain getter of a view of the window, on the main thread.
        let parent = unsafe { up.superview() }.expect("the search field sits in a box");
        if parent.downcast_ref::<NSBox>().is_some() {
            return parent;
        }
        up = parent;
    }
}

/// The vertical distance from the bottom edge of `upper` to the top edge of `lower`, both
/// views of `page`, whichever way the page counts its y.
fn gap(page: &NSView, upper: &NSView, lower: &NSView) -> f64 {
    let in_page = |view: &NSView| page.convertRect_fromView(view.bounds(), Some(view));
    let (upper, lower) = (in_page(upper), in_page(lower));
    if page.isFlipped() {
        lower.origin.y - (upper.origin.y + upper.size.height)
    } else {
        upper.origin.y - (lower.origin.y + lower.size.height)
    }
}

/// The row of the body of `page` that holds `view`: the page holds one body, a column of
/// rows.
fn row_of(page: &NSView, view: &NSView) -> Retained<NSView> {
    let mut row = view.retain();
    // SAFETY: a plain getter of a view of the window, on the main thread.
    while let Some(up) = unsafe { row.superview() } {
        // SAFETY: as above.
        if unsafe { up.superview() }.is_some_and(|body_parent| std::ptr::eq(&*body_parent, page)) {
            return row;
        }
        row = up;
    }
    panic!("the view is not in the body of the page");
}

/// The row of the body after `row`.
fn next_row(row: &NSView) -> Retained<NSView> {
    // SAFETY: a plain getter of a view of the window, on the main thread.
    let body = unsafe { row.superview() }.expect("the row is in the body");
    body.subviews()
        .iter()
        .skip_while(|other| !std::ptr::eq(&**other, row))
        .nth(1)
        .expect("a row follows")
}
