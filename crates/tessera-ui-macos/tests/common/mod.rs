// SPDX-License-Identifier: GPL-3.0-or-later
//! What every harness-less AppKit test shares: a turn of the run loop and the case runner.
//! Each test file uses a subset, so unused items are expected.
#![allow(dead_code, unsafe_code)]
pub const ESCAPE_KEY_CODE: u16 = 53;
pub const RETURN_KEY_CODE: u16 = 36;

pub fn with_system_accents(mtm: MainThreadMarker, mut run: impl FnMut([u8; 3])) {
    use objc2_app_kit::{NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua};
    use tessera_ui::accent::{raw_accent_in_force, report_system_accent, user_accent};

    struct Restore {
        app: Retained<NSApplication>,
        appearance: Option<Retained<NSAppearance>>,
        accent: Option<[u8; 3]>,
    }
    impl Drop for Restore {
        fn drop(&mut self) {
            if let Some(accent) = self.accent {
                report_system_accent(accent);
            } else {
                tessera_ui::system_appearance::stop_following_system_appearance();
            }
            self.app.setAppearance(self.appearance.as_deref());
        }
    }
    assert!(user_accent().is_none(), "the cases follow the system");
    let app = NSApplication::sharedApplication(mtm);
    let _restore = Restore {
        appearance: app.appearance(),
        accent: raw_accent_in_force(false),
        app: app.clone(),
    };
    // SAFETY: these are AppKit's named system appearances.
    for name in unsafe { [NSAppearanceNameAqua, NSAppearanceNameDarkAqua] } {
        let appearance = NSAppearance::appearanceNamed(name).expect("a system appearance");
        app.setAppearance(Some(&appearance));
        for accent in [[0, 122, 255], [175, 255, 0]] {
            report_system_accent(accent);
            run(accent);
        }
    }
}

use std::cell::Cell;
use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::time::Duration;

use objc2::rc::Retained;
use objc2::rc::autoreleasepool;
use objc2::{DowncastTarget, MainThreadMarker};
use objc2::{MainThreadOnly, Message, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSBackingStoreType, NSColor, NSControl, NSFont, NSImage, NSImageView,
    NSMenuItem, NSPopUpButton, NSTableView, NSTextField, NSView, NSWindow, NSWindowStyleMask,
};
use objc2_foundation::{NSDate, NSObjectProtocol, NSPoint, NSRect, NSRunLoop, NSSize};
use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::pages::permission::PermissionProbe;
use tessera_ui::preferences::{OpenWindowRow, PreferencesModel, WindowPlacement};
use tessera_ui::preview::PreviewColor;
use tessera_ui::toolkit::component::TreeNode;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::{Size, Viewport};
use tessera_ui::toolkit::names::Text;
use tessera_ui::{ActionBus, AppLifecycle, Design, PREFERENCES_RELOADED_ACTION};
use tessera_ui_macos::AppKitRuntimeAdapter;
use tessera_ui_macos::profile::AppKitRole;
use tessera_ui_test_support::conformance::{PeerFacts, PeerInventory};

/// Check the same label ink in both drawing appearances without changing system settings.
pub(super) fn assert_drawn_secondary_ink(ink: &NSColor, label: &str) {
    use block2::StackBlock;
    use objc2_app_kit::{
        NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSColorSpace, NSWorkspace,
    };
    use tessera_ui::toolkit::names::Color;
    use tessera_ui::wcag::{composite, readable};

    let high = NSWorkspace::sharedWorkspace().accessibilityDisplayShouldIncreaseContrast();
    // SAFETY: AppKit's appearance-name constants are valid for the process lifetime.
    for name in unsafe { [NSAppearanceNameAqua, NSAppearanceNameDarkAqua] } {
        let colors = Cell::default();
        NSAppearance::appearanceNamed(name)
            .expect("a system appearance")
            .performAsCurrentDrawingAppearance(&StackBlock::new(|| {
                let space = NSColorSpace::sRGBColorSpace();
                colors.set(
                    [
                        ink,
                        &NSColor::secondaryLabelColor(),
                        &NSColor::controlBackgroundColor(),
                    ]
                    .map(|color| color.colorUsingColorSpace(&space)),
                );
            }));
        let [paint, native, ground] = colors.into_inner().map(|color| color.expect("sRGB ink"));
        let rgb = |color: &NSColor| {
            [
                color.redComponent(),
                color.greenComponent(),
                color.blueComponent(),
            ]
            .map(|value| {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let byte = (value * 255.0).round() as u8;
                byte
            })
        };
        let ground = rgb(&ground);
        let system_ink = composite(rgb(&native), ground, native.alphaComponent());
        tessera_backend_test_support::assert_eq!(
            composite(rgb(&paint), ground, paint.alphaComponent()),
            readable(Color::SecondaryText, system_ink, &[ground], high),
            "{label} in {name}"
        );
    }
}

/// The empty model of a Mac session, drawn with the macOS design as the application wires it.
pub fn mac_model(localizer: &Localizer) -> PreferencesModel {
    let mut model = PreferencesModel::new(localizer);
    model.drawn = DrawnValues::for_design(Design::MacOs);
    model.general.terms.modifier_names = tessera_ui::preferences::ModifierNames::Glyphs;
    // A licensed Mac session: every gated page is in the sidebar and unlocked.
    model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    model
}

pub struct TestPasteboard {
    pub target: tessera_ui_macos::PasteboardTarget,
    pub pasteboard: Retained<objc2_app_kit::NSPasteboard>,
}

impl TestPasteboard {
    pub fn new() -> Self {
        let name = format!("app.tesseratiling.test-pasteboard.{}", std::process::id());
        let pasteboard = objc2_app_kit::NSPasteboard::pasteboardWithName(
            &objc2_foundation::NSString::from_str(&name),
        );
        Self {
            target: tessera_ui_macos::PasteboardTarget::Named(name),
            pasteboard,
        }
    }
}

impl Drop for TestPasteboard {
    fn drop(&mut self) {
        // SAFETY: this is a private named pasteboard, never a standard pasteboard.
        unsafe {
            let _: () = msg_send![&*self.pasteboard, releaseGlobally];
        }
    }
}

/// The Accessibility grant, fixed: a test never reaches `AXIsProcessTrusted*`.
struct Granted;

impl PermissionProbe for Granted {
    fn is_trusted(&self) -> bool {
        true
    }
    fn is_trusted_prompting(&self) -> bool {
        true
    }
}

/// Tells `adapter` the Accessibility permission is granted; call before `configure_preferences`.
pub fn grant(adapter: &AppKitRuntimeAdapter) {
    adapter.set_accessibility_probe_for_test(Rc::new(Granted));
}

/// A grant the test gives while the window is open. No case presses the request button.
pub struct Given(pub Cell<bool>);

impl PermissionProbe for Given {
    fn is_trusted(&self) -> bool {
        self.0.get()
    }
    fn is_trusted_prompting(&self) -> bool {
        unreachable!("no case presses the request button")
    }
}

/// Seconds that hold more than two reads of the grant.
pub const TWO_READS: f64 = 2.5;

/// Lets the run loop deliver what AppKit deferred (layout passes, table rows) for a moment.
pub fn spin() {
    spin_for(0.05);
}

/// Runs the run loop for `seconds`. A window that nobody sees must not take the mouse of the
/// logged-in person by then: [`the_person_kept_the_mac`] fails for one that does.
pub fn spin_for(seconds: f64) {
    let hidden = mouse_takers();
    NSRunLoop::currentRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(seconds));
    // A card that fades in is invisible for its first frame only.
    let still = mouse_takers()
        .into_iter()
        .filter(|window| hidden.contains(window));
    MOUSE_TAKERS.with_borrow_mut(|takers| takers.extend(still));
}

/// Five autorelease-pooled turns of the run loop, for pages whose rebuild spans several turns.
pub fn spin_pooled() {
    for _ in 0..5 {
        autoreleasepool(|_| spin());
    }
}

/// Runs one case, prints its `test ... ok` / `FAILED` line and returns whether it passed. A
/// failed case never reached its own `window.close()`, so every open window is closed.
pub fn run_case(mtm: MainThreadMarker, name: &str, run: impl FnOnce()) -> bool {
    let passed = catch_unwind(AssertUnwindSafe(run)).is_ok();
    if passed {
        println!("test {name} ... ok");
    } else {
        tessera_backend_test_support::live_session::mark_failure(name);
        println!("test {name} ... FAILED");
        for window in NSApplication::sharedApplication(mtm).windows() {
            window.close();
        }
    }
    passed
}

/// Whether nobody works on this desktop, so a case may show windows, cards and status items.
pub fn disposable_desktop() -> bool {
    std::env::var("TESSERA_DISPOSABLE_DESKTOP").as_deref() == Ok("1")
}

/// The cases, and sub-cases, audited to order only a window of their own that is transparent and
/// takes no click: no key window, no setting, no permission and nothing of another program.
const ASSISTED: &[&str] = &[
    "chip_fill_appearance",
    "layouts_detail_press",
    "page_opens_at_its_width",
    "areas_card_alignment",
    "areas_floating_tag",
    "areas_portrait_picture",
    "areas_resolution_refresh",
    "areas_live_refresh",
    "chip_radius_and_tag_ink",
    "chips_wrap",
    "header_unreadable_refresh",
    "mouse_diagram_color",
    "preferences_about_parity",
    "preferences_mouse_parity",
    "preferences_pages_application",
    "preferences_pages_areas",
    "preferences_pages_mouse",
    "preferences_pages_spacing",
    "preferences_radio_slider_parity",
    "preferences_rules_parity",
    "preferences_search_list",
    "preferences_shell_parity",
    "preferences_shortcuts_parity",
    "prefs_idle_layout",
    "preview_accent",
    "row_update",
    "sidebar_language_switch",
    "sidebar_separator_width",
    "spacing_units_fit",
    "ordering_window_out_stops_timer_and_showing_it_restarts",
    "the_preview_view_stops_when_it_leaves_its_window",
    "the_preview_view_stops_when_it_leaves_its_window_before_a_tick",
];

/// Whether the person at this desktop asked for the audited [`ASSISTED`] cases, and `name` is one.
fn assisted(name: &str) -> bool {
    std::env::var("TESSERA_ASSISTED_UI").as_deref() == Ok("1") && ASSISTED.contains(&name)
}

/// [`run_case`] for a sub-case that shows something: on the Mac of a person it is `UNRUN` and the
/// rest of its case still runs.
pub fn run_shown_case(mtm: MainThreadMarker, name: &str, run: impl FnOnce()) -> bool {
    if disposable_desktop() || assisted(name) {
        return run_case(mtm, name, run);
    }
    tessera_backend_test_support::live_session::skip(
        name,
        "a person can work on this desktop (needs TESSERA_DISPOSABLE_DESKTOP=1)",
    );
    true
}

/// Prints the closing line of a run of cases and exits with failure when one failed.
pub fn finish(results: &[bool]) {
    let failed = results.iter().filter(|passed| !**passed).count();
    let verdict = if failed == 0 { "ok" } else { "FAILED" };
    println!(
        "test result: {verdict}. {} passed; {failed} failed",
        results.len() - failed
    );
    assert!(failed == 0, "{failed} case(s) failed");
}

/// Deliver both events directly to the hit view without entering the application event queue.
fn press_notice_title(panel: &NSWindow, content: &NSView, label: &str) {
    use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType};

    let title = find_text(content, label).expect("notice title");
    let middle = title.bounds().mid();
    // hitTest takes a point in the superview, while the events use window coordinates.
    // SAFETY: the visible panel owns its content view and frame on the main thread.
    let frame = unsafe { content.superview() }.expect("panel frame");
    let hit = content
        .hitTest(title.convertPoint_toView(middle, Some(&frame)))
        .expect("a view under the notice title");
    let location = title.convertPoint_toView(middle, None);
    let event = |kind, pressure| {
        NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            kind, location, NSEventModifierFlags::empty(), 0.0, panel.windowNumber(), None, 0, 1, pressure,
        )
        .expect("notice mouse event")
    };
    hit.mouseDown(&event(NSEventType::LeftMouseDown, 1.0));
    hit.mouseUp(&event(NSEventType::LeftMouseUp, 0.0));
}

/// Exercise the title and buttons of the caller's on-screen notice card.
pub fn assert_notice_press(mtm: MainThreadMarker, hud: &dyn tessera_ui::HudSurface) {
    use objc2_app_kit::NSPanel;
    use tessera_ui::toolkit::layout::TranslationTable;
    let least = tessera_ui_tables::macos::AppKitTable
        .metric(tessera_ui::toolkit::names::Measure::MinTarget)
        .into();
    let panel = || {
        shown_cards(mtm)
            .into_iter()
            .find(|window| window.downcast_ref::<NSPanel>().is_some())
    };
    let press = |label: &str, is_button: bool| {
        let panel = panel().expect("card");
        assert!(!panel.isKeyWindow());
        assert!(!panel.canBecomeKeyWindow());
        assert!(!panel.ignoresMouseEvents());
        let content = panel.contentView().expect("card contents");
        if !is_button {
            press_notice_title(&panel, &content, label);
            return;
        }
        let button = titled(&content, label).expect("native button");
        // The panel is never key, so a click in it is always a first click.
        assert!(
            button.acceptsFirstMouse(None),
            "AppKit gives the click on {label:?} to nobody"
        );
        let rect = button.convertRect_toView(button.bounds(), Some(&content));
        let card = content.bounds();
        assert!(
            rect.min().x >= card.min().x
                && rect.min().y >= card.min().y
                && rect.max().x <= card.max().x
                && rect.max().y <= card.max().y,
            "button {label:?} at {rect:?} extends outside the card {card:?}"
        );
        let size = rect.size;
        assert!(
            size.width >= least && size.height >= least,
            "the button {label:?} is smaller than a target may be: {size:?}"
        );
        // SAFETY: only the test panel's own button is invoked on the main thread.
        unsafe { button.performClick(None) };
    };
    tessera_ui_test_support::conformance::assert_notice_press_with_title(
        hud,
        || spin_for(0.3),
        press,
        || panel().is_some(),
    );
}

/// The windows of the application that are on screen.
pub fn shown_windows(mtm: MainThreadMarker) -> Vec<Retained<NSWindow>> {
    NSApplication::sharedApplication(mtm)
        .windows()
        .into_iter()
        .filter(|window| window.isVisible())
        .collect()
}

/// The windows on screen without the badge that stands over a card.
pub fn shown_cards(mtm: MainThreadMarker) -> Vec<Retained<NSWindow>> {
    let mut windows = shown_windows(mtm);
    windows.retain(|window| window.parentWindow().is_none());
    windows
}

/// Closes every window on screen and lets the run loop turn.
pub fn close_all(mtm: MainThreadMarker) {
    for window in shown_windows(mtm) {
        window.close();
    }
    spin_pooled();
}

/// The first view of type `T` under `view`.
pub fn first_of<T: Message + DowncastTarget>(view: &NSView) -> Option<Retained<T>> {
    for sub in view.subviews().iter() {
        if let Some(found) = sub.downcast_ref::<T>() {
            return Some(found.retain());
        }
        if let Some(found) = first_of::<T>(&sub) {
            return Some(found);
        }
    }
    None
}

/// Every view of type `T` under `view`, in tree order.
pub fn collect<T: Message + DowncastTarget>(view: &NSView, out: &mut Vec<Retained<T>>) {
    if let Some(found) = view.downcast_ref::<T>() {
        out.push(found.retain());
    }
    for child in view.subviews().iter() {
        collect(&child, out);
    }
}

/// What the AppKit views answer for one node, read back from the native object.
pub struct Inventory {
    pub peers: HashMap<NodeId, PeerFacts<AppKitRole>>,
    pub measures: HashMap<NodeId, Size>,
    /// The label that draws the title of a titled row: the core measures the row's own words
    /// at the width its parts leave, which no frame of the row says.
    pub titles: HashMap<NodeId, Retained<NSTextField>>,
    pub viewport: Viewport,
    pub drawn: DrawnValues,
}

impl PeerInventory for Inventory {
    type Role = AppKitRole;

    fn peer(&self, id: &NodeId) -> Option<PeerFacts<AppKitRole>> {
        self.peers.get(id).cloned()
    }
    fn viewport(&self) -> Viewport {
        self.viewport
    }
    fn drawn(&self) -> &DrawnValues {
        &self.drawn
    }
    fn measure(&self, node: &TreeNode, width: u32) -> Size {
        if node.text.is_some()
            && let Some(title) = self.titles.get(&node.id)
            && let Some(cell) = title.cell()
        {
            let wrapped = cell.cellSizeForBounds(NSRect::new(
                NSPoint::ZERO,
                NSSize::new(f64::from(width), 100_000.0),
            ));
            return Size {
                width,
                height: wrapped.height.ceil() as u32,
            };
        }
        self.measures.get(&node.id).copied().unwrap_or(Size {
            width: 0,
            height: 0,
        })
    }
    fn tolerance(&self) -> u32 {
        1
    }
    fn localizer(&self) -> Localizer {
        Localizer::with_locale("en")
    }
}

/// The visible frame of the screen used to fit the Preferences window, in whole points.
pub(super) fn visible_screen_height(mtm: MainThreadMarker) -> Option<f64> {
    objc2_app_kit::NSScreen::mainScreen(mtm).map(|screen| screen.visibleFrame().size.height.floor())
}

/// Lays `window` out over and over, with a turn of the run loop between passes, until wrapping
/// labels and redrawn boards have settled: three passes in a row leave every frame as it was
/// (at most twelve passes).
pub fn settle(window: &NSWindow) {
    /// Every view frame under `view`, folded into one number.
    fn frames(view: &NSView, hasher: &mut std::collections::hash_map::DefaultHasher) {
        use std::hash::Hash;
        let frame = view.frame();
        for value in [
            frame.origin.x,
            frame.origin.y,
            frame.size.width,
            frame.size.height,
        ] {
            value.to_bits().hash(hasher);
        }
        for child in view.subviews() {
            frames(&child, hasher);
        }
    }
    let (mut last, mut steady) = (None, 0);
    for _ in 0..12 {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        if let Some(content) = window.contentView() {
            content.layoutSubtreeIfNeeded();
            frames(&content, &mut hasher);
        }
        spin_for(0.01);
        let now = std::hash::Hasher::finish(&hasher);
        steady = if last == Some(now) { steady + 1 } else { 0 };
        if steady == 3 {
            break;
        }
        last = Some(now);
    }
    if let Some(content) = window.contentView() {
        content.layoutSubtreeIfNeeded();
    }
}
/// Collects the views under `window` for tests that inspect native controls.
pub fn views(window: &NSWindow) -> Vec<Retained<NSView>> {
    fn collect(view: &NSView, found: &mut Vec<Retained<NSView>>) {
        found.push(view.retain());
        for child in view.subviews() {
            collect(&child, found);
        }
    }

    let mut found = Vec::new();
    collect(&window.contentView().expect("content"), &mut found);
    found
}

/// Whether the text of a label or button is cut: a single line wider than the view, or a
/// wrapping one taller than the view at the width it has.
pub fn text_is_cut(control: &NSControl) -> bool {
    // A pop-up shows its chosen title; the cell's size counts the longest item of its menu.
    if let (Some(popup), Some(mtm)) = (
        control.downcast_ref::<NSPopUpButton>(),
        MainThreadMarker::new(),
    ) && let Some(title) = popup.titleOfSelectedItem()
    {
        let shown = NSPopUpButton::initWithFrame_pullsDown(
            NSPopUpButton::alloc(mtm),
            NSRect::new(NSPoint::ZERO, NSSize::ZERO),
            false,
        );
        shown.addItemWithTitle(&title);
        return shown.intrinsicContentSize().width > popup.frame().size.width + 0.5;
    }
    let Some(cell) = control.cell() else {
        return false;
    };
    let frame = control.frame();
    let unbounded = NSSize::new(100_000.0, 100_000.0);
    let line = cell.cellSizeForBounds(NSRect::new(NSPoint::ZERO, unbounded));
    if cell.wraps() {
        let wrapped = cell.cellSizeForBounds(NSRect::new(
            NSPoint::ZERO,
            NSSize::new(frame.size.width, 100_000.0),
        ));
        wrapped.height > frame.size.height + 0.5 || wrapped.width > frame.size.width + 0.5
    } else {
        line.width > frame.size.width + 0.5 || line.height > frame.size.height + 0.5
    }
}

/// Finds the first visible view in `root` matching `matches`: a hidden view hides its subtree
/// (the pages of a window that are not shown stay built).
pub fn find_view(root: &NSView, matches: &dyn Fn(&NSView) -> bool) -> Option<Retained<NSView>> {
    if matches(root) {
        return Some(root.retain());
    }
    root.subviews()
        .iter()
        .filter(|child| !child.isHidden())
        .find_map(|child| find_view(&child, matches))
}

/// The first text field under `view` that shows exactly `text`.
pub fn find_text(view: &NSView, text: &str) -> Option<Retained<NSTextField>> {
    find_view(view, &|view| {
        view.downcast_ref::<NSTextField>()
            .is_some_and(|field| field.stringValue().to_string() == text)
    })
    .and_then(|view| view.downcast::<NSTextField>().ok())
}

/// Makes `window` invisible and leaves the real mouse to the logged-in person: a click of theirs
/// on it would reach the test and take the keyboard from them. Events of the test still arrive.
pub fn make_invisible(window: &NSWindow) {
    window.setAlphaValue(0.0);
    window.setIgnoresMouseEvents(true);
    for child in window.childWindows().iter().flat_map(|all| all.iter()) {
        make_invisible(&child);
    }
}

/// Runs the run loop until `ready`, for at most ten seconds.
pub fn wait_until(what: &str, mut ready: impl FnMut() -> bool) {
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    while !ready() {
        assert!(std::time::Instant::now() < deadline, "{what}");
        spin_for(0.01);
    }
}

/// Whether `view` shows the frame the shared player prepared for its present size.
pub fn painted(view: &NSView) -> bool {
    view.downcast_ref::<NSImageView>().is_some_and(|picture| {
        picture.image().is_some_and(|image| {
            let wanted = picture.intrinsicContentSize();
            wanted.width < 0.0 || image.size() == wanted
        })
    })
}

/// The painted image of a picture that is in no window: its visibility is forced, as the player
/// prepares nothing for a view that nobody can see.
pub fn paint_offscreen(view: &NSImageView) -> Retained<NSImage> {
    #[cfg(debug_assertions)]
    tessera_ui_macos::preferences::pictures::set_picture_visibility_for_native_test(
        view, true, true,
    );
    wait_until("the picture was not painted", || painted(view));
    view.image().expect("a painted picture")
}

/// Waits until no picture under `view` has a frame or a wake-up outstanding. With reduced motion
/// that is when each one shows the picture of its latest input.
pub fn wait_for_pictures(view: &NSView) {
    wait_until("a picture was still being prepared", || {
        find_any(view, &|view| {
            view.downcast_ref::<NSImageView>().is_some_and(
                tessera_ui_macos::preferences::pictures::picture_timer_is_scheduled_for_native_test,
            )
        })
        .is_none()
    });
}

/// Makes `window` key inside the program, for a case that drives the keyboard or a field editor.
/// The program is never activated.
pub fn take_focus(window: &NSWindow) {
    window.makeKeyWindow();
    spin_pooled();
}

/// Opens `section` in a window that is transparent and off every screen before it is ordered in,
/// and leaves the program in the background.
pub fn open_unseen(adapter: &AppKitRuntimeAdapter, section: SectionId) {
    tessera_ui_macos::set_unseen_windows_for_test(true);
    autoreleasepool(|_| adapter.activate_action(&preferences_page_action(section)));
    tessera_ui_macos::set_unseen_windows_for_test(false);
}

/// Opens `section` in an invisible, mouse-ignoring Preferences window.
pub fn present_invisibly(
    adapter: &AppKitRuntimeAdapter,
    mtm: MainThreadMarker,
    section: SectionId,
) -> Retained<NSWindow> {
    open_unseen(adapter, section);
    let failures = adapter.take_failures();
    assert!(failures.is_empty(), "the window did not open: {failures:?}");
    let window = NSApplication::sharedApplication(mtm)
        .windows()
        .into_iter()
        .find(|window| window.isVisible())
        .expect("the preferences window is on screen");
    make_invisible(&window);
    window
}

/// A fresh adapter whose session reads `model` and sends its changes to `on_change`, with
/// `section` open in an invisible window. The adapter lives as long as the window is wanted.
pub fn window_over(
    model: std::rc::Rc<dyn Fn() -> tessera_ui::preferences::PreferencesModel>,
    on_change: std::rc::Rc<
        dyn Fn(tessera_ui::preferences::PreferencesChange) -> Result<(), tessera_ui::ChangeFailure>,
    >,
    section: SectionId,
    mtm: MainThreadMarker,
) -> (AppKitRuntimeAdapter, Retained<NSWindow>) {
    use tessera_ui::PreferencesHost;
    let adapter = AppKitRuntimeAdapter::new();
    grant(&adapter);
    adapter.configure_preferences(
        model(),
        model,
        std::rc::Rc::new(|| tessera_ui::preferences::OpenWindows::Listed(Vec::new())),
        None,
        on_change,
    );
    let window = present_invisibly(&adapter, mtm, section);
    (adapter, window)
}

/// An invisible titled window that takes the keyboard from the Preferences window.
pub fn other_key_window(mtm: MainThreadMarker) -> Retained<NSWindow> {
    // SAFETY: a plain titled window on the main thread, closed by the test.
    let window = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(mtm),
            NSRect::new(
                NSPoint::new(-10_000.0, -10_000.0),
                NSSize::new(320.0, 200.0),
            ),
            NSWindowStyleMask::Titled,
            NSBackingStoreType::Buffered,
            false,
        )
    };
    // SAFETY: the window is closed by the test, which keeps its own reference.
    unsafe { window.setReleasedWhenClosed(false) };
    make_invisible(&window);
    window.makeKeyAndOrderFront(None);
    spin_pooled();
    window
}
/// The first view in `view`'s subtree that satisfies `matches`, including hidden views.
pub fn find_any(view: &NSView, matches: &dyn Fn(&NSView) -> bool) -> Option<Retained<NSView>> {
    find_tree(view, matches, false)
}

/// The first visible view in `view`'s subtree that satisfies `matches`.
pub fn find(view: &NSView, matches: &dyn Fn(&NSView) -> bool) -> Option<Retained<NSView>> {
    find_tree(view, matches, true)
}

fn find_tree(
    view: &NSView,
    matches: &dyn Fn(&NSView) -> bool,
    visible_only: bool,
) -> Option<Retained<NSView>> {
    if visible_only && view.isHidden() {
        return None;
    }
    if matches(view) {
        return Some(view.retain());
    }
    view.subviews()
        .iter()
        .find_map(|child| find_tree(&child, matches, visible_only))
}

/// Visits each view in `view`'s subtree in depth-first order.
pub fn walk(view: &NSView, visit: &mut impl FnMut(&NSView)) {
    visit(view);
    for child in view.subviews() {
        walk(&child, visit);
    }
}

/// The first button under `view` whose title equals `title`.
pub fn titled(view: &NSView, title: &str) -> Option<Retained<objc2_app_kit::NSButton>> {
    find_any(view, &|view| {
        view.downcast_ref::<objc2_app_kit::NSButton>()
            .is_some_and(|button| button.title().to_string() == title)
    })
    .and_then(|view| view.downcast::<objc2_app_kit::NSButton>().ok())
}

/// Opens preferences on `section` invisibly and ignores mouse events.
pub fn present(
    adapter: &AppKitRuntimeAdapter,
    mtm: MainThreadMarker,
    section: SectionId,
) -> Retained<NSWindow> {
    open_unseen(adapter, section);
    let failures = adapter.take_failures();
    assert!(failures.is_empty(), "the window did not open: {failures:?}");
    let window = shown_windows(mtm)
        .into_iter()
        .next()
        .expect("the preferences window is on screen");
    make_invisible(&window);
    window
}

/// The shown chip of a filter or of a row of bases under `root` named `title`. A chip draws its
/// text in a label of its own, so its name is its accessibility label, not its title.
pub fn chip(root: &NSView, title: &str) -> Option<Retained<objc2_app_kit::NSButton>> {
    if root.class().name().to_bytes() == b"TesseraChipButton"
        && !root.isHiddenOrHasHiddenAncestor()
        && objc2_app_kit::NSAccessibility::accessibilityLabel(root)
            .is_some_and(|label| label.to_string() == title)
    {
        return root
            .downcast_ref::<objc2_app_kit::NSButton>()
            .map(Message::retain);
    }
    root.subviews().iter().find_map(|child| chip(&child, title))
}

fn collect_folds(view: &NSView, found: &mut Vec<Retained<objc2_app_kit::NSButton>>) {
    if view.isHidden() {
        return;
    }
    if let Some(button) = view.downcast_ref::<objc2_app_kit::NSButton>()
        && button.title().is_empty()
        && button.state() == 0
        && objc2_app_kit::NSAccessibility::accessibilityLabel(button).is_some()
        // A recorder and a pop-up have no title either; pressing one starts a recording or
        // opens a menu the test cannot leave.
        && view.downcast_ref::<objc2_app_kit::NSPopUpButton>().is_none()
        && view.class().name().to_str() != Ok("TesseraShortcutRecorder")
        // A chip is no fold either: pressing one changes the filter the page shows.
        && view.class().name().to_str() != Ok("TesseraChipButton")
        // Nor is the add row: pressing it opens the sheet of layouts to add.
        && view.class().name().to_str() != Ok("TesseraAddRowButton")
    {
        found.push(button.retain());
    }
    for child in view.subviews() {
        collect_folds(&child, found);
    }
}

/// Opens every closed fold of the page in `window`: the groups start closed, so a test that
/// reads a row inside one presses its disclosure arrow first.
pub fn unfold(window: &NSWindow) {
    let content = window.contentView().expect("the window has content");
    let mut folds = Vec::new();
    collect_folds(&content, &mut folds);
    for button in &folds {
        // SAFETY: a disclosure button of the page, on the main thread; its action is the page's own.
        unsafe { button.performClick(None) };
    }
    settle(window);
}

/// An open window of `app` placed on `area`, as the session reports it.
pub fn placed(app: &str, window: u64, area: u32) -> OpenWindowRow {
    OpenWindowRow {
        identity: Default::default(),
        app_name: None,
        size: None,
        app: app.to_owned(),
        instance: app.to_lowercase(),
        title: Some(format!("{app} window")),
        placement: Some(WindowPlacement {
            output: None,
            state: tessera_ui::preferences::PlacementState::Tiled,
            ..WindowPlacement::new(tessera_core::layout::WindowId::new(window), area)
        }),
        workspace: Some(area),
    }
}

/// The language a test's preferences session speaks, as the language in force is for the
/// application's: the snapshot the session is configured with reads it, and
/// [`Language::switch_to`] changes it.
#[derive(Clone)]
pub struct Language(Rc<Cell<&'static str>>);

impl Language {
    pub fn new(locale: &str) -> Self {
        Self(Rc::new(Cell::new(Localizer::with_locale(locale).locale())))
    }

    pub fn localizer(&self) -> Localizer {
        Localizer::with_locale(self.0.get())
    }

    /// The empty model of the session, in its language.
    pub fn model(&self) -> PreferencesModel {
        PreferencesModel::new(&self.localizer())
    }

    /// Switches to `locale`, as a reload of the configuration does: the open window is
    /// rebuilt from the snapshot, which now speaks it.
    pub fn switch_to(&self, adapter: &AppKitRuntimeAdapter, locale: &str) {
        let chosen = Localizer::with_locale(locale).locale();
        assert_eq!(chosen, locale, "{locale} is shipped");
        self.0.set(chosen);
        adapter.activate_action(PREFERENCES_RELOADED_ACTION);
        spin();
    }
}

/// What is wrong with the titles `ids` of `window`: each must exist and have the CSS `weight`. A title the page folds away still counts. Empty means fine.
pub fn title_weight_problems(
    window: &NSWindow,
    localizer: &Localizer,
    ids: &[&str],
    weight: u32,
) -> Vec<String> {
    fn fields(view: &NSView, out: &mut Vec<Retained<NSTextField>>) {
        if let Some(field) = view.downcast_ref::<NSTextField>() {
            out.push(field.retain());
        }
        for child in view.subviews() {
            fields(&child, out);
        }
    }
    let mut all = Vec::new();
    fields(
        &window.contentView().expect("the window has content"),
        &mut all,
    );
    // SAFETY: reading an AppKit constant.
    let wanted = NSFont::systemFontOfSize_weight(
        tessera_ui_tables::macos::font_size(Text::Body),
        tessera_ui_tables::macos::font_weight_scale(weight),
    );
    let mut problems = Vec::new();
    for id in ids {
        let title = localizer.text(id);
        match all
            .iter()
            .find(|field| field.stringValue().to_string() == title)
        {
            None => problems.push(format!("the page has no \"{title}\" title")),
            Some(field) if field.font().as_deref() != Some(&*wanted) => {
                problems.push(format!(
                    "\"{title}\" is {:?}, not weight {weight}",
                    field.font()
                ));
            }
            Some(_) => {}
        }
    }
    problems
}

/// Fails when a title `ids` of `window` is missing or not of the CSS `weight`.
pub fn assert_weight(window: &NSWindow, localizer: &Localizer, ids: &[&str], weight: u32) {
    let problems = title_weight_problems(window, localizer, ids, weight);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// Fails when a title `ids` of `window` is missing or not medium weight.
pub fn assert_medium(window: &NSWindow, localizer: &Localizer, ids: &[&str]) {
    assert_weight(window, localizer, ids, tessera_ui_tables::macos::MEDIUM);
}

/// Whether AppKit keeps `item`'s image visible: from macOS 27 it hides a menu item's image
/// unless the item prefers it visible (`NSMenuItem.h`). True where the property is absent.
pub fn image_always_visible(item: &NSMenuItem) -> bool {
    if !item.respondsToSelector(sel!(preferredImageVisibility)) {
        return true;
    }
    // SAFETY: the getter exists (checked above) and returns an `NSInteger`.
    let visibility: isize = unsafe { msg_send![item, preferredImageVisibility] };
    visibility == 1
}

thread_local! {
    static POSTED: tessera_ui_test_support::conformance::RecordedAnnouncements = {
        let posted = tessera_ui_test_support::conformance::RecordedAnnouncements::new();
        tessera_ui_macos::set_announcement_tap(Some(Rc::new(posted.clone())));
        posted
    };
    static FRONT: Cell<Option<tessera_ui_macos::FrontOrdered>> = const { Cell::new(None) };
    static ACTIVATIONS: Cell<u32> = const { Cell::new(0) };
    static TOOK_THE_KEYS: std::cell::RefCell<Vec<String>> =
        const { std::cell::RefCell::new(Vec::new()) };
    static MOUSE_TAKERS: std::cell::RefCell<std::collections::BTreeSet<String>> =
        const { std::cell::RefCell::new(std::collections::BTreeSet::new()) };
}

/// Each window on screen that nobody sees and that still takes the real mouse.
fn mouse_takers() -> Vec<String> {
    let mtm = MainThreadMarker::new().expect("the run loop of the test turns on the main thread");
    shown_windows(mtm)
        .iter()
        .filter(|window| window.alphaValue() == 0.0 && !window.ignoresMouseEvents())
        .map(|window| format!("{window:?}"))
        .collect()
}

/// Keeps the focus of the Mac with the person: the program asks to come forward, and only the
/// request is counted. [`run_cases`] calls this before any case, and so does a program without it.
///
/// A panel that does not activate its program can still take the keyboard, and the program in front
/// stays the same: [`the_person_kept_the_mac`] finds it.
pub fn keep_the_focus() {
    use objc2_app_kit::NSWindowDidBecomeKeyNotification;
    use objc2_foundation::{NSNotification, NSNotificationCenter};
    tessera_ui_platform_macos::runloop::set_activation_tap(Some(Rc::new(|| {
        ACTIVATIONS.set(ACTIVATIONS.get() + 1);
    })));
    let note = block2::RcBlock::new(|note: std::ptr::NonNull<NSNotification>| {
        // SAFETY: AppKit passes a live notification, on the main thread that posts it.
        let window = unsafe { note.as_ref() }.object();
        let said = window.map_or_else(String::new, |window| format!("{window:?}"));
        TOOK_THE_KEYS.with_borrow_mut(|took| took.push(said));
    });
    // SAFETY: the name is an AppKit constant, and the block touches only this thread's record.
    let observer = unsafe {
        NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
            Some(NSWindowDidBecomeKeyNotification),
            None,
            None,
            &note,
        )
    };
    // The center keeps the observer until the program ends.
    drop(observer);
}

/// Whether the mouse and the keyboard stayed with the logged-in person since [`keep_the_focus`];
/// prints the windows that took one. On a disposable desktop nobody works, so a window may take the
/// keyboard there. An invisible window that takes the mouse is refused everywhere, before the case
/// runs on the Mac of a person: see [`make_invisible`].
pub fn the_person_kept_the_mac() -> bool {
    let takers = MOUSE_TAKERS.take();
    if !takers.is_empty() {
        eprintln!("an invisible window takes the real mouse: {takers:?}");
        return false;
    }
    let took = TOOK_THE_KEYS.take();
    if took.is_empty() || disposable_desktop() {
        return true;
    }
    eprintln!("a window took the keyboard: {took:?}");
    false
}

/// The cases of the program that need a desktop nobody works on: see [`run_cases`].
static SHOWN: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();

/// Stands in for a case that shows something: `UNRUN` before the case makes its first window.
fn needs_a_free_desktop() {
    let selection =
        tessera_backend_test_support::runner::Selection::parse(std::env::args().skip(1));
    let name = SHOWN
        .get()
        .and_then(|shown| shown.iter().find(|name| selection.selects(name)))
        .expect("the runner selected a case that shows something");
    tessera_backend_test_support::live_session::needs_disposable_desktop(name);
}

/// The shared runner for a program of native cases: it leaves the focus and the keyboard with the
/// person, and a case whose window takes one of them fails.
///
/// On a desktop that is not disposable only the `windowless` cases run, those that put nothing on
/// the screen, not even a transparent window. Every other case is `UNRUN` before it starts.
/// `TESSERA_ASSISTED_UI=1` adds the audited [`ASSISTED`] cases and no other.
pub fn run_cases(
    binary: &str,
    windowless: &[&str],
    cases: &[tessera_backend_test_support::runner::Case],
) -> std::process::ExitCode {
    for name in windowless {
        assert!(
            cases.iter().any(|(case, _)| case == name),
            "{name} is no case of {binary}"
        );
    }
    let shows =
        |name: &str| !disposable_desktop() && !windowless.contains(&name) && !assisted(name);
    let _ = SHOWN.set(
        cases
            .iter()
            .map(|(name, _)| *name)
            .filter(|name| shows(name))
            .collect(),
    );
    let cases: Vec<tessera_backend_test_support::runner::Case> = cases
        .iter()
        .map(|&(name, case)| {
            let run: fn() = if shows(name) {
                needs_a_free_desktop
            } else {
                case
            };
            (name, run)
        })
        .collect();
    keep_the_focus();
    let code = tessera_backend_test_support::runner::run_cases("tessera-ui-macos", binary, &cases);
    // A nonzero process exit fails the gate leg even if every case record passed.
    if the_person_kept_the_mac() {
        code
    } else {
        std::process::ExitCode::FAILURE
    }
}

/// How often the program asked to come forward since [`keep_the_focus`].
pub fn activations() -> u32 {
    ACTIVATIONS.get()
}

/// The texts posted to VoiceOver since the last call, oldest first. The first call on a thread
/// starts the recording, so a test calls it once before the action it checks.
pub fn take_posted() -> Vec<String> {
    POSTED.with(|posted| posted.take().into_iter().map(|(text, _)| text).collect())
}

/// Starts recording what a window found when it was ordered front; call before the window opens.
pub fn record_front() {
    tessera_ui_macos::set_front_tap(Some(Rc::new(|front| FRONT.set(Some(front)))));
}

/// The activation policy of the app when the last window was ordered front, if one was.
pub fn policy_when_ordered_front() -> Option<objc2_app_kit::NSApplicationActivationPolicy> {
    FRONT.get().map(|front| front.policy)
}

/// Whether the last window ordered front was on screen when the app asked to activate, if one was.
pub fn on_screen_when_activated() -> Option<bool> {
    FRONT.get().map(|front| front.on_screen)
}

/// What the live status item of a backend shows, read through `tessera_ui_test_support`.
pub trait StatusProbe {
    fn attached_menu(&self) -> Option<Retained<objc2_app_kit::NSMenu>>;
    fn button_screen_frame(&self) -> Option<NSRect>;
    fn item_visible(&self) -> bool;
    fn button_mark(&self) -> Option<tessera_ui_test_support::macos::status_item::ButtonMark>;
    fn button_tooltip(&self) -> Option<String>;
    fn click_button(&self) -> bool;
}

impl StatusProbe for tessera_ui_platform_macos::tray::NativeStatusBarBackend {
    fn attached_menu(&self) -> Option<Retained<objc2_app_kit::NSMenu>> {
        tessera_ui_test_support::macos::status_item::attached_menu(&*self.status_item()?)
    }
    fn button_screen_frame(&self) -> Option<NSRect> {
        tessera_ui_test_support::macos::status_item::button_screen_frame(&*self.status_item()?)
    }
    fn item_visible(&self) -> bool {
        self.status_item()
            .is_some_and(|item| tessera_ui_test_support::macos::status_item::item_visible(&item))
    }
    fn button_mark(&self) -> Option<tessera_ui_test_support::macos::status_item::ButtonMark> {
        tessera_ui_test_support::macos::status_item::button_mark(&*self.status_item()?)
    }
    fn button_tooltip(&self) -> Option<String> {
        tessera_ui_test_support::macos::status_item::button_tooltip(&*self.status_item()?)
    }
    fn click_button(&self) -> bool {
        self.status_item()
            .is_some_and(|item| tessera_ui_test_support::macos::status_item::click_button(&item))
    }
}

/// The native faults a test arms; each is consumed by the call it makes fail.
#[derive(Default)]
pub struct ScriptedFaults(Cell<Option<tessera_ui_platform_macos::fault::NativeFault>>);

impl ScriptedFaults {
    pub fn fail_next(&self, fault: tessera_ui_platform_macos::fault::NativeFault) {
        self.0.set(Some(fault));
    }
}

impl tessera_ui_platform_macos::fault::FaultSource for ScriptedFaults {
    fn take(&self, fault: tessera_ui_platform_macos::fault::NativeFault) -> bool {
        (self.0.get() == Some(fault))
            .then(|| self.0.set(None))
            .is_some()
    }
}

/// Slack for the color conversion of a bitmap, in 0..=255 steps.
pub const PIXEL_TOLERANCE: i32 = 3;

/// The pictures of the page: the image views with an image (the sidebar's symbols are image
/// views of a table, left out).
pub fn pictures(view: &NSView, found: &mut Vec<Retained<NSView>>) {
    if view.isHidden() || view.downcast_ref::<NSTableView>().is_some() {
        return;
    }
    if view
        .downcast_ref::<NSImageView>()
        .is_some_and(|image| image.image().is_some())
    {
        found.push(view.retain());
    }
    for child in view.subviews() {
        pictures(&child, found);
    }
}

/// 0..=255 channels of `color`, in the color space of the bitmap it came from.
pub fn channels(color: &NSColor) -> [i32; 3] {
    #[allow(clippy::cast_possible_truncation)]
    [
        color.redComponent(),
        color.greenComponent(),
        color.blueComponent(),
    ]
    .map(|channel| (channel * 255.0).round().clamp(0.0, 255.0) as i32)
}

/// Whether some opaque pixel of `view`, drawn as the window shows it, is the sRGB `wanted`.
pub fn shows(view: &NSView, PreviewColor(r, g, b): PreviewColor) -> bool {
    let bounds = view.bounds();
    let bitmap = view
        .bitmapImageRepForCachingDisplayInRect(bounds)
        .expect("a bitmap for the view");
    view.cacheDisplayInRect_toBitmapImageRep(bounds, &bitmap);
    let unit = |c: u8| f64::from(c) / 255.0;
    let wanted = channels(
        &NSColor::colorWithSRGBRed_green_blue_alpha(unit(r), unit(g), unit(b), 1.0)
            .colorUsingColorSpace(&bitmap.colorSpace())
            .expect("the color in the bitmap's color space"),
    );
    (0..bitmap.pixelsHigh()).any(|y| {
        (0..bitmap.pixelsWide()).any(|x| {
            let pixel = bitmap.colorAtX_y(x, y).expect("a pixel of the bitmap");
            pixel.alphaComponent() > 0.99
                && channels(&pixel)
                    .iter()
                    .zip(wanted)
                    .all(|(found, wanted)| (found - wanted).abs() <= PIXEL_TOLERANCE)
        })
    })
}

/// An invisible, click-through window off screen whose content is `view`, key and front so the
/// keys AppKit delivers reach the view that holds the focus in it.
pub fn window_for(mtm: MainThreadMarker, view: &NSView) -> Retained<NSWindow> {
    let window = other_key_window(mtm);
    window.setContentView(Some(view));
    spin_pooled();
    window
}
