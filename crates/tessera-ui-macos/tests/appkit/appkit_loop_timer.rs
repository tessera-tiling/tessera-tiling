// SPDX-License-Identifier: GPL-3.0-or-later
//! `once_after` fires on the real `NSApplication` run loop and `quit` makes `run` return.
//! `harness = false`: AppKit must run on the process main thread, which libtest never
//! gives a test. Needs a logged-in macOS session; it opens no window.

#[cfg(target_os = "macos")]
pub fn run() {
    use std::cell::Cell;
    use std::rc::Rc;
    use std::time::Duration;

    use tessera_ui::{AppLifecycle, Timers};
    use tessera_ui_macos::AppKitRuntimeAdapter;

    let adapter = Rc::new(AppKitRuntimeAdapter::new());
    let fired = Rc::new(Cell::new(false));
    let (seen, quitter) = (Rc::clone(&fired), Rc::clone(&adapter));
    adapter.once_after(
        Duration::from_millis(10),
        Box::new(move || {
            seen.set(true);
            quitter.quit();
        }),
    );
    assert_eq!(adapter.run(&[]), 0, "run returns 0 after quit");
    assert!(fired.get(), "the delayed callback ran on the AppKit loop");
    println!("test once_after_fires_on_the_real_app_run_loop_and_quit_returns ... ok");
}
