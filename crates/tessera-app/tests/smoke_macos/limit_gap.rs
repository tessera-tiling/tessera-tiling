// SPDX-License-Identifier: GPL-3.0-or-later
//! Live macOS proof: a width-limited main window leaves no gap beside two stacked windows.
//! Run only inside the signed app.tesseratiling.Smoke bundle, in an isolated session.

pub(super) fn run() {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::Arc;
    use std::time::{Duration, Instant};
    use tessera_app::wiring::{App, Input};
    use tessera_backend::BackendRegistry;
    use tessera_backend_macos::MacOsAxFactory;
    use tessera_backend_macos::client::{AxClient, SystemAxClient};
    use tessera_backend_test_support::own_windows::{OwnWindows, tiles_only_titles};
    use tessera_ui::{AppLifecycle, Timers};

    let client = Arc::new(SystemAxClient::new());
    if !client.is_process_trusted() {
        tessera_backend_test_support::live_session::exit_unrun(
            "limit_gap_live",
            "Accessibility",
            "Smoke has no Accessibility trust",
        );
    }
    let config = tempfile::tempdir().expect("private config directory");
    let path = config.path().join("tessera.yml");
    let prefix = format!("tessera-limit-gap-{}", std::process::id());
    let script = r#"function run(argv) {
        ObjC.import('Cocoa');
        var app = $.NSApplication.sharedApplication;
        if (!app.setActivationPolicy($.NSApplicationActivationPolicyRegular)) throw Error('activation');
        app.finishLaunching;
        var windows = [0, 1, 2].map(function(i) {
            var w = $.NSWindow.alloc.initWithContentRectStyleMaskBackingDefer(
                $.NSMakeRect(100 + 30*i, 100 + 30*i, 640, 560), 15, 2, false);
            w.title = argv[0] + '-' + i;
            if (i === 2) {
                w.setMinSize($.NSMakeSize(520, 100));
                w.setMaxSize($.NSMakeSize(520, 10000));
            }
            w.makeKeyAndOrderFront(null);
            return w;
        });
        app.activateIgnoringOtherApps(true);
        app.performSelectorWithObjectAfterDelay('terminate:', null, 600);
        app.run;
    }"#;
    let mut command = std::process::Command::new("osascript");
    command.args(["-l", "JavaScript", "-e", script, &prefix]);
    let mut windows = OwnWindows::default();
    let own = windows.start(&mut command);
    static FACTORY: std::sync::OnceLock<MacOsAxFactory<SystemAxClient>> =
        std::sync::OnceLock::new();
    let factory = FACTORY.get_or_init(|| MacOsAxFactory::new(Arc::clone(&client)));
    let registry = BackendRegistry::new().register(factory);
    let adapter = Rc::new(tessera_ui_macos::AppKitRuntimeAdapter::new());
    let quitter = Rc::clone(&adapter);
    let result = Rc::new(RefCell::new(None));
    let done = Rc::clone(&result);
    adapter.once_after(Duration::from_secs(8), Box::new(move || {
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let owned: Vec<_> = client.windows().expect("inventory").into_iter()
                .filter(|w| w.pid == Some(own)).collect();
            assert_eq!(owned.len(), 3, "fixture windows");
            let limited = owned.iter().find(|w| w.title.ends_with("-2"))
                .expect("limited window").window_id;
            let frames = || {
                let mut frames: Vec<_> = client.windows().expect("inventory").into_iter()
                    .filter(|w| w.pid == Some(own)).map(|w| (w.title, w.frame)).collect();
                frames.sort_by(|a, b| a.0.cmp(&b.0));
                frames
            };
            println!("before={:?}", frames());
            let app_id = &owned[0].app_id;
            let titles = [0, 1, 2].map(|index| format!("{prefix}-{index}"));
            let settings = tiles_only_titles(app_id, &titles.each_ref().map(String::as_str));
            std::fs::write(&path, format!("window-margins: false\n{settings}")).expect("private config");
            let (mut session, _) = App::load_with_registry(path, "en", &registry).expect("session");
            session.handle(Input::Start).result.expect("start session");
            let deadline = Instant::now() + Duration::from_secs(45);
            let mut last = Vec::new();
            let mut stable = 0;
            let mut refusal = None;
            loop {
                session.handle(Input::Tick).result.expect("tick");
                for reply in session.geometry_outcomes().into_iter().filter(|reply| reply.window == limited) {
                    if reply.requested.width() > reply.effective.width() {
                        println!("width request={} observed={} status={:?}", reply.requested.width(), reply.effective.width(), reply.status);
                        refusal = Some((reply.requested.width(), reply.effective.width()));
                    }
                }
                objc2_foundation::NSRunLoop::currentRunLoop().runUntilDate(&objc2_foundation::NSDate::dateWithTimeIntervalSinceNow(0.15));
                let now = frames();
                stable = if now.len() == 3 && now == last { stable + 1 } else { 0 };
                if stable >= 30 { break; }
                last = now;
                assert!(Instant::now() < deadline, "frames did not settle: {last:?}");
            }
            let after = frames();
            println!("after={after:?}");
            let (requested, observed) = refusal.expect("no observed width refusal");
            assert!(requested > observed, "the request must exceed the effective width");
            assert_eq!(observed, 520, "fixture must enforce its maximum");
            let main = after.iter().find(|(title, _)| title.ends_with("-2")).unwrap().1;
            let mut stack: Vec<_> = after.iter().filter(|(title, _)| !title.ends_with("-2"))
                .map(|(_, frame)| *frame).collect();
            stack.sort_by_key(|frame| frame.y());
            let area = client.displays().expect("displays").into_iter().next()
                .expect("display").work_area.expect("work area");
            println!("work_area={area:?} requested_width={requested} observed_width={observed}");
            assert_eq!(main.x(), area.x(), "limited window must occupy the main column");
            assert_eq!(main.width(), 520);
            assert_eq!(stack[0].x(), main.x() + main.width() as i32, "gap after main window");
            assert_eq!(stack[1].x(), stack[0].x());
            assert_eq!(stack[0].width(), stack[1].width());
            assert_eq!(stack[0].x() + stack[0].width() as i32, area.x() + area.width() as i32);
            assert!(stack[0].width() + requested > area.width(), "stack did not occupy freed width");
            assert_eq!(stack[0].y() + stack[0].height() as i32, stack[1].y(), "stack has a vertical gap");
            for _ in 0..30 {
                session.handle(Input::Tick).result.expect("stability tick");
                objc2_foundation::NSRunLoop::currentRunLoop().runUntilDate(&objc2_foundation::NSDate::dateWithTimeIntervalSinceNow(0.15));
                assert_eq!(frames(), after, "frames changed after convergence");
            }
            println!("stable={:?}", frames());
        }));
        *done.borrow_mut() = Some(outcome);
        quitter.quit();
    }));
    adapter.run(&[]);
    drop(windows);
    match result.borrow_mut().take() {
        Some(Ok(())) => println!("test result: ok. 1 passed; 0 failed"),
        Some(Err(panic)) => std::panic::resume_unwind(panic),
        None => panic!("AppKit loop ended before the proof"),
    }
}
