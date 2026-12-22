// SPDX-License-Identifier: GPL-3.0-or-later
//! The Preferences window shows the state the core holds (`ShellState`): the page it opens on,
//! the sidebar row selected, whether it is narrow. The library tells the core what the reader
//! did (a page opened, the width it fitted) and keeps no page or form of its own.
//!
//! `harness = false`: the window is `NSView`s that only exist on the process main thread. It
//! is made transparent and click-through before the run loop can draw it. Needs a macOS
//! session with a window server. A name on the command line runs only the cases it matches.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use crate::common::{first_of, spin_for};
    use crate::narrow_form::{COMPACT, Case, close, open, run};

    use std::cell::Cell;
    use std::rc::Rc;
    use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
    use tessera_ui::preferences::pages::nav;
    use tessera_ui::preferences::pages::shell_state::OPENING_PAGE;

    use tessera_ui::PreferencesHost;
    use tessera_ui::preferences::OpenWindows;
    use tessera_ui::preferences::pages::permission::PermissionProbe;
    use tessera_ui::{
        ActionBus, PERMISSIONS_ACTION, PREFERENCES_ACTION, PREFERENCES_RELOADED_ACTION,
    };
    use tessera_ui_macos::{AppKitRuntimeAdapter, shell_for_test};

    /// A wide work area: the window is not narrow.
    const WIDE: u32 = 1200;

    /// A page opened in the window is the page the core's state shows, and its sidebar row is
    /// the row the core names as selected.
    fn an_opened_page_is_the_page_of_the_core_state(adapter: &AppKitRuntimeAdapter) -> Vec<String> {
        let mut broken = Vec::new();
        let window = open(adapter, WIDE, SectionId::Rules);
        let Some(shell) = shell_for_test() else {
            close(&window);
            return vec!["the open window holds no ShellState".to_owned()];
        };
        if shell.shown() != SectionId::Rules {
            broken.push(format!(
                "opened on Rules, the core shows {:?}",
                shell.shown()
            ));
        }
        adapter.activate_action(&preferences_page_action(SectionId::Mouse));
        if shell.shown() != SectionId::Mouse {
            broken.push(format!(
                "Mouse asked for, the core shows {:?}",
                shell.shown()
            ));
        }
        if shell.selected_nav_row() != nav::item_id(SectionId::Mouse) {
            broken.push(format!(
                "the selected row is {:?}",
                shell.selected_nav_row()
            ));
        }
        close(&window);
        broken
    }

    /// A window the reader closed opens on the core's opening page again; the same state
    /// carries a language or reload rebuild of a window still open.
    fn a_closed_window_opens_on_the_opening_page_and_a_rebuild_keeps_the_page(
        adapter: &AppKitRuntimeAdapter,
    ) -> Vec<String> {
        let mut broken = Vec::new();
        let window = open(adapter, WIDE, SectionId::Rules);
        adapter.activate_action(PREFERENCES_RELOADED_ACTION);
        match shell_for_test() {
            Some(shell) if shell.shown() == SectionId::Rules => {}
            Some(shell) => broken.push(format!("a reload shows {:?}, not Rules", shell.shown())),
            None => broken.push("the rebuilt window holds no ShellState".to_owned()),
        }
        close(&window);
        spin_for(0.3);
        adapter.activate_action(PREFERENCES_ACTION);
        match shell_for_test() {
            Some(shell) if shell.shown() == OPENING_PAGE => {}
            Some(shell) => broken.push(format!(
                "a reopened window shows {:?}, not {OPENING_PAGE:?}",
                shell.shown()
            )),
            None => broken.push("the reopened window holds no ShellState".to_owned()),
        }
        for window in objc2_app_kit::NSApplication::sharedApplication(
            objc2::MainThreadMarker::new().expect("main"),
        )
        .windows()
        {
            window.close();
        }
        spin_for(0.3);
        broken
    }

    /// The width the library reports is what makes the core's state narrow.
    fn the_core_state_is_narrow_at_the_compact_width(
        adapter: &AppKitRuntimeAdapter,
    ) -> Vec<String> {
        let mut broken = Vec::new();
        for (width, narrow) in [(COMPACT, true), (WIDE, false)] {
            let window = open(adapter, width, SectionId::Spacing);
            match shell_for_test() {
                Some(shell) if shell.narrow() == narrow => {}
                Some(shell) => broken.push(format!(
                    "a {width} pt work area: narrow is {}, wanted {narrow}",
                    shell.narrow()
                )),
                None => broken.push("the window holds no ShellState".to_owned()),
            }
            close(&window);
            spin_for(0.3);
        }
        broken
    }

    /// The Accessibility grant, missing.
    struct Missing;

    impl PermissionProbe for Missing {
        fn is_trusted(&self) -> bool {
            false
        }
        fn is_trusted_prompting(&self) -> bool {
            false
        }
    }

    /// A held grant lists no permissions row in the core's state, and asking for the page
    /// leaves the page shown.
    fn a_held_grant_lists_no_permissions_row(adapter: &AppKitRuntimeAdapter) -> Vec<String> {
        let mut broken = Vec::new();
        let window = open(adapter, WIDE, SectionId::Rules);
        match shell_for_test() {
            Some(shell) => {
                if shell.permission_row().is_some() {
                    broken.push("the permissions row is listed while the grant is held".to_owned());
                }
                adapter.activate_action(PERMISSIONS_ACTION);
                if shell.permission_open() || shell.shown() != SectionId::Rules {
                    broken.push("the unlisted permissions page opened".to_owned());
                }
            }
            None => broken.push("the open window holds no ShellState".to_owned()),
        }
        close(&window);
        broken
    }

    /// A missing grant lists the row in the core's state; the page opens as that state's row and
    /// a section opened after it closes the page again.
    fn a_missing_grant_lists_the_permissions_row_the_core_opens(
        _: &AppKitRuntimeAdapter,
    ) -> Vec<String> {
        let mut broken = Vec::new();
        let adapter = AppKitRuntimeAdapter::new();
        adapter.set_accessibility_probe_for_test(Rc::new(Missing));
        adapter.configure_preferences(
            crate::narrow_form::model(),
            Rc::new(crate::narrow_form::model),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(|_| Ok(())),
        );
        let window = open(&adapter, WIDE, SectionId::Rules);
        match shell_for_test() {
            Some(shell) => {
                if shell.permission_row() != Some(false) {
                    broken.push(format!(
                        "listed and closed expected, the core holds {:?}",
                        shell.permission_row()
                    ));
                }
                adapter.activate_action(PERMISSIONS_ACTION);
                if !shell.permission_open()
                    || shell.selected_nav_row() != shell.permission_nav_row()
                {
                    broken.push("the permissions page did not open as the core's row".to_owned());
                }
                adapter.activate_action(&preferences_page_action(SectionId::Mouse));
                if shell.permission_open() || shell.shown() != SectionId::Mouse {
                    broken.push("a section did not close the permissions page".to_owned());
                }
            }
            None => broken.push("the open window holds no ShellState".to_owned()),
        }
        close(&window);
        spin_for(0.3);
        adapter.activate_action(PREFERENCES_ACTION);
        match shell_for_test() {
            Some(shell) if shell.permission_open() => {}
            _ => broken.push("missing permission was not shown on opening".to_owned()),
        }
        for window in objc2_app_kit::NSApplication::sharedApplication(
            objc2::MainThreadMarker::new().expect("main"),
        )
        .windows()
        {
            window.close();
        }
        spin_for(0.3);
        broken
    }

    /// A grant the test gives while the window is open.
    struct Given(Cell<bool>);

    impl PermissionProbe for Given {
        fn is_trusted(&self) -> bool {
            self.0.get()
        }
        fn is_trusted_prompting(&self) -> bool {
            unreachable!("no case presses the request button")
        }
    }

    /// Longer than two reads of the grant.
    const TWO_READS: f64 = 2.5;

    /// The grant arrives under the permissions page: the page stays through the reads that
    /// follow, and its sidebar row goes once the reader opens a section.
    fn the_permissions_page_stays_after_the_grant_until_a_section_opens(
        _: &AppKitRuntimeAdapter,
    ) -> Vec<String> {
        let mut broken = Vec::new();
        let adapter = AppKitRuntimeAdapter::new();
        let grant = Rc::new(Given(Cell::new(false)));
        adapter.set_accessibility_probe_for_test(grant.clone());
        adapter.configure_preferences(
            crate::narrow_form::model(),
            Rc::new(crate::narrow_form::model),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(|_| Ok(())),
        );
        let window = open(&adapter, WIDE, SectionId::Rules);
        adapter.activate_action(PERMISSIONS_ACTION);
        let shell = shell_for_test().expect("the open window holds a ShellState");
        let rows = || {
            let content = window.contentView().expect("the window has content");
            first_of::<objc2_app_kit::NSTableView>(&content)
                .expect("the sidebar is a table")
                .numberOfRows()
        };
        let listed = rows();

        grant.0.set(true);
        spin_for(TWO_READS);
        if shell.permission_row() != Some(true) || rows() != listed {
            broken.push(format!(
                "after the grant the core holds {:?} and the sidebar {} of {listed} rows",
                shell.permission_row(),
                rows()
            ));
        }

        adapter.activate_action(&preferences_page_action(SectionId::Mouse));
        spin_for(TWO_READS);
        if shell.permission_row().is_some()
            || shell.shown() != SectionId::Mouse
            || rows() != listed - 1
        {
            broken.push(format!(
                "after Mouse opened the core holds {:?} on {:?} and the sidebar {} of {listed} rows",
                shell.permission_row(),
                shell.shown(),
                rows()
            ));
        }
        close(&window);
        spin_for(0.3);
        broken
    }

    pub fn main() {
        let cases: [Case; 6] = [
            (
                "an_opened_page_is_the_page_of_the_core_state",
                an_opened_page_is_the_page_of_the_core_state,
            ),
            (
                "a_closed_window_opens_on_the_opening_page_and_a_rebuild_keeps_the_page",
                a_closed_window_opens_on_the_opening_page_and_a_rebuild_keeps_the_page,
            ),
            (
                "the_core_state_is_narrow_at_the_compact_width",
                the_core_state_is_narrow_at_the_compact_width,
            ),
            (
                "a_held_grant_lists_no_permissions_row",
                a_held_grant_lists_no_permissions_row,
            ),
            (
                "a_missing_grant_lists_the_permissions_row_the_core_opens",
                a_missing_grant_lists_the_permissions_row_the_core_opens,
            ),
            (
                "the_permissions_page_stays_after_the_grant_until_a_section_opens",
                the_permissions_page_stays_after_the_grant_until_a_section_opens,
            ),
        ];
        run(&cases);
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
