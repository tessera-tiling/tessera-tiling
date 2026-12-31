// SPDX-License-Identifier: Elastic-2.0
//! The Pro pages in the real window of AppKit, which is never ordered in.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use objc2::rc::Retained;
use objc2::{AllocAnyThread as _, MainThreadMarker};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization as _, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
    NSApplication, NSApplicationActivationPolicy, NSBitmapImageRep, NSDeviceRGBColorSpace,
    NSImageView, NSTableCellView, NSTableView, NSView, NSWindow,
};
use tessera_core::mcp::activity::{Action, ActionResult};
use tessera_i18n::Localizer;
use tessera_pro_preview::for_capture_page;
use tessera_settings::McpMode;
use tessera_ui::Design;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::window_controller::WindowInput;
use tessera_ui::preferences::{McpListenerState, ModifierNames, PreferencesModel};
use tessera_ui::toolkit::component::Tree;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::layout::TranslationTable as _;
use tessera_ui::toolkit::names::Measure;
use tessera_ui_macos::{MacHarness, shell_for_test};
use tessera_ui_tables::macos::AppKitTable;
use tessera_ui_test_support::conformance::assert_only_selected;

use crate::cut_text::{lay_out, open_offscreen, sweep};

const WIDE: u32 = 1120;

fn section(slug: &str) -> SectionId {
    SectionId::from_id(slug).unwrap_or_else(|| panic!("{slug} is not registered"))
}

/// The licensed session of the preview; Activate shows the free one.
fn model(locale: &'static str, page: SectionId) -> PreferencesModel {
    let mut model = PreferencesModel::new(&Localizer::with_locale(locale));
    model.drawn = DrawnValues::for_design(Design::MacOs);
    model.general.terms.modifier_names = ModifierNames::Glyphs;
    (for_capture_page(page.id()).reference)(&mut model);
    model
}

/// Red when a text of a Pro page, or of the open licence fold of About, is cut in a language.
pub fn every_language_fits() {
    let extension = for_capture_page("sync");
    let pages = [
        "pro",
        "sync",
        "agents",
        "window-sessions",
        "profiles",
        "about",
    ]
    .map(section);
    let wrong = sweep(&extension.sections, &pages, model, |page, _, _| {
        let name = tessera_pro::PROGRAM_LICENSE.name;
        let shown = shell_for_test()
            .and_then(|shell| shell.page_tree())
            .is_some_and(|tree| texts(&tree, "en").iter().any(|text| text.contains(name)));
        if page == SectionId::About && !shown {
            return vec![format!("the open fold does not name {name:?}")];
        }
        Vec::new()
    });
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

fn texts(tree: &Tree, locale: &str) -> Vec<String> {
    let words = Localizer::with_locale(locale);
    tree.nodes()
        .filter_map(|node| node.text.as_ref())
        .map(|text| text.resolve(&words))
        .collect()
}

/// The pixels of `view` at `scale`, painted without a window server.
fn painted(view: &NSView, scale: isize) -> Retained<NSBitmapImageRep> {
    let bounds = view.bounds();
    #[allow(clippy::cast_possible_truncation)]
    let [wide, high] = [bounds.size.width, bounds.size.height].map(|side| side as isize * scale);
    // SAFETY: AppKit allocates the planes; the colour space name is an AppKit constant.
    let bitmap = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(), std::ptr::null_mut(), wide, high, 8, 4, true, false,
            NSDeviceRGBColorSpace, 0, 0,
        )
    }
    .expect("a bitmap for the icon");
    bitmap.setSize(bounds.size);
    view.cacheDisplayInRect_toBitmapImageRep(bounds, &bitmap);
    bitmap
}

/// The width, the height and the number of the pixels with ink.
fn ink(bitmap: &NSBitmapImageRep) -> [f64; 3] {
    let inked: Vec<(isize, isize)> = (0..bitmap.pixelsHigh())
        .flat_map(|y| (0..bitmap.pixelsWide()).map(move |x| (x, y)))
        .filter(|(x, y)| {
            bitmap
                .colorAtX_y(*x, *y)
                .is_some_and(|pixel| pixel.alphaComponent() > 0.5)
        })
        .collect();
    let extent = |places: Vec<isize>| {
        let (first, last) = (places.iter().min(), places.iter().max());
        first.zip(last).map_or(0, |(first, last)| last + 1 - first) as f64
    };
    [
        extent(inked.iter().map(|(x, _)| *x).collect()),
        extent(inked.iter().map(|(_, y)| *y).collect()),
        inked.len() as f64,
    ]
}

/// Red when the open page is not the one selected row, when its icon does not have the size of
/// the table, or when the icon at 200 % is not the one of 100 % with twice the pixels a side.
pub fn one_selected_row_with_its_icon() {
    // SAFETY: these are AppKit's named system appearances.
    let themes = unsafe { [NSAppearanceNameAqua, NSAppearanceNameDarkAqua] };
    for slug in ["agents", "pro"] {
        let extension = for_capture_page(slug);
        let page = section(slug);
        let (harness, window) = open_offscreen(
            Rc::new(move || model("en", page)),
            &extension.sections,
            WIDE,
            page,
        );
        for theme in themes {
            window.setAppearance(NSAppearance::appearanceNamed(theme).as_deref());
            lay_out(&window);
            check_row(&harness, page, &format!("{slug}, {theme}"));
        }
    }
}

fn check_row(harness: &MacHarness, page: SectionId, case: &str) {
    let table = harness
        .sidebar_table()
        .and_then(|table| table.downcast::<NSTableView>().ok())
        .expect("the list of pages");
    let row = |section| {
        harness
            .sidebar_row(section)
            .and_then(|row| isize::try_from(row).ok())
            .unwrap_or_else(|| panic!("{case}: {section:?} has no row"))
    };
    assert_only_selected(
        page,
        harness
            .sidebar_order()
            .into_iter()
            .map(|section| (section, table.isRowSelected(row(section)))),
    );
    assert_eq!(table.numberOfSelectedRows(), 1, "{case}: selected rows");

    let cell = table
        .viewAtColumn_row_makeIfNecessary(0, row(page), true)
        .and_then(|cell| cell.downcast::<NSTableCellView>().ok())
        .expect("the cell of the page");
    cell.layoutSubtreeIfNeeded();
    // SAFETY: the image view belongs to the live cell, on the main thread.
    let icon: Retained<NSImageView> = unsafe { cell.imageView() }.expect("the icon of the page");
    let side = f64::from(AppKitTable.metric(Measure::NavIconSize));
    let size = icon.frame().size;
    assert!(
        (size.width - side).abs() <= 0.5 && (size.height - side).abs() <= 0.5,
        "{case}: the icon is {size:?}, not {side} pt a side"
    );
    let [one, two] = [1, 2].map(|scale| ink(&painted(&icon, scale)));
    assert!(
        one[0].max(one[1]) >= side / 2.0,
        "{case}: the icon is not painted: {one:?}"
    );
    for at in [0, 1] {
        assert!(
            (two[at] - 2.0 * one[at]).abs() <= 2.0,
            "{case}: {one:?} at 100 % and {two:?} at 200 %"
        );
    }
    // An edge pixel counts whole at one scale and in part at the other.
    let share = two[2] / (4.0 * one[2]);
    assert!(
        (0.75..=1.25).contains(&share),
        "{case}: the icon has another shape at 200 %: {one:?}, {two:?}"
    );
}

fn page_tree() -> Tree {
    shell_for_test()
        .and_then(|shell| shell.page_tree())
        .expect("the open page")
}

fn has_focus(window: &NSWindow, view: &NSView) -> bool {
    window
        .firstResponder()
        .and_then(|responder| responder.downcast::<NSView>().ok())
        .is_some_and(|focused| std::ptr::eq::<NSView>(&*focused, view))
}

/// Red when an action of an agent, which refreshes the open page, moves the focus away from the
/// control that has it or puts another control in its place.
pub fn a_refresh_keeps_the_focus() {
    let extension = for_capture_page("agents");
    let page = section("agents");
    let mut start = model("en", page);
    start.general.mcp_enabled = true;
    start.general.mcp_mode = McpMode::ReadOnly;
    start.general.mcp_listener = McpListenerState::Running;
    let session = Rc::new(RefCell::new(start));
    let read = Rc::clone(&session);
    let (harness, window) = open_offscreen(
        Rc::new(move || read.borrow().clone()),
        &extension.sections,
        WIDE,
        page,
    );
    let title = page_tree()
        .nodes()
        .find(|node| node.id.key("row") == Some("windows") && node.id.name() == Some("title"))
        .map(|node| node.id.clone())
        .expect("the subject of the windows");
    harness.post(WindowInput::Edit(title, Edit::Press));
    lay_out(&window);

    let tool = page_tree()
        .nodes()
        .find(|node| node.id.key("tool").is_some())
        .map(|node| node.id.clone())
        .expect("the open subject has controls");
    let view = |when: &str| {
        shell_for_test()
            .and_then(|shell| shell.page_view(&tool))
            .unwrap_or_else(|| panic!("{when}: {tool} has no view"))
    };
    let control = view("before");
    assert!(
        window.makeFirstResponder(Some(&control)) && has_focus(&window, &control),
        "{tool} does not take the focus"
    );
    let named = || {
        texts(&page_tree(), "en")
            .iter()
            .any(|text| text.contains("Client"))
    };
    assert!(!named(), "the page names an agent before its first action");

    session
        .borrow_mut()
        .general
        .agent_activity
        .actions
        .push(Action {
            number: 7,
            agent: "Client".to_owned(),
            permission: "list_windows",
            result: ActionResult::Refused,
            at: Instant::now(),
        });
    harness.post(WindowInput::ModelChanged);
    lay_out(&window);
    assert!(named(), "the page did not show the action");
    assert!(
        std::ptr::eq::<NSView>(&*view("after"), &*control),
        "the refresh built {tool} again"
    );
    assert!(
        has_focus(&window, &control),
        "the refresh moved the focus to {:?}",
        window.firstResponder()
    );
}

/// Gives each case the application it draws in.
pub fn in_background(case: fn()) {
    let mtm = MainThreadMarker::new().expect("runner must own the main thread");
    NSApplication::sharedApplication(mtm)
        .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    case();
}
