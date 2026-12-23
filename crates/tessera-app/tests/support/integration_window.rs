// SPDX-License-Identifier: GPL-3.0-or-later
//! Inspect only the test process's mapped preferences window through AT-SPI.

use std::time::Duration;

pub fn expect_window(pid: u32, within: Duration, words: &[&str]) {
    let result = std::process::Command::new("timeout")
        .arg(within.as_secs().to_string())
        .args([
            "python3",
            "-c",
            r#"
import gi, sys
gi.require_version('Atspi', '2.0')
from gi.repository import Atspi, GLib
pid = int(sys.argv[1])
def labels(node, depth=0):
    if depth > 30:
        return
    if node.get_state_set().contains(Atspi.StateType.SHOWING):
        yield node.get_name() or ''
    for index in range(node.get_child_count()):
        child = node.get_child_at_index(index)
        if child:
            yield from labels(child, depth + 1)
desktop = Atspi.get_desktop(0)
def check():
    for index in range(desktop.get_child_count()):
        try:
            app = desktop.get_child_at_index(index)
            if app and app.get_process_id() == pid:
                shown = '\n'.join(labels(app))
                if all(word in shown for word in sys.argv[2:]):
                    loop.quit()
                    return False
        except GLib.Error:
            pass
    return True
loop = GLib.MainLoop()
GLib.timeout_add(50, check)
loop.run()
"#,
        ])
        .arg(pid.to_string())
        .args(words)
        .status()
        .expect("AT-SPI probe");
    assert!(
        result.success(),
        "window of {pid} did not show {words:?} within {within:?}: {result}"
    );
}

#[test]
fn timeout_reports_the_last_complete_window_even_if_the_probe_was_interrupted() {
    assert_eq!(
        last_window("missing\nwaiting\\nfor KWin\npar"),
        "waiting\\nfor KWin"
    );
    assert_eq!(last_window(""), "<no window observed>");
}
