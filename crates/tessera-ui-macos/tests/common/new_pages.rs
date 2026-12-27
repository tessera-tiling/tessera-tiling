// SPDX-License-Identifier: GPL-3.0-or-later
//! What the new-pages preference tests share: one `Session` per case (the adapter of the
//! application and the state behind its model), the model every page is built from, and the
//! views walks the page tests use. A case builds its own session, so no case depends on another.
#![allow(dead_code)]

pub use crate::common::find_view as find;
use crate::common::{self, Language, placed};

use std::cell::{Cell, RefCell};
use std::ops::Deref;
use std::rc::Rc;

use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly, Message};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSButton, NSClipView, NSControl, NSPopUpButton,
    NSTextField, NSView, NSWindow,
};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use tessera_core::layout::LayoutId;
use tessera_ui::PreferencesHost;
use tessera_ui::preferences::edit::ControlId;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::{
    ArrangementChoice, McpToolRow, OpenWindowRow, OpenWindows, PreferencesChange, PreferencesModel,
    WorkspaceAssignmentRow, WorkspaceLayoutRow,
};
use tessera_ui_macos::AppKitRuntimeAdapter;

/// What the model and the change sink of one case hold.
pub struct State {
    /// Whether the backend reports native drag tiling, which the Mouse page warns about.
    pub native_tiling: Cell<bool>,
    /// Whether the system has not yet asked for notifications, so the Application page shows its band.
    pub access_band: Cell<bool>,
    /// Whether [`model`] is a session whose areas cannot be moved between: the cards are
    /// the monitors.
    pub monitors: Cell<bool>,
    /// Whether [`model`] remembers a layout per area, so the main pane is saved.
    pub memory: Cell<bool>,
    /// The main pane size the session holds: the last one it accepted.
    pub ratio: Cell<u32>,
    /// The narrowest window the session tiles: the last value it accepted.
    pub min_width: Cell<u32>,
    /// The shortest window the session tiles: the last value it accepted.
    pub min_height: Cell<u32>,
    /// The windows per workspace the session tiles: the last value it accepted.
    pub max_count: Cell<u32>,
    /// How many changes the session accepted.
    pub changes: Cell<u32>,
    /// Changes the session accepted, in order.
    pub reported: RefCell<Vec<PreferencesChange>>,
    /// Whether the session sends the notices through the overlay (the system by default).
    pub overlay: Cell<bool>,
    /// The distances at the screen edges the session holds, when a test sets them.
    pub padding: Cell<Option<tessera_ui::preferences::Margins>>,
    /// Whether the model shows the window count in the notice (the default).
    pub window_count: Cell<bool>,
    /// The arrangement the session was last asked for.
    pub arrangement: Cell<Option<ArrangementChoice>>,
    /// The language the session speaks.
    pub language: Language,
    /// Windows the session reports, following changes to their workspace.
    windows: RefCell<Vec<OpenWindowRow>>,
}

/// What one case holds: the adapter of the application and the state behind its model. A
/// case builds its own, so none depends on another.
pub struct Session {
    pub adapter: AppKitRuntimeAdapter,
    pub state: Rc<State>,
}

impl Session {
    /// Switches the session to `locale`: the open window is rebuilt in it.
    pub fn switch_to(&self, locale: &str) {
        self.state.language.switch_to(&self.adapter, locale);
    }

    /// The localizer of the language the session speaks.
    pub fn localizer(&self) -> tessera_i18n::Localizer {
        self.state.language.localizer()
    }
}

impl State {
    pub fn new() -> Self {
        Self {
            native_tiling: Cell::new(false),
            access_band: Cell::new(false),
            monitors: Cell::new(false),
            memory: Cell::new(false),
            ratio: Cell::new(50),
            min_width: Cell::new(0),
            min_height: Cell::new(0),
            max_count: Cell::new(0),
            changes: Cell::new(0),
            reported: RefCell::new(Vec::new()),
            overlay: Cell::new(false),
            padding: Cell::new(None),
            window_count: Cell::new(true),
            arrangement: Cell::new(None),
            language: Language::new("en"),
            windows: RefCell::new(vec![
                on_monitor("Firefox", 1, 0, 1),
                on_monitor("Mail", 2, 0, 1),
                on_monitor("Calc", 3, 1, 2),
            ]),
        }
    }
}

fn on_monitor(app: &str, window: u64, area: u32, output: u32) -> OpenWindowRow {
    let mut row = placed(app, window, area);
    if let Some(placement) = row.placement.as_mut() {
        placement.output = Some(output);
    }
    row
}

impl Deref for Session {
    type Target = AppKitRuntimeAdapter;

    fn deref(&self) -> &AppKitRuntimeAdapter {
        &self.adapter
    }
}

/// An app id of 104 characters and no space to break at, longer than a line of a rule
/// card at the minimum width.
pub fn long_app() -> String {
    format!("com.example.{}", "x".repeat(92))
}

/// Something on every new page: three areas on two monitors with windows in them, two
/// floating rules (one of [`long_app`]) and three area rules, and the agent's tools listed
/// one by one.
pub fn model(state: &State) -> PreferencesModel {
    let mut model = crate::common::mac_model(&state.language.localizer());
    // macOS draws no "When moving" group. The model marks its switch
    // unavailable, so no page draws it and the search does not list it.
    model.general.unavailable.insert(
        ControlId::FollowThrown.id().to_owned(),
        state
            .language
            .localizer()
            .text("ui-unavailable-follow-space-thrown-windows-macos"),
    );
    if state.monitors.get() {
        model.general.unavailable.insert(
            "workspaces.assignments".into(),
            state
                .language
                .localizer()
                .text("ui-unavailable-workspaces-macos"),
        );
        model.monitor_move_targets = vec![(1, "display-1".into()), (2, "display-2".into())];
    }
    if state.access_band.get() {
        model.general.notification_access =
            tessera_ui::notification::NotificationAccess::NotDetermined;
    }
    if state.native_tiling.get() {
        model.debug.backend = Some(tessera_ui::preferences::BackendFacts {
            id: "macos".to_owned(),
            experimental: false,
            capabilities: vec![(
                tessera_ui::preferences::NATIVE_DRAG_TILING.to_owned(),
                "native",
            )],
        });
    }
    model.outputs = vec!["display-1".to_owned(), "display-2".to_owned()];
    // The session holds the arrangement it was last asked for.
    if let Some(arrangement) = state.arrangement.get() {
        model.arrangement = arrangement;
    }
    model.per_workspace_layouts |= state.memory.get();
    if state.overlay.get() {
        model.general.notification_style = tessera_settings::NotificationStyle::Hud;
    }
    model.general.hud.enables_window_count_hud = state.window_count.get();
    if let Some(padding) = state.padding.get() {
        model.general.screen_padding = padding;
    }
    model.main_pane_ratio_percent = state.ratio.get();
    model.general.window_minimum_width = state.min_width.get();
    model.general.window_minimum_height = state.min_height.get();
    model.general.window_max_count = state.max_count.get();
    model.workspace_layout_rows = (0..3)
        .map(|workspace| WorkspaceLayoutRow {
            workspace,
            name: format!("{}", workspace + 1),
            layout: LayoutId::Tall,
        })
        .collect();
    model.floating.applications = ["firefox".to_owned(), long_app()]
        .into_iter()
        .map(|bundle_id| tessera_settings::FloatingBundle {
            bundle_id,
            window_titles: Vec::new(),
            enabled: true,
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        })
        .collect();
    model.workspace_assignment_rows = [("slack", 1), ("mail", 0), ("editor", 1)]
        .into_iter()
        .map(|(id, workspace)| WorkspaceAssignmentRow {
            enabled: true,
            id: id.to_owned(),
            window_titles: Vec::new(),
            destination: tessera_core::rules::RuleDestination::named(
                tessera_core::model::WorkspaceId::new(workspace),
            ),
        })
        .collect();
    model.general.mcp_enabled = true;
    model.general.mcp_mode = tessera_settings::McpMode::Control;
    model.general.mcp_tools = vec![
        McpToolRow {
            name: "list_windows".to_owned(),
            mutates: false,
        },
        McpToolRow {
            name: "focus_window".to_owned(),
            mutates: true,
        },
    ];
    model.general.mcp_allowed_tools = vec!["list_windows".to_owned()].into();
    model
}

/// The session of the application, its preferences backed by [`model`] and accepting every
/// change; each window it opens speaks the language of the last `switch_to`.
pub fn session() -> Session {
    let state = Rc::new(State::new());
    let adapter = AppKitRuntimeAdapter::new();
    crate::common::grant(&adapter);
    let read = Rc::clone(&state);
    let windows = Rc::clone(&state);
    let sink = Rc::clone(&state);
    adapter.configure_preferences(
        model(&state),
        Rc::new(move || model(&read)),
        Rc::new(move || OpenWindows::Listed(windows.windows.borrow().clone())),
        None,
        Rc::new(move |change: PreferencesChange| {
            sink.changes.set(sink.changes.get() + 1);
            sink.reported.borrow_mut().push(change.clone());
            match change {
                PreferencesChange::SetMainPaneRatio(percent) => sink.ratio.set(percent),
                PreferencesChange::SetArrangement(choice) => {
                    sink.arrangement.set(Some(choice));
                }
                PreferencesChange::SetEnablesWindowCountHud(on) => sink.window_count.set(on),
                PreferencesChange::SetPadding(distance) => {
                    sink.padding.set(Some(tessera_ui::preferences::Margins {
                        top: distance,
                        right: distance,
                        bottom: distance,
                        left: distance,
                    }));
                }
                PreferencesChange::SetPaddingSides {
                    top,
                    right,
                    bottom,
                    left,
                } => sink.padding.set(Some(tessera_ui::preferences::Margins {
                    top,
                    right,
                    bottom,
                    left,
                })),
                PreferencesChange::SetWindowMinimumWidth(width) => sink.min_width.set(width),
                PreferencesChange::SetWindowMinimumHeight(height) => sink.min_height.set(height),
                PreferencesChange::SetWindowMaxCount(count) => sink.max_count.set(count),
                PreferencesChange::SetNotificationStyle(style) => sink
                    .overlay
                    .set(matches!(style, tessera_settings::NotificationStyle::Hud)),
                PreferencesChange::MoveWindowToArea { window, area } => {
                    for row in sink.windows.borrow_mut().iter_mut() {
                        if let Some(placement) = row
                            .placement
                            .as_mut()
                            .filter(|placement| placement.window == window)
                        {
                            placement.area = area;
                            row.workspace = Some(area);
                        }
                    }
                }
                _ => {}
            }
            Ok(())
        }),
    );
    Session { adapter, state }
}

pub fn text_of(value: Option<Retained<objc2_foundation::NSString>>) -> String {
    value.map(|value| value.to_string()).unwrap_or_default()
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

/// Whether an ancestor that clips to its bounds (a row, a stack) hides part of `view`: what
/// it may show is smaller than its own bounds. A clip view only scrolls the view out of
/// sight, so the walk up stops at the document view it scrolls.
pub fn clipped_by_ancestors(view: &NSView) -> bool {
    let bounds = view.bounds();
    let (mut left, mut bottom) = (bounds.origin.x, bounds.origin.y);
    let (mut right, mut top) = (left + bounds.size.width, bottom + bounds.size.height);
    // SAFETY: a plain getter of a view of the window, on the main thread.
    let parent = |view: &NSView| unsafe { view.superview() };
    let mut ancestor = parent(view);
    while let Some(up) = ancestor {
        if up.downcast_ref::<NSClipView>().is_some() {
            break;
        }
        if up.clipsToBounds() {
            let shown = view.convertRect_fromView(up.bounds(), Some(&up));
            left = left.max(shown.origin.x);
            bottom = bottom.max(shown.origin.y);
            right = right.min(shown.origin.x + shown.size.width);
            top = top.min(shown.origin.y + shown.size.height);
        }
        ancestor = parent(&up);
    }
    bounds.size.width - (right - left).max(0.0) > 0.5
        || bounds.size.height - (top - bottom).max(0.0) > 0.5
}

/// Every visible view under `view` that satisfies `matches`.
pub fn find_all(
    view: &NSView,
    matches: &dyn Fn(&NSView) -> bool,
    found: &mut Vec<Retained<NSView>>,
) {
    common::walk(view, &mut |view| {
        if !view.isHiddenOrHasHiddenAncestor() && matches(view) {
            found.push(view.retain());
        }
    });
}
pub fn click(button: &NSView) {
    let button = button
        .downcast_ref::<NSButton>()
        .expect("a button to click");
    // SAFETY: a button of the page, on the main thread; its action is the page's own.
    unsafe { button.performClick(None) };
}
/// The preferences window open on `section`, at its declared minimum width, invisible.
pub fn present(adapter: &AppKitRuntimeAdapter, section: SectionId) -> Retained<NSWindow> {
    let mtm = MainThreadMarker::new().expect("the test owns the main thread");
    let window = crate::common::present(adapter, mtm, section);
    assert_eq!(
        crate::common::shown_windows(mtm).len(),
        1,
        "only the preferences window is on screen"
    );
    let minimum = window.contentMinSize();
    window.setContentSize(NSSize::new(
        minimum.width,
        f64::from(tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.height())
            .max(minimum.height),
    ));
    window
}
/// Whether a text field of `content` shows exactly `text`.
pub fn shows_text(content: &NSView, text: &str) -> bool {
    find(content, &|view: &NSView| {
        view.downcast_ref::<NSTextField>()
            .is_some_and(|field| field.stringValue().to_string() == text)
    })
    .is_some()
}

/// The card of the page (`TesseraPrefsCardView`) that holds `view`.
pub fn card_of(view: &NSView) -> Option<Retained<NSView>> {
    // SAFETY: a plain getter of a view of the window, on the main thread.
    let parent = |view: &NSView| unsafe { view.superview() };
    let mut up = parent(view);
    while let Some(ancestor) = up {
        if ancestor.class().name().to_bytes() == b"TesseraPrefsCardView" {
            return Some(ancestor);
        }
        up = parent(&ancestor);
    }
    None
}

/// A named case: it gets a session of its own.
pub type Case = (&'static str, fn(&Session));

/// Runs `cases` the way libtest does: those whose name contains a sub-case filter (all
/// when none), each on its own session and in its own autorelease pool; then, when nothing
/// was filtered, once more in reverse order, so the order is shown not to matter. Fails when
/// a window is left open.
pub fn run(cases: &[Case]) {
    let mtm = MainThreadMarker::new().expect("runner must own the main thread");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let filters = tessera_backend_test_support::runner::sub_filters();
    let chosen: Vec<&Case> = cases
        .iter()
        .filter(|(name, _)| filters.is_empty() || filters.iter().any(|f| name.contains(f.as_str())))
        .collect();
    let passes = if filters.is_empty() { 2 } else { 1 };
    for pass in 0..passes {
        let ordered: Vec<_> = if pass == 0 {
            chosen.clone()
        } else {
            chosen.iter().rev().copied().collect()
        };
        for (name, run) in ordered {
            // The runner never returns to a run loop that would drain the main thread's pool:
            // without one per test, what AppKit autoreleases while a page is built (views,
            // constraints, SwiftUI graphs behind buttons) piles up to ~2 GB until
            // AttributeGraph aborts ("precondition failure: exhausted data space").
            objc2::rc::autoreleasepool(|_| run(&session()));
            let order = if pass == 0 { "" } else { " (reversed)" };
            println!("test {name}{order} ... ok");
        }
    }
    let open: Vec<String> = app
        .windows()
        .iter()
        .filter(|window| window.isVisible())
        .map(|window| format!("{} {:?}", window.title(), window.frame()))
        .collect();
    assert!(
        open.is_empty(),
        "every window is closed at the end: {open:?}"
    );
}
