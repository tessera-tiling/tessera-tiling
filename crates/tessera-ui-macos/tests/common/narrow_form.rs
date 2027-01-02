// SPDX-License-Identifier: GPL-3.0-or-later
//! What the narrow-window preference tests share: the model every page is built from, the
//! adapter told a narrower work area, the walks over the live AppKit views and the case runner.
#![allow(dead_code)]

use crate::common::settle;
use crate::common::spin;
use std::rc::Rc;

use objc2::rc::Retained;
use objc2::{MainThreadMarker, Message};
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSView, NSWindow};
use objc2_foundation::{NSObjectProtocol, NSRect, NSSize};
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::{
    Margins, OpenWindowRow, OpenWindows, PreferencesChange, PreferencesModel, WindowPlacement,
    WorkspaceAssignmentRow, WorkspaceLayoutRow,
};
use tessera_ui::{ActionBus, PreferencesHost};
use tessera_ui_macos::AppKitRuntimeAdapter;

/// A compact window: under [`COMPACT_WIDTH`], over what any page needs.
pub const COMPACT: u32 = 640;

/// So narrow that a card needs the compact minimum (140 pt) to share a line.
pub const TIGHT: u32 = 400;

pub const HEIGHT: f64 = 780.0;

pub fn long_titled(app: &str, window: u64, area: u32) -> OpenWindowRow {
    OpenWindowRow {
        identity: Default::default(),
        app_name: None,
        size: None,
        app: app.to_owned(),
        instance: app.to_lowercase(),
        title: Some(format!("{app} window with a title")),
        placement: Some(WindowPlacement {
            output: Some(area),
            state: tessera_ui::preferences::PlacementState::Tiled,
            ..WindowPlacement::new(tessera_core::layout::WindowId::new(window), area)
        }),
        workspace: Some(area),
    }
}

pub fn model() -> PreferencesModel {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.outputs = vec!["DP-1".to_owned(), "HDMI-1".to_owned(), "eDP-1".to_owned()];
    model.monitor_move_targets = model
        .outputs
        .iter()
        .enumerate()
        .map(|(index, name)| (u32::try_from(index).expect("three outputs"), name.clone()))
        .collect();
    model.arrangement = tessera_ui::preferences::ArrangementChoice::IndependentPerOutput;
    model.per_workspace_layouts = true;
    model.workspace_layout_rows = (0..3)
        .map(|workspace| WorkspaceLayoutRow {
            workspace,
            name: format!("{}", workspace + 1),
            layout: LayoutId::Tall,
        })
        .collect();
    model.floating.applications = ["firefox".to_owned()]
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
    model.workspace_assignment_rows = [("slack", 1), ("mail", 0)]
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
    // The four sides differ: "Adjust each side" starts on.
    model.general.screen_padding = Margins {
        top: 4,
        right: 8,
        bottom: 12,
        left: 16,
    };
    model
}

pub fn configure(adapter: &AppKitRuntimeAdapter, build: fn() -> PreferencesModel) {
    crate::common::grant(adapter);
    adapter.configure_preferences(
        build(),
        Rc::new(build),
        Rc::new(|| {
            OpenWindows::Listed(vec![
                long_titled("Firefox", 1, 0),
                long_titled("Mail", 2, 0),
                long_titled("Calc", 3, 1),
            ])
        }),
        None,
        Rc::new(|_: PreferencesChange| Ok(())),
    );
}

pub fn adapter() -> AppKitRuntimeAdapter {
    let adapter = AppKitRuntimeAdapter::new();
    configure(&adapter, model);
    adapter
}

/// One monitor: the table has a single column.
pub fn single_monitor_model() -> PreferencesModel {
    let mut model = model();
    model.outputs.truncate(1);
    model.monitor_move_targets.truncate(1);
    model
}

/// Opens `section` on a work area `width` wide and returns the window, invisible to the
/// session and laid out.
pub fn open(adapter: &AppKitRuntimeAdapter, width: u32, section: SectionId) -> Retained<NSWindow> {
    adapter.set_work_area_width_for_test(Some(width));
    let asked = crate::common::activations();
    adapter.activate_action(&preferences_page_action(section));
    assert!(
        crate::common::activations() > asked,
        "the window that the user asks for does not ask to come forward"
    );
    let app = NSApplication::sharedApplication(MainThreadMarker::new().expect("main"));
    let window = app
        .windows()
        .into_iter()
        .find(|window| window.isVisible())
        .expect("the preferences window is on screen");
    window.setAlphaValue(0.0);
    window.setIgnoresMouseEvents(true);
    window.setContentSize(NSSize::new(f64::from(width), HEIGHT));
    settle(&window);
    assert!(!app.isActive(), "the test took the focus of the Mac");
    window
}

pub fn close(window: &NSWindow) {
    window.close();
    spin();
}

/// Whether `view` is of the class `name` or of a subclass of it: AppKit gives a switch or
/// a pop-up a private class of its own.
pub fn is_kind(view: &NSView, name: &str) -> bool {
    std::ffi::CString::new(name)
        .ok()
        .and_then(|name| objc2::runtime::AnyClass::get(&name))
        .is_some_and(|class| view.isKindOfClass(class))
}

pub fn all_of_class(view: &NSView, name: &str, out: &mut Vec<Retained<NSView>>) {
    if is_kind(view, name) {
        out.push(view.retain());
    }
    for child in view.subviews() {
        all_of_class(&child, name, out);
    }
}

pub fn found(window: &NSWindow, class: &str) -> Vec<Retained<NSView>> {
    let content = window.contentView().expect("content");
    let mut out = Vec::new();
    all_of_class(&content, class, &mut out);
    out
}

/// The rectangle of `view` in window coordinates (the origin is the bottom left).
pub fn rect(view: &NSView) -> NSRect {
    view.convertRect_toView(view.bounds(), None)
}

pub fn superview(view: &NSView) -> Option<Retained<NSView>> {
    // SAFETY: a plain getter of a view of the window, on the main thread.
    unsafe { objc2::msg_send![view, superview] }
}

pub fn sidebar_collapsed(window: &NSWindow) -> bool {
    let split = window
        .contentViewController()
        .expect("the window has a controller")
        .downcast::<objc2_app_kit::NSSplitViewController>()
        .expect("the window is a split view");
    split.splitViewItems().len() == 1
}

pub trait MaxY {
    fn max_y(&self) -> f64;
}

impl MaxY for NSRect {
    fn max_y(&self) -> f64 {
        self.origin.y + self.size.height
    }
}

/// A named case: it gets the adapter of the run and returns what it found broken.
pub type Case = (&'static str, fn(&AppKitRuntimeAdapter) -> Vec<String>);

/// Runs `cases` the way libtest does: those whose name contains a sub-case filter (all
/// when none), in English on the one adapter of the run, as the single runner did.
pub fn run(cases: &[Case]) {
    let mtm = MainThreadMarker::new().expect("runner must own the main thread");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let filters = tessera_backend_test_support::runner::sub_filters();
    let adapter = adapter();
    let mut failures = Vec::new();
    for (name, run) in cases {
        if !filters.is_empty() && !filters.iter().any(|f| name.contains(f.as_str())) {
            continue;
        }
        let found = run(&adapter);
        if found.is_empty() {
            println!("test {name} ... ok");
        } else {
            println!("test {name} ... FAILED");
            failures.push(format!("{name}:\n  {}", found.join("\n  ")));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
