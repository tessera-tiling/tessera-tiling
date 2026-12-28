// SPDX-License-Identifier: GPL-3.0-or-later
use std::cell::RefCell;
use std::process::{Command, Stdio};

use super::reload::with_runtime;
use crate::support;
use tessera_ui::preferences::navigation::preferences_page_action;
use tessera_ui::{ActionBus, SectionId};
use tessera_ui_qt::QtRuntime;

const READ_DIALOG: &str = r#"
import sys
try:
    import gi
    gi.require_version('Atspi', '2.0')
    from gi.repository import Atspi, GLib
except (ImportError, ValueError) as error:
    print(error, file=sys.stderr)
    sys.exit(3)

pid, title = int(sys.argv[1]), sys.argv[2]
desktop = Atspi.get_desktop(0)
loop = GLib.MainLoop()

def showing_dialogs(node):
    if node.get_role() == Atspi.Role.DIALOG and node.get_state_set().contains(Atspi.StateType.SHOWING):
        yield node.get_name()
    for index in range(node.get_child_count()):
        child = node.get_child_at_index(index)
        if child is not None:
            yield from showing_dialogs(child)

def check():
    for index in range(desktop.get_child_count()):
        try:
            app = desktop.get_child_at_index(index)
            if app is not None and app.get_process_id() == pid and title in showing_dialogs(app):
                print(f'AT-SPI dialog: {title}', flush=True)
                loop.quit()
                return False
        except GLib.Error:
            continue
    return True

GLib.timeout_add(50, check)
loop.run()
"#;

crate::support::qt_tests! {
    fn the_add_layout_sheet_exposes_its_name_and_dialog_role() {
        with_runtime(|runtime| runtime.activate_action(&preferences_page_action(SectionId::Layouts)));
        let window = with_runtime(QtRuntime::preferences_window).expect("Layouts Preferences opened");
        assert!(support::until(|| window.text_of("layouts-add", "visible").as_deref() == Some("true")));
        assert!(window.emit("layouts-add", "clicked"), "the Add layout control has a click signal");
        assert!(support::until(|| window.text_of("layouts-sheet", "visible").as_deref() == Some("true")), "the Add layout sheet is visible");

        let title = "Add to the cycle";
        let probe = Command::new("timeout")
            .args(["8", "python3", "-c", READ_DIALOG, &std::process::id().to_string(), title])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("start the external AT-SPI probe");
        let probe = RefCell::new(probe);
        assert!(support::until(|| probe.borrow_mut().try_wait().expect("poll the AT-SPI probe").is_some()));
        let result = probe.into_inner().wait_with_output().expect("read the AT-SPI probe result");
        let error = String::from_utf8_lossy(&result.stderr);
        if matches!(result.status.code(), Some(3 | 127)) {
            tessera_app_test_support::test_env::unrun(
                "KDE sheet accessibility", "python3 GI and Atspi", error.trim(),
            );
        }
        assert!(result.status.success(), "AT-SPI did not find a showing dialog named {title:?}: {}. {error}", result.status);
        print!("{}", String::from_utf8_lossy(&result.stdout));
    }
}
