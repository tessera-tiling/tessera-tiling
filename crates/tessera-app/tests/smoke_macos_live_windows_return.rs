// SPDX-License-Identifier: GPL-3.0-or-later
//! A main-thread display cycle using only this test's own window.
#[cfg(not(target_os = "macos"))]
fn main() {}
#[cfg(target_os = "macos")]
fn main() {
    use std::{
        process::{Child, Command},
        rc::Rc,
        sync::Arc,
        time::{Duration, Instant},
    };
    use tessera_app::wiring::{App, Input, StartupEnv, SystemClock};
    use tessera_backend_macos::{
        MacOsAxFactory,
        client::{AxClient, SystemAxClient},
    };
    use tessera_backend_test_support::own_windows::{OwnWindows, tiles_only};
    use tessera_ui::{AppLifecycle, Timers};
    use tessera_ui_macos::AppKitRuntimeAdapter;
    use tessera_ui_test_support::test_support::test_env::unrun;
    struct Display(Child);
    impl Drop for Display {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    fn poll(adapter: Rc<AppKitRuntimeAdapter>, mut step: Box<dyn FnMut() -> bool>) {
        let next = adapter.clone();
        adapter.once_after(
            Duration::from_millis(100),
            Box::new(move || {
                if step() {
                    next.quit()
                } else {
                    poll(next, step)
                }
            }),
        );
    }
    let client = Arc::new(SystemAxClient::new());
    let Some(helper) =
        std::env::var_os("TESSERA_VDISPLAY_BIN").filter(|_| client.is_process_trusted())
    else {
        unrun(
            "windows_return",
            "Accessibility and virtual display",
            "private desktop required",
        );
        return;
    };
    let original = client.displays().unwrap();
    let attach = move || {
        Display(
            Command::new(&helper)
                .args(["1920", "1080", "90"])
                .spawn()
                .unwrap(),
        )
    };
    let mut display = Some(attach());
    let mut windows = OwnWindows::default();
    let pid = windows.open(&["monitor-return"]);
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("monitor-arrangements.json");
    let config = dir.path().join("tessera.yml");
    let adapter = Rc::new(AppKitRuntimeAdapter::new());
    let result = Rc::new(std::cell::Cell::new(false));
    let done = result.clone();
    let mut app: Option<App> = None;
    let mut expected = None;
    let mut stage = 0;
    let deadline = Instant::now() + Duration::from_secs(70);
    poll(
        adapter.clone(),
        Box::new(move || {
            if Instant::now() >= deadline {
                return true;
            }
            let Ok(displays) = client.displays() else {
                return false;
            };
            let Some(window) = client
                .windows()
                .ok()
                .and_then(|ws| ws.into_iter().find(|w| w.pid == Some(pid)))
            else {
                return false;
            };
            let extra = displays
                .iter()
                .find(|d| !original.iter().any(|o| o.output_id == d.output_id));
            if let Some(session) = &mut app {
                if session.handle(Input::Tick).result.is_err() {
                    return true;
                }
            }
            let recorded = || {
                tessera_config::monitor_arrangements::load(&file)
                    .ok()
                    .is_some_and(|a| a.store.latest_count() == Some(displays.len()))
            };
            match stage {
                0 => {
                    if let Some(d) = extra {
                        if client
                            .set_position(
                                window.window_id,
                                d.full_area.x() + 40,
                                d.full_area.y() + 40,
                            )
                            .is_err()
                        {
                            return true;
                        }
                        stage = 1;
                    }
                }
                1 => {
                    if extra.is_some_and(|d| d.full_area.intersection(window.frame).is_some()) {
                        if std::fs::write(&config, tiles_only(&window.app_id)).is_err() {
                            return true;
                        }
                        let registry = tessera_backend::BackendRegistry::new()
                            .register(Box::leak(Box::new(MacOsAxFactory::new(client.clone()))));
                        let mut env = StartupEnv::hermetic();
                        env.monitor_arrangements = Some(file.clone());
                        let Ok((session, _)) = App::load_with_registry_and_env(
                            config.clone(),
                            "en",
                            &registry,
                            Box::new(SystemClock),
                            env,
                        ) else {
                            return true;
                        };
                        app = Some(session);
                        stage = 2;
                    }
                }
                2 => {
                    if recorded() && extra.is_some() {
                        expected = Some(window.frame);
                        display.take();
                        stage = 3;
                    }
                }
                3 => {
                    if extra.is_none() && recorded() && Some(window.frame) != expected {
                        display = Some(attach());
                        stage = 4;
                    }
                }
                4 => {
                    if extra.is_some() && recorded() && Some(window.frame) == expected {
                        done.set(true);
                        return true;
                    }
                }
                _ => {}
            }
            false
        }),
    );
    adapter.run(&[]);
    drop(windows);
    assert!(result.get(), "window did not return to its virtual display");
}
