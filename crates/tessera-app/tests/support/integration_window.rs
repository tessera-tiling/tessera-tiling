// SPDX-License-Identifier: GPL-3.0-or-later
//! Inspect only the test process's mapped preferences window through AT-SPI.

use std::time::Duration;

pub fn expect_window(pid: u32, within: Duration, words: &[&str]) {
    expect_window_without(pid, within, words, &[]);
}

fn last_window(output: &str) -> &str {
    output
        .rsplit_once('\n')
        .and_then(|(complete, _)| complete.lines().next_back())
        .unwrap_or("<no window observed>")
}

pub fn expect_window_without(pid: u32, within: Duration, words: &[&str], absent: &[&str]) {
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
split = 3 + int(sys.argv[2])
required, absent = sys.argv[3:split], sys.argv[split:]
last = None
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
    global last
    for index in range(desktop.get_child_count()):
        try:
            app = desktop.get_child_at_index(index)
            if app and app.get_process_id() == pid:
                shown = '\n'.join(labels(app))
                if shown != last:
                    # Keep a complete record even when timeout kills a blocked AT-SPI call.
                    print(repr(shown), flush=True)
                    last = shown
                if all(word in shown for word in required) and not any(word in shown for word in absent):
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
        .arg(words.len().to_string())
        .args(words)
        .args(absent)
        .output()
        .expect("AT-SPI probe");
    assert!(
        result.status.success(),
        "window of {pid} did not show {words:?} without {absent:?} within {within:?}: {}. Last text: {}. {}",
        result.status,
        last_window(&String::from_utf8_lossy(&result.stdout)),
        String::from_utf8_lossy(&result.stderr),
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
