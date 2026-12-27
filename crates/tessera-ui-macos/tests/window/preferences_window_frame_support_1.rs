// SPDX-License-Identifier: GPL-3.0-or-later
use crate::common::Language;
use crate::common::settle;
use crate::common::spin;
use std::cell::Cell;
use std::ops::Deref;
use std::rc::Rc;

use crate::common::{on_screen_when_activated, policy_when_ordered_front};
use objc2::rc::Retained;
use objc2::{MainThreadMarker, Message, msg_send};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSButton, NSControlSize, NSEventMask,
    NSLayoutConstraintOrientation, NSSplitViewController, NSSwitch, NSTextField, NSView, NSWindow,
};
use objc2_foundation::{NSDate, NSDefaultRunLoopMode, NSRect, NSSize};
use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::pages::layouts_state::LayoutsPageState;
use tessera_ui::preferences::pages::shell::shell;
use tessera_ui::preferences::{
    OpenWindowRow, OpenWindows, PreferencesChange, PreferencesModel, WindowPlacement,
    WorkspaceAssignmentRow, WorkspaceLayoutRow,
};
use tessera_ui::toolkit::component::{NodeKind, Tree};
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::{Direction, Viewport, solve};
use tessera_ui::toolkit::layout::{Size, TranslationTable, WindowSpec};
use tessera_ui::toolkit::names::{Measure, Spacing};
use tessera_ui::view_model::{PreferencesDraft, UiModel};
use tessera_ui::{ActionBus, AppLifecycle, PreferencesHost};
use tessera_ui_macos::AppKitRuntimeAdapter;
use tessera_ui_macos::profile::AppKitProfile;
use tessera_ui_tables::macos::AppKitTable;

/// The work area the adapter is told: the window then opens at the same width whichever display
/// has focus, since `mainScreen` follows the key window and changes during a run.
const WORK_AREA_WIDTH: u32 = WindowSpec::PREFERENCES.width();

/// The fixed content width: what the core's `WindowSpec::fit` gives the window on the work area
/// the adapter is told ([`WORK_AREA_WIDTH`]).
fn fixed_width() -> f64 {
    let spec = WindowSpec::PREFERENCES;
    f64::from(
        spec.fit(Size {
            width: WORK_AREA_WIDTH,
            height: spec.height(),
        })
        .width,
    )
}

use objc2_app_kit::NSLayoutPriorityWindowSizeStayPut as STAY_PUT;
/// The sidebar width the diagnostic assumes: the one the table names. The sidebar is
/// measured, not fixed.
fn sidebar_estimate() -> f64 {
    f64::from(AppKitTable.metric(Measure::SidebarWidth))
}
/// The page margins the diagnostic takes off the window width.
fn page_margins() -> f64 {
    f64::from(2 * AppKitTable.spacing(Spacing::Page))
}

/// What one case holds: the adapter of the application and whether the session reports the
/// second, larger batch of open windows (windows opened while the preferences window was
/// up). A case builds its own, so none depends on another.
struct Session {
    adapter: AppKitRuntimeAdapter,
    more_windows: Rc<Cell<bool>>,
    language: Language,
}

impl Session {
    /// Switches the session to `locale`: the open window is rebuilt in it.
    fn switch_to(&self, locale: &str) {
        self.language.switch_to(&self.adapter, locale);
    }

    fn localizer(&self) -> Localizer {
        self.language.localizer()
    }
}

impl Deref for Session {
    type Target = AppKitRuntimeAdapter;

    fn deref(&self) -> &AppKitRuntimeAdapter {
        &self.adapter
    }
}

const APPS: [(&str, &str); 12] = [
    (
        "com.microsoft.VSCode",
        "preferences_window_frame.rs — tessera — Visual Studio Code — Restricted Mode",
    ),
    (
        "org.mozilla.firefox",
        "Auto Layout Guide: Working with Scroll Views — Apple Developer Documentation — Mozilla Firefox Private Browsing",
    ),
    (
        "com.apple.mail",
        "Re: [tessera] Preferences window does not accept less than 1157 points (#4821) — Inbox — user@example.com",
    ),
    (
        "com.tinyspeck.slackmacgap",
        "#tessera-development-and-release-coordination (Channel) - Example Workspace - Slack",
    ),
    (
        "com.jetbrains.intellij.ultimate-edition-early-access-preview",
        "tessera – crates/tessera-ui-macos/src/prefs_native.rs [tessera-ui-macos]",
    ),
    (
        "com.apple.finder",
        "Capturas de tela de comparação das Preferências",
    ),
    ("com.apple.calculator", "Calculadora"),
    (
        "com.googlecode.iterm2",
        "user@host: ~/projects/tessera/crates/tessera-ui-macos (cargo test --no-run)",
    ),
    (
        "com.apple.Preview",
        "comparison-dark-theme-narrow-window.pdf — Page 12 of 48",
    ),
    (
        "net.whatsapp.WhatsApp",
        "WhatsApp — Grupo da família e amigos do trabalho que conversam sobre tudo",
    ),
    (
        "com.spotify.client",
        "Johann Sebastian Bach — Brandenburgisches Konzert Nr. 3 in G-Dur, BWV 1048: I. Allegro",
    ),
    (
        "com.apple.systempreferences",
        "Datenschutz & Sicherheit — Bedienungshilfen — Systemeinstellungen",
    ),
];

/// The windows the session reports: the first eight apps, then all twelve twice over
/// when `more` is set, spread over three areas on three monitors.
fn open_windows(more: bool) -> OpenWindows {
    let count = if more { 24 } else { 8 };
    OpenWindows::Listed(
        (0..count)
            .map(|index| {
                let (app, title) = APPS[index % APPS.len()];
                let area = u32::try_from(index % 3).expect("three areas");
                OpenWindowRow {
                    identity: Default::default(),
                    app_name: None,
                    size: None,
                    app: app.to_owned(),
                    instance: app.to_lowercase(),
                    title: Some(format!("{title} ({index})")),
                    placement: Some(WindowPlacement {
                        output: Some(area),
                        state: if index % 5 == 0 {
                            tessera_ui::preferences::PlacementState::Floating
                        } else {
                            tessera_ui::preferences::PlacementState::Tiled
                        },
                        ..WindowPlacement::new(
                            tessera_core::layout::WindowId::new(
                                u64::try_from(index + 1).expect("a window id"),
                            ),
                            area,
                        )
                    }),
                    workspace: Some(area),
                }
            })
            .collect(),
    )
}

/// Three monitors with long connector names, three areas, fourteen rules with long ids
/// and window titles, and the agent's tools.
fn model(language: &Language) -> PreferencesModel {
    let mut model = crate::common::mac_model(&language.localizer());
    model.outputs = vec![
        "DELL U2723QE (DisplayPort-1, 3840x2160 @ 60 Hz)".to_owned(),
        "LG HDR 4K (HDMI-1, 3840x2160 @ 60 Hz)".to_owned(),
        "Built-in Liquid Retina XDR Display".to_owned(),
    ];
    model.monitor_move_targets = model
        .outputs
        .iter()
        .enumerate()
        .map(|(index, name)| (u32::try_from(index).expect("three outputs"), name.clone()))
        .collect();
    model.workspace_layout_rows = (0..3)
        .map(|workspace| WorkspaceLayoutRow {
            workspace,
            name: format!("{}", workspace + 1),
            layout: tessera_core::layout::LayoutId::Tall,
        })
        .collect();
    model.floating.applications = APPS
        .iter()
        .map(|(app, title)| tessera_settings::FloatingBundle {
            bundle_id: (*app).to_owned(),
            window_titles: vec![(*title).to_owned()],
            enabled: true,
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        })
        .chain([tessera_settings::FloatingBundle {
            bundle_id: format!("com.example.{}", "x".repeat(92)),
            window_titles: Vec::new(),
            enabled: false,
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        }])
        .collect();
    model.workspace_assignment_rows = APPS
        .iter()
        .take(6)
        .enumerate()
        .map(|(index, (app, title))| WorkspaceAssignmentRow {
            enabled: true,
            id: (*app).to_owned(),
            window_titles: vec![(*title).to_owned()],
            destination: tessera_core::rules::RuleDestination::named(tessera_core::model::WorkspaceId::new(u32::try_from(index % 3).expect("three areas"))),
        })
        .collect();
    model.general.mcp_enabled = true;
    model.general.mcp_mode = tessera_settings::McpMode::Control;
    model
}

fn session() -> Session {
    let adapter = AppKitRuntimeAdapter::new();
    crate::common::grant(&adapter);
    adapter.set_work_area_width_for_test(Some(WORK_AREA_WIDTH));
    let more_windows = Rc::new(Cell::new(false));
    let read = Rc::clone(&more_windows);
    let language = Language::new("en");
    adapter.configure_preferences(
        model(&language),
        Rc::new({
            let language = language.clone();
            move || model(&language)
        }),
        Rc::new(move || open_windows(read.get())),
        None,
        Rc::new(|_: PreferencesChange| Ok(())),
    );
    Session {
        adapter,
        more_windows,
        language,
    }
}

/// Runs the application's event queue for `seconds`: AppKit makes a window key only when its
/// activation events pass through `sendEvent`, which a bare run loop never calls.
fn pump_events(app: &NSApplication, seconds: f64) {
    let until = NSDate::dateWithTimeIntervalSinceNow(seconds);
    // SAFETY: the default run-loop mode name is a valid static string.
    let mode = unsafe { NSDefaultRunLoopMode };
    while let Some(event) = app.nextEventMatchingMask_untilDate_inMode_dequeue(
        NSEventMask::Any,
        Some(&until),
        mode,
        true,
    ) {
        app.sendEvent(&event);
    }
}

/// The one visible window, made invisible to the session before it is ever drawn.
fn visible_window(app: &NSApplication) -> Retained<NSWindow> {
    let mut open = app
        .windows()
        .into_iter()
        .filter(|window| window.isVisible());
    let window = open.next().expect("the preferences window is on screen");
    assert!(
        open.next().is_none(),
        "only the preferences window is on screen"
    );
    window.setAlphaValue(0.0);
    window.setIgnoresMouseEvents(true);
    window
}

fn show(adapter: &AppKitRuntimeAdapter, section: SectionId) {
    adapter.activate_action(&preferences_page_action(section));
    let failures = adapter.take_failures();
    assert!(
        failures.is_empty(),
        "{section:?} did not open: {failures:?}"
    );
}

/// The class of `view` and the length of its text: the diagnostics never print a text.
fn describe(view: &NSView) -> String {
    let class = view.class().name().to_string_lossy().into_owned();
    let shown = if let Some(button) = view.downcast_ref::<NSButton>() {
        button.title().length()
    } else if let Some(text) = view.downcast_ref::<NSTextField>() {
        text.stringValue().length()
    } else {
        0
    };
    format!("{class} ({shown} characters)")
}

fn superview(view: &NSView) -> Option<Retained<NSView>> {
    // SAFETY: a plain getter of a view of the window, on the main thread.
    unsafe { msg_send![view, superview] }
}

/// `view`'s class and that of its ancestors up to the window's content view.
fn chain(view: &NSView) -> String {
    let mut links = Vec::new();
    let mut up = superview(view);
    while let Some(parent) = up {
        links.push(parent.class().name().to_string_lossy().into_owned());
        up = superview(&parent);
    }
    links.join(" < ")
}

/// The views under `root` that hold the window wider than `limit`: a horizontal
/// compression resistance above [`STAY_PUT`] on an intrinsic width over `limit`. Hidden
/// views count: their constraints stay active.
fn wide_views(root: &NSView, limit: f64, out: &mut Vec<String>) {
    let intrinsic = root.intrinsicContentSize().width;
    let resistance = root.contentCompressionResistancePriorityForOrientation(
        NSLayoutConstraintOrientation::Horizontal,
    );
    if intrinsic > limit && resistance > STAY_PUT {
        let fitting = root.fittingSize().width;
        out.push(format!(
            "{} intrinsic {intrinsic:.0} (resistance {resistance}) fitting {fitting:.0} \
                 frame {:.0} hidden {} in {}",
            describe(root),
            root.frame().size.width,
            root.isHiddenOrHasHiddenAncestor(),
            chain(root)
        ));
    }
    for child in root.subviews() {
        wide_views(&child, limit, out);
    }
}

/// What holds `window` wider than [`fixed_width`]: the wide views of the whole frame
/// (title bar accessories included) and the content view's horizontal constraints above
/// [`STAY_PUT`].
fn why_wide(window: &NSWindow) -> String {
    let content = window.contentView().expect("the window has content");
    let mut out = Vec::new();
    let frame = superview(&content).unwrap_or_else(|| content.clone());
    // The detail column is the fixed width less the sidebar and the page margins.
    wide_views(
        &frame,
        fixed_width() - sidebar_estimate() - page_margins(),
        &mut out,
    );
    let constraints =
        content.constraintsAffectingLayoutForOrientation(NSLayoutConstraintOrientation::Horizontal);
    for constraint in constraints.iter() {
        if constraint.priority() > STAY_PUT {
            out.push(format!("constraint {constraint:?}"));
        }
    }
    out.join("\n    ")
}

fn content_size(window: &NSWindow) -> NSSize {
    window
        .contentView()
        .expect("the window has content")
        .frame()
        .size
}

/// Whether the sidebar of `window` is folded away.
fn sidebar_collapsed(window: &NSWindow) -> bool {
    let split = window
        .contentViewController()
        .expect("the window has a controller")
        .downcast::<NSSplitViewController>()
        .expect("the window is a split view");
    split.splitViewItems().objectAtIndex(0).isCollapsed()
}

/// The first view under `view` of the Objective-C class `name`.
fn find_class(view: &NSView, name: &str) -> Option<Retained<NSView>> {
    if view.class().name().to_str() == Ok(name) {
        return Some(view.retain());
    }
    view.subviews()
        .iter()
        .find_map(|child| find_class(&child, name))
}

/// The first visible view of `class` under `view`, in view order.
fn first_shown(view: &NSView, class: &str) -> Option<Retained<NSView>> {
    if view.isHidden() {
        return None;
    }
    if view.class().name().to_str() == Ok(class) {
        return Some(view.retain());
    }
    view.subviews()
        .iter()
        .find_map(|child| first_shown(&child, class))
}

/// The frames the core's solver gives the cycle list and the card of the layout shown, at
/// `width`, in the wide form: x and width, from the left edge of the page column. The page
/// sits in the content node the shell declares, with its pad and its widest column, as the
/// window shows it.
fn solved_split(session: &Session, width: u32) -> ((u32, u32), (u32, u32)) {
    let localizer = Rc::new(session.localizer());
    let preferences = model(&session.language);
    let drawn = preferences.drawn;
    let locale = localizer.locale().to_owned();
    let shell = shell(|_| true, SectionId::Layouts, None);
    let mut wrapper = shell
        .nodes()
        .find(|node| node.kind == NodeKind::Page)
        .expect("the shell declares the content of the page")
        .clone();
    let content = wrapper.id.clone();
    let state = LayoutsPageState::<AppKitProfile>::new(
        content.clone(),
        Rc::clone(&localizer),
        Box::new(move || {
            let mut ui = UiModel::for_locale(&locale);
            ui.preferences = preferences.clone();
            PreferencesDraft::from_model(ui)
        }),
    )
    .expect("the Layouts page builds");
    wrapper.children.push(state.tree().root().clone());
    let tree = Tree::new(wrapper).expect("the page nests under its content");
    let gallery = tree
        .nodes()
        .find(|node| node.anchor.as_deref() == Some("layouts.gallery"))
        .expect("the page declares the cycle");
    // The list stands in one column of the split and the card in the other.
    let holder = |id: &NodeId| {
        tree.nodes()
            .find(|node| node.children.iter().any(|child| child.id == *id))
    };
    let detail = holder(&gallery.id)
        .and_then(|cycle| holder(&cycle.id))
        .and_then(|split| {
            split
                .children
                .iter()
                .flat_map(|column| &column.children)
                .find(|child| child.kind == NodeKind::Card)
        })
        .expect("the cycle shares its split with the card of the layout shown");
    let frames = solve(
        &tree,
        &AppKitTable,
        Viewport {
            size: Size {
                width,
                height: 3_000,
            },
            compact: false,
        },
        Direction::Ltr,
        &drawn,
        // The split shares its width between two parts: no measure moves a column.
        |_, _| Size {
            width: 0,
            height: 20,
        },
    );
    let rect = |id: &NodeId| {
        frames
            .iter()
            .find(|frame| frame.id == *id)
            .expect("the solver places the node")
            .rect
    };
    let left = rect(&content).x;
    let (list, card) = (rect(&gallery.id), rect(&detail.id));
    ((list.x - left, list.width), (card.x - left, card.width))
}

/// Whether the Layouts page stands the cycle list and the card of the layout shown side by
/// side as the core's solver places them: the list left of the card, no overlap, both inside
/// the window, each at the x and width the solver gives it, within a point.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn layouts_side_by_side(session: &Session, window: &NSWindow) -> Result<(), String> {
    let content = window.contentView().expect("the window has content");
    let page = first_shown(&content, "TesseraPrefsPageView").ok_or("no page view")?;
    // The list is the stack that holds its scrolled rows and its sticky row.
    let list = first_shown(&page, "NSScrollView")
        .and_then(|rows| superview(&rows))
        .ok_or("the cycle list has no view")?;
    fn detail_card(view: &NSView, list: &NSView) -> Option<Retained<NSView>> {
        if view.isHidden() {
            return None;
        }
        if view.class().name().to_str() == Ok("TesseraPrefsCardView")
            && !std::ptr::eq(view, list)
            && !list.isDescendantOf(view)
        {
            return Some(view.retain());
        }
        view.subviews()
            .iter()
            .find_map(|child| detail_card(&child, list))
    }
    let card = detail_card(&page, &list).ok_or("the detail card has no view")?;
    let width = page.bounds().size.width.round() as u32;
    // The column of the page keeps the width the table gives between the page margins and is
    // centred in the page: the solver places the cards in the room of that column.
    let column = width.min(
        AppKitTable.metric(Measure::PageColumnMaxWidth) + 2 * AppKitTable.spacing(Spacing::Page),
    );
    let side = (width - column) / 2;
    let (mut solved_list, mut solved_card) = solved_split(session, column);
    solved_list.0 += side;
    solved_card.0 += side;
    if solved_list.0 + solved_list.1 > solved_card.0 {
        return Err(format!(
            "the solver puts the list {solved_list:?} over the card {solved_card:?}"
        ));
    }
    let in_page = |view: &NSView| view.convertRect_toView(view.bounds(), Some(&page));
    let in_window = |view: &NSView| view.convertRect_toView(view.bounds(), Some(&content));
    let (list_at, card_at) = (in_page(&list), in_page(&card));
    let near = |rect: NSRect, (x, w): (u32, u32)| {
        (rect.origin.x - f64::from(x)).abs() <= 1.0 && (rect.size.width - f64::from(w)).abs() <= 1.0
    };
    let (list_win, card_win) = (in_window(&list), in_window(&card));
    let inside = |rect: NSRect| {
        rect.origin.x >= -0.5 && rect.origin.x + rect.size.width <= content.frame().size.width + 0.5
    };
    let beside = list_win.origin.x + list_win.size.width <= card_win.origin.x + 0.5
        && list_win.origin.y < card_win.origin.y + card_win.size.height
        && card_win.origin.y < list_win.origin.y + list_win.size.height;
    if near(list_at, solved_list)
        && near(card_at, solved_card)
        && beside
        && inside(list_win)
        && inside(card_win)
    {
        Ok(())
    } else {
        Err(format!(
            "page {width} pt; solver list (x, w) {solved_list:?}, card {solved_card:?}; \
                 mac list {list_at:?}, card {card_at:?}"
        ))
    }
}

/// Runs one step in its own autorelease pool. No run loop drains the main thread's pool
/// while a case runs. Without a pool per step, each view that AppKit autoreleases during a
/// page build or a layout pass stays alive until the case ends: gigabytes in the cases
/// that lay a window out hundreds of times.
fn pooled<R>(step: impl FnOnce() -> R) -> R {
    objc2::rc::autoreleasepool(|_| step())
}

/// Draws the window as the screen would: layout and display until nothing is left to do.
fn draw(window: &NSWindow) {
    settle(window);
    window.displayIfNeeded();
    settle(window);
}

/// Every view of the class `name` under `view`.
fn all_of_class(view: &NSView, name: &str, out: &mut Vec<Retained<NSView>>) {
    if view.class().name().to_str() == Ok(name) {
        out.push(view.retain());
    }
    for child in view.subviews() {
        all_of_class(&child, name, out);
    }
}
