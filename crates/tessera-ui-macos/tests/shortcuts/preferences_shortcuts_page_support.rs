// SPDX-License-Identifier: GPL-3.0-or-later
use crate::common::run_case;
use crate::common::spin;
use crate::common::walk;
#[allow(unused_imports)]
use std::cell::{Cell, RefCell};
use std::rc::Rc;

#[allow(unused_imports)]
use block2::StackBlock;

use objc2::rc::Retained;
use objc2::{MainThreadMarker, Message, msg_send};
#[allow(unused_imports)]
use objc2_app_kit::{
    NSAccessibility, NSAppearance, NSAppearanceNameDarkAqua, NSApplication,
    NSApplicationActivationPolicy, NSApplicationDidResignActiveNotification, NSBitmapImageRep,
    NSButton, NSColor, NSColorSpace, NSEvent, NSEventModifierFlags, NSEventType, NSPopUpButton,
    NSSearchField, NSSearchFieldCell, NSSegmentedControl, NSStackView, NSTextField, NSView,
    NSWindow,
};
#[allow(unused_imports)]
use objc2_foundation::{NSNotification, NSNotificationCenter, NSPoint, NSString};
use tessera_i18n::Localizer;
use tessera_settings::Settings;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::pages::shortcuts::{page};
use tessera_ui::view_model::{ShortcutsState};
use tessera_ui::preferences::sections::describe_command_shortcuts;
use tessera_ui::preferences::{
    OpenWindows, PreferencesChange, PreferencesModel, ShortcutCollisionRow,
};
use tessera_ui::toolkit::component::{NodeKind, Tree};
#[allow(unused_imports)]
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
#[allow(unused_imports)]
use tessera_ui::toolkit::layout::TranslationTable;
#[allow(unused_imports)]
use tessera_ui::toolkit::names::Measure;
#[allow(unused_imports)]
use tessera_ui::{ActionBus, AppLifecycle, Design, PreferencesHost};
use tessera_ui_macos::AppKitRuntimeAdapter;
#[allow(unused_imports)]
use tessera_ui_tables::macos::AppKitTable;

/// The first view under `root`, shown or not, that `keep` picks.
fn find(root: &NSView, keep: &dyn Fn(&NSView) -> bool) -> Option<Retained<NSView>> {
    let mut found = None;
    walk(root, &mut |view| {
        if found.is_none() && keep(view) {
            found = Some(view.retain());
        }
    });
    found
}
fn class_is(view: &NSView, name: &[u8]) -> bool {
    view.class().name().to_bytes() == name
}

fn superview(view: &NSView) -> Option<Retained<NSView>> {
    // SAFETY: a plain getter of a view of the window, on the main thread.
    unsafe { view.superview() }
}

fn default_model() -> PreferencesModel {
    crate::common::mac_model(&Localizer::with_locale("en"))
}

/// The default model with every command off.
#[allow(dead_code)]
fn model_without_shortcuts() -> PreferencesModel {
    let mut model = default_model();
    for accelerator in model.shortcuts.command_accelerators.values_mut() {
        accelerator.clear();
    }
    model
}

/// The English catalog text of `id` with named string arguments.
#[allow(dead_code)]
fn text_with(id: &str, args: &[(&str, &str)]) -> String {
    let mut fluent = tessera_i18n::FluentArgs::new();
    for (name, value) in args {
        fluent.set(*name, *value);
    }
    Localizer::with_locale("en").text_with(id, &fluent)
}

/// The chord two commands share in [`model_with_one_chord_on_two_commands`].
const SHARED_CHORD: &str = "<Alt>k";

/// The two commands that share one chord in [`model_with_one_chord_on_two_commands`], each with
/// the label of the command that shares its chord (the holder a collision row names).
fn colliding_rows() -> Vec<(String, String)> {
    let localizer = Localizer::with_locale("en");
    let rows = describe_command_shortcuts(&localizer, &default_model());
    vec![
        (rows[0].command.clone(), rows[1].label.clone()),
        (rows[1].command.clone(), rows[0].label.clone()),
    ]
}

/// The default model with two commands holding one chord: the session reported the collision,
/// each row naming the command that shares its chord.
#[allow(dead_code)]
fn model_with_one_chord_on_two_commands() -> PreferencesModel {
    let mut model = default_model();
    for (command, owner) in colliding_rows() {
        model
            .shortcuts
            .command_accelerators
            .insert(command.clone(), SHARED_CHORD.to_owned());
        model.shortcuts.collisions.push(ShortcutCollisionRow {
            command,
            accelerator: SHARED_CHORD.to_owned(),
            owner,
        });
    }
    model
}

/// The preferences window on the Shortcuts page, transparent and click-through; the
/// adapter keeps it alive.
fn open_shortcuts(mtm: MainThreadMarker) -> (AppKitRuntimeAdapter, Retained<NSWindow>) {
    open_shortcuts_with(mtm, default_model)
}

fn open_shortcuts_with(
    mtm: MainThreadMarker,
    model: fn() -> PreferencesModel,
) -> (AppKitRuntimeAdapter, Retained<NSWindow>) {
    let adapter = AppKitRuntimeAdapter::new();
    crate::common::grant(&adapter);
    adapter.configure_preferences(
        model(),
        Rc::new(model),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
        Rc::new(|_: PreferencesChange| Ok(())),
    );
    adapter.activate_action(&preferences_page_action(SectionId::Shortcuts));
    let failures = adapter.take_failures();
    assert!(failures.is_empty(), "the window did not open: {failures:?}");
    let window = NSApplication::sharedApplication(mtm)
        .windows()
        .into_iter()
        .find(|window| window.isVisible())
        .expect("the preferences window is on screen");
    window.setAlphaValue(0.0);
    window.setIgnoresMouseEvents(true);
    spin();
    (adapter, window)
}

fn content_of(window: &NSWindow) -> Retained<NSView> {
    window.contentView().expect("the window has content")
}

/// The text of the localizer in English.
fn text(id: &str) -> String {
    Localizer::with_locale("en").text(id)
}

/// The prompt the core tree declares for a recorder, in English: the id comes from the
/// node, never from a literal catalog key.
fn recorder_prompt() -> String {
    let localizer = Localizer::with_locale("en");
    let model = PreferencesModel::from_config(Settings::default(), &localizer);
    let content = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content");
    let page = page(
        &content,
        &model,
        &describe_command_shortcuts(&localizer, &model),
        &ShortcutsState::default(),
    );
    let tree = Tree::new(page).expect("the page is a tree");
    tree.nodes()
        .find(|node| node.kind == NodeKind::ShortcutRecorder)
        .expect("the page declares a recorder")
        .text
        .as_ref()
        .expect("the recorder declares its prompt")
        .resolve(&localizer)
}

/// The shown text field under `root` whose text is `text`. The title of a borderless
/// button, or of a chip, is drawn by a field of the control's own: that one is the
/// control's title, not a text of the page.
fn shown_field(root: &NSView, text: &str) -> Option<Retained<NSView>> {
    find(root, &|view| {
        !class_is(view, b"NSButtonTextField")
            && !superview(view).is_some_and(|parent| class_is(&parent, b"TesseraChipButton"))
            && view
                .downcast_ref::<NSTextField>()
                .is_some_and(|field| field.stringValue().to_string() == text)
            && !view.isHiddenOrHasHiddenAncestor()
    })
}

/// The page's filter: the segmented control that shows its choices.
fn filter(root: &NSView) -> Retained<NSSegmentedControl> {
    // By kind, not by class name: AppKit observes the control under a subclass of its own.
    find(root, &|view| {
        view.downcast_ref::<NSSegmentedControl>().is_some() && !view.isHiddenOrHasHiddenAncestor()
    })
    .and_then(|view| view.downcast::<NSSegmentedControl>().ok())
    .expect("the page has no filter")
}

/// The segment of `filter` labelled `title`.
fn segment(filter: &NSSegmentedControl, title: &str) -> isize {
    (0..filter.segmentCount())
        .find(|&at| {
            filter
                .labelForSegment(at)
                .is_some_and(|label| label.to_string() == title)
        })
        .unwrap_or_else(|| panic!("the filter has no \"{title}\" segment"))
}

/// Whether the segment `title` of the page's filter is selected.
#[allow(dead_code)]
fn selected(page: &NSView, title: &str) -> bool {
    let filter = filter(page);
    filter.isSelectedForSegment(segment(&filter, title))
}

/// Clicks the segment `title` of the page's filter, as the user does.
fn pick(page: &NSView, title: &str) {
    let filter = filter(page);
    filter.setSelectedSegment(segment(&filter, title));
    // SAFETY: the control's own action and target, sent on the main thread.
    unsafe { filter.sendAction_to(filter.action(), filter.target().as_deref()) };
    spin();
}

/// The page of the window: the view that holds the filter.
fn page_of(content: &NSView) -> Retained<NSView> {
    let mut view = superview(&filter(content));
    while let Some(found) = view {
        if class_is(&found, b"TesseraPrefsPageView") {
            return found;
        }
        view = superview(&found);
    }
    panic!("the filter is in no page");
}

fn press(button: &NSButton) {
    // SAFETY: a click on a button of the window, on the main thread.
    unsafe { button.performClick(None) };
    spin();
}

/// The recorders of the commands the page lists now.
fn recorders(page: &NSView) -> Vec<Retained<NSView>> {
    let mut found = Vec::new();
    walk(page, &mut |view| {
        if class_is(view, b"TesseraShortcutRecorder") && !view.isHiddenOrHasHiddenAncestor() {
            found.push(view.retain());
        }
    });
    found
}

/// The recorder that takes the keys of a recording: the field of the sheet the page opens for
/// it, under one of the window's sheets. The rows' own recorders only show the keycaps.
#[allow(dead_code)]
fn sheet_recorder(window: &NSWindow) -> Retained<NSView> {
    for sheet in window.sheets().iter() {
        let content = sheet.contentView().expect("a sheet window holds content");
        if let Some(field) = find(&content, &|view| class_is(view, b"TesseraShortcutRecorder")) {
            return field;
        }
    }
    panic!("the page opened no sheet with a recorder");
}

/// The row of a recorder: the first view above it that shows the name of the command; the
/// recorder sits in the row's line of controls.
fn row_of(recorder: &NSView) -> Retained<NSView> {
    std::iter::successors(superview(recorder), |up| superview(up))
        .find(|up| {
            up.subviews()
                .iter()
                .any(|inner| inner.downcast_ref::<NSTextField>().is_some())
        })
        .expect("a recorder sits in a row")
}

/// The name of the command of a recorder: the text its row shows.
fn name_of(recorder: &NSView) -> String {
    find(&row_of(recorder), &|view| {
        view.downcast_ref::<NSTextField>()
            .is_some_and(|field| !field.stringValue().is_empty())
    })
    .and_then(|view| view.downcast::<NSTextField>().ok())
    .map(|field| field.stringValue().to_string())
    .expect("a row shows the name of its command")
}

fn names(page: &NSView) -> Vec<String> {
    recorders(page)
        .iter()
        .map(|recorder| name_of(recorder))
        .collect()
}

/// The field of the page's search: the entry whose placeholder is the filter's text.
fn page_search(page: &NSView) -> Retained<NSTextField> {
    let placeholder = text("ui-shortcuts-filter-placeholder");
    find(page, &|view| {
        view.downcast_ref::<NSTextField>().is_some_and(|field| {
            field.isEditable()
                && field
                    .placeholderString()
                    .is_some_and(|text| text.to_string() == placeholder)
        })
    })
    .and_then(|view| view.downcast::<NSTextField>().ok())
    .unwrap_or_else(|| panic!("the page has no field with the placeholder \"{placeholder}\""))
}

/// Types `query` in the page's search: the box reports each edit through its delegate, so a
/// filter narrows while the reader types.
fn commit(field: &NSTextField, query: &str) {
    type_in(field, query);
    spin();
}

/// Writes `text` in `field` as a reader types it: the delegate hears of the edit.
fn type_in(field: &NSTextField, text: &str) {
    field.setStringValue(&NSString::from_str(text));
    let delegate = field.delegate().expect("the field has a delegate");
    // SAFETY: the notification names the field it comes from; the delegate of a search
    // answers `controlTextDidChange:` with it, as AppKit sends it after a keystroke.
    let _: () = unsafe {
        let edit = NSNotification::notificationWithName_object(
            &NSString::from_str("NSControlTextDidChangeNotification"),
            Some(field),
        );
        msg_send![&*delegate, controlTextDidChange: &*edit]
    };
}

/// The search of the window's sidebar.
#[allow(dead_code)]
fn window_search(content: &NSView) -> Retained<NSTextField> {
    let placeholder = text("ui-nav-search-placeholder");
    find(content, &|view| {
        view.downcast_ref::<NSTextField>().is_some_and(|field| {
            field
                .placeholderString()
                .is_some_and(|text| text.to_string() == placeholder)
        })
    })
    .and_then(|view| view.downcast::<NSTextField>().ok())
    .expect("the window has its search")
}

/// Types `query` in the window's search and picks the hit labelled `hit`, from the list
/// hung under the search.
#[allow(dead_code)]
fn search_and_pick(window: &NSWindow, query: &str, hit: &str) {
    type_in(&window_search(&content_of(window)), query);
    let lists_hit = |view: &NSView| {
        view.downcast_ref::<NSButton>().is_some()
            && view.subviews().iter().any(|inner| {
                inner
                    .downcast_ref::<NSTextField>()
                    .is_some_and(|label| label.stringValue().to_string() == hit)
            })
    };
    let button = window
        .childWindows()
        .iter()
        .flat_map(|all| all.iter())
        .filter_map(|child| child.contentView())
        .find_map(|list| find(&list, &lists_hit))
        .and_then(|view| view.downcast::<NSButton>().ok())
        .unwrap_or_else(|| panic!("the search for \"{query}\" lists no \"{hit}\""));
    // SAFETY: a plain click on a live button of the hit list; the sender is none.
    unsafe { button.performClick(None) };
}

/// The caps a recorder draws: the text of each cap of its stack.
fn caps_of(recorder: &NSView) -> Vec<String> {
    let stack = recorder
        .subviews()
        .iter()
        .find_map(|view| view.downcast::<NSStackView>().ok())
        .expect("a recorder holds its caps in a stack");
    stack
        .arrangedSubviews()
        .iter()
        .map(|cap| {
            if let Some(label) = cap.downcast_ref::<NSTextField>() {
                return label.stringValue().to_string();
            }
            find(&cap, &|view| view.downcast_ref::<NSTextField>().is_some())
                .and_then(|view| view.downcast::<NSTextField>().ok())
                .map(|label| label.stringValue().to_string())
                .expect("a cap holds its text")
        })
        .collect()
}

/// The pixels a view paints on a bitmap, as AppKit draws it on the main thread.
#[allow(dead_code)]
fn painted(view: &NSView) -> usize {
    view.layoutSubtreeIfNeeded();
    let bounds = view.bounds();
    let rep: Retained<NSBitmapImageRep> = view
        .bitmapImageRepForCachingDisplayInRect(bounds)
        .expect("the view has a bitmap to draw into");
    view.cacheDisplayInRect_toBitmapImageRep(bounds, &rep);
    // SAFETY: the bitmap is 8-bit RGBA or RGB data AppKit allocated for the view; the
    // slice is only read while `rep` lives.
    let (samples, data) = unsafe {
        (
            rep.samplesPerPixel().cast_unsigned(),
            std::slice::from_raw_parts(
                rep.bitmapData(),
                rep.bytesPerRow().cast_unsigned() * rep.pixelsHigh().cast_unsigned(),
            ),
        )
    };
    let per_row = rep.pixelsWide().cast_unsigned();
    let stride = rep.bytesPerRow().cast_unsigned();
    (0..rep.pixelsHigh().cast_unsigned())
        .flat_map(|row| (0..per_row).map(move |col| row * stride + col * samples))
        .filter(|&at| data[at..at + samples].iter().any(|&byte| byte != 0))
        .count()
}

/// Where the first ink of `view` starts along the middle of its height, in points: the
/// first column, past the bezel, whose pixels differ from the surface at its trailing end.
#[allow(dead_code)]
fn first_ink(view: &NSView) -> f64 {
    view.layoutSubtreeIfNeeded();
    let bounds = view.bounds();
    let rep: Retained<NSBitmapImageRep> = view
        .bitmapImageRepForCachingDisplayInRect(bounds)
        .expect("the view has a bitmap to draw into");
    view.cacheDisplayInRect_toBitmapImageRep(bounds, &rep);
    let (wide, high) = (rep.pixelsWide(), rep.pixelsHigh());
    let scale = wide as f64 / bounds.size.width;
    let at = |x: isize, y: isize| {
        let color = rep.colorAtX_y(x, y).expect("the bitmap has a color there");
        [
            color.redComponent(),
            color.greenComponent(),
            color.blueComponent(),
        ]
    };
    let surface = at(wide - (24.0 * scale) as isize, high / 2);
    let band = (high / 2 - (4.0 * scale) as isize)..=(high / 2 + (4.0 * scale) as isize);
    ((3.0 * scale) as isize..wide / 2)
        .find(|&x| {
            band.clone().any(|y| {
                at(x, y)
                    .iter()
                    .zip(surface)
                    .any(|(ink, back)| (ink - back).abs() > 0.25)
            })
        })
        .map_or(f64::INFINITY, |x| x as f64 / scale)
}

/// Whether the keyboard focus is in `field`: it has the field editor, which only the
/// field that is being edited has.
#[allow(dead_code)]
fn focus_is_in(window: &NSWindow, field: &NSTextField) -> bool {
    field.currentEditor().is_some()
        && window
            .firstResponder()
            .and_then(|responder| responder.downcast::<NSView>().ok())
            .is_some_and(|focus| focus.isDescendantOf(field))
}

/// The list of search hits hanging under the window, if it is on screen.
#[allow(dead_code)]
fn hit_list(window: &NSWindow) -> Option<Retained<NSWindow>> {
    window
        .childWindows()
        .into_iter()
        .flat_map(|all| all.into_iter())
        .find(|child| child.isVisible())
}

/// Every command holds the same combination.
#[allow(dead_code)]
fn model_with_one_chord() -> PreferencesModel {
    let mut model = default_model();
    for accelerator in model.shortcuts.command_accelerators.values_mut() {
        *accelerator = "<Control><Alt><Shift><Super>F20".to_owned();
    }
    model
}

/// The shown button titled `title` beside `recorder`, in its line of controls.
#[allow(dead_code)]
fn control(recorder: &NSView, title: &str) -> Option<Retained<NSButton>> {
    find(&row_of(recorder), &|view| {
        view.downcast_ref::<NSButton>()
            .is_some_and(|button| button.title().to_string() == title)
            && !view.isHiddenOrHasHiddenAncestor()
    })
    .and_then(|view| view.downcast::<NSButton>().ok())
}

/// The shown "More…" menu beside `recorder`.
#[allow(dead_code)]
fn more_of(recorder: &NSView) -> Option<Retained<NSView>> {
    find(&row_of(recorder), &|view| {
        view.downcast_ref::<NSPopUpButton>().is_some() && !view.isHiddenOrHasHiddenAncestor()
    })
}
