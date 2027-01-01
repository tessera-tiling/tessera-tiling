// SPDX-License-Identifier: GPL-3.0-or-later
fn run_native(run_all: impl Fn(&Backend, &Fired) + 'static) {
    let mtm = MainThreadMarker::new().expect("runner must own the main thread");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);

    let fired: Fired = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&fired);
    let callback: TrayActionCallback = Arc::new(move |action| sink.lock().unwrap().push(action));
    let backend: Backend = Rc::new(NativeStatusBarBackend::new(DrawnValues::DEFAULT));
    backend.set_action_sink(callback);

    // Blocks on the pass count of the main thread: no scenario passing within the limit fails
    // the run.
    std::thread::spawn(|| {
        let (count, passed) = &PASSED;
        let mut seen = *count.lock().unwrap();
        loop {
            let (now, wait) = passed
                .wait_timeout_while(count.lock().unwrap(), SCENARIO_LIMIT, |now| *now == seen)
                .unwrap();
            if wait.timed_out() {
                eprintln!(
                    "native status item runner ... FAILED: timed out after {} scenarios",
                    *now
                );
                std::process::exit(2);
            }
            seen = *now;
        }
    });
    after(Duration::from_millis(300), move || {
        run_all(&backend, &fired);
        tessera_backend_test_support::runner::exit_passed();
    });
    app.run();
}
