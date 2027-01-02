// SPDX-License-Identifier: GPL-3.0-or-later
//! Real input on a Wayland session, from the injector the session ships.

/// A real key press from the session's injector (`ydotool`), which gives the focused Wayland
/// window the input serial a clipboard write needs. True only when the injector exited 0
/// *and* the intended window actually received the compositor-delivered (`spontaneous`)
/// Shift press and release this call sent: the probe compares the `QWindow` taken at event
/// capture (`QWindow` itself or `QQuickItem::window`), never an object name. Without that
/// receipt the offer would carry serial 0, so callers must report UNRUN. A missing focus
/// is UNRUN, never a pass.
pub fn inject_serial_for(intended: tessera_ui_qt::platform::shim::Root) -> bool {
    // The intended QWindow itself is the witness: only its active window takes the keys.
    if intended.is_active() != Some(true) {
        return false;
    }
    tessera_ui_qt::platform::shim::key_trace_start();
    let sent = std::process::Command::new("ydotool")
        .args(["key", "42:1", "42:0"])
        .status()
        .is_ok_and(|status| status.success());
    if !sent {
        let _ = tessera_ui_qt::platform::shim::key_trace_take();
        return false;
    }
    // Bounded pump: one short settle cannot wait out delivery. The peek keeps the record
    // running, so a press and release split across pumps still pair.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    loop {
        tessera_ui_qt::platform::shim::process_events(std::time::Duration::from_millis(50));
        if tessera_ui_qt::platform::shim::key_shift_pair_for(intended) {
            let _ = tessera_ui_qt::platform::shim::key_trace_take();
            return true;
        }
        if std::time::Instant::now() >= deadline {
            let _ = tessera_ui_qt::platform::shim::key_trace_take();
            return false;
        }
    }
}
