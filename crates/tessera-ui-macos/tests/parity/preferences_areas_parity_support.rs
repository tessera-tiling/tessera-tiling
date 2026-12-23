// SPDX-License-Identifier: GPL-3.0-or-later
use crate::common::placed;
use crate::common::settle;

use std::cell::{Cell, RefCell};
use std::ops::Deref;
use std::rc::Rc;

use objc2::rc::Retained;
use objc2::{MainThreadMarker, msg_send};
use objc2_app_kit::{
    NSAccessibility, NSApplication, NSApplicationActivationPolicy, NSBox, NSButton, NSClipView,
    NSControl, NSControlStateValueOn, NSPopUpButton, NSSwitch, NSTextField, NSView,
    NSWindow,
};
use objc2_foundation::{NSNotification, NSSize, NSString};
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::{
    OpenWindowRow, OpenWindows, PreferencesChange, PreferencesModel, WorkspaceLayoutRow,
};
use tessera_ui::toolkit::layout::TranslationTable;
use tessera_ui::toolkit::names::Measure;
use tessera_ui::PreferencesHost;
use tessera_ui_macos::AppKitRuntimeAdapter;

/// Three areas on two monitors; with `monitors` the areas cannot be moved between: the
/// cards are the monitors, and no tab is left to narrow them.
fn model(monitors: bool) -> PreferencesModel {
    let mut model = crate::common::mac_model(&Localizer::with_locale("en"));
    // The list stays on its area, so a moved window leaves it.
    model.general.follow_space_thrown_windows = false;
    if monitors {
        model
            .general
            .unavailable
            .insert("workspaces.assignments".into(), "Cannot move".into());
    }
    model.monitor_move_targets = vec![(1, "Monitor 1".into()), (2, "Monitor 2".into())];
    model.outputs = vec!["Monitor 1".to_owned(), "Monitor 2".to_owned()];
    model.workspace_layout_rows = (0..3)
        .map(|workspace| WorkspaceLayoutRow {
            workspace,
            name: format!("{}", workspace + 1),
            layout: LayoutId::Tall,
        })
        .collect();
    model
}

/// A window of `app` on the area `area` and the monitor `output`.
fn on_monitor(app: &str, window: u64, area: u32, output: u32) -> OpenWindowRow {
    let mut row = placed(app, window, area);
    if let Some(placement) = row.placement.as_mut() {
        placement.output = Some(output);
    }
    row
}

/// What one case holds: the adapter of the application and whether its model is a session
/// whose areas cannot be moved between. A case builds its own, so none depends on another.
struct Session {
    adapter: AppKitRuntimeAdapter,
    monitors: Rc<Cell<bool>>,
    /// How many of the model's two monitors are plugged in.
    plugged: Rc<Cell<usize>>,
    changes: Rc<RefCell<Vec<PreferencesChange>>>,
}

impl Deref for Session {
    type Target = AppKitRuntimeAdapter;

    fn deref(&self) -> &AppKitRuntimeAdapter {
        &self.adapter
    }
}

/// A session listing two windows of the first monitor on area 0 and one of the second on
/// area 1, accepting every change and moving a window where a change sends it, as the
/// session does before it reports the windows again.
fn session() -> Session {
    let adapter = AppKitRuntimeAdapter::new();
    crate::common::grant(&adapter);
    let monitors = Rc::new(Cell::new(false));
    let read = Rc::clone(&monitors);
    let plugged = Rc::new(Cell::new(2));
    let count = Rc::clone(&plugged);
    let changes = Rc::new(RefCell::new(Vec::new()));
    let recorded = Rc::clone(&changes);
    let windows = Rc::new(RefCell::new(vec![
        on_monitor("Firefox", 1, 0, 1),
        on_monitor("Mail", 2, 0, 1),
        // Its title is its name: the title is the shorter line, and the name must not wrap.
        OpenWindowRow {
            title: Some("Calculadora".into()),
            ..on_monitor("Calculadora", 3, 0, 1)
        },
    ]));
    let listed = Rc::clone(&windows);
    adapter.configure_preferences(
        model(false),
        Rc::new(move || {
            let mut model = model(read.get());
            model.monitor_move_targets.truncate(count.get());
            model.outputs.truncate(count.get());
            model
        }),
        Rc::new(move || OpenWindows::Listed(listed.borrow().clone())),
        None,
        Rc::new(move |change: PreferencesChange| {
            recorded.borrow_mut().push(change.clone());
            if let PreferencesChange::MoveWindowToArea { window, area } = change {
                for row in windows.borrow_mut().iter_mut() {
                    if let Some(placement) = row.placement.as_mut().filter(|p| p.window == window) {
                        placement.area = area;
                        row.workspace = Some(area);
                    }
                }
            }
            Ok(())
        }),
    );
    Session {
        adapter,
        monitors,
        plugged,
        changes,
    }
}

fn text_of(value: Option<Retained<NSString>>) -> String {
    value.map(|value| value.to_string()).unwrap_or_default()
}

/// The first visible view under `view` that satisfies `matches`.
fn find(view: &NSView, matches: &dyn Fn(&NSView) -> bool) -> Option<Retained<NSView>> {
    crate::common::find(view, matches)
}

/// Whether a visible label under `view` shows exactly `wanted`.
fn shows(view: &NSView, wanted: &str) -> bool {
    find(view, &|view: &NSView| {
        view.downcast_ref::<NSTextField>()
            .is_some_and(|field| field.stringValue().to_string() == wanted)
    })
    .is_some()
}

fn click(button: &NSView) {
    let button = button
        .downcast_ref::<NSButton>()
        .expect("a button to click");
    // SAFETY: a button of the page, on the main thread; its action is the page's own.
    unsafe { button.performClick(None) };
}

/// Sends the action of `control` to its target, as AppKit does after the reader's input.
fn send(control: &NSControl) {
    let action = control.action().expect("the control has an action");
    // SAFETY: the action and target are the ones the page wired to this control.
    assert!(unsafe { control.sendAction_to(Some(action), control.target().as_deref()) });
}

/// Whether a view the page draws has an `NSClipView` above it: it scrolls with the page.
fn scrolls(view: &NSView) -> bool {
    // SAFETY: reading the superview of a view of the page, on the main thread.
    std::iter::successors(unsafe { view.superview() }, |parent| unsafe {
        parent.superview()
    })
    .any(|parent| parent.downcast_ref::<NSClipView>().is_some())
}

/// The preferences window open on the Areas page, invisible.
fn present(adapter: &AppKitRuntimeAdapter) -> Retained<NSWindow> {
    let window = crate::common::present_invisibly(
        adapter,
        MainThreadMarker::new().expect("the test owns the main thread"),
        SectionId::Session,
    );
    let minimum = window.contentMinSize();
    window.setContentSize(NSSize::new(minimum.width, 800.0_f64.max(minimum.height)));
    window
}
