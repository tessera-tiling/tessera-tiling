// SPDX-License-Identifier: GPL-3.0-or-later
use crate::support;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;
use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui::toolkit::{design_values::DesignValues, drawn::DrawnValues, names::Spacing};
use tessera_ui::{AppLifecycle, Timers};
use tessera_ui_qt::QtRuntime;
use tessera_ui_qt::platform::shim;

crate::support::qt_tests! {
    fn welcome_artwork_restarts_at_its_loop_duration() {
        let _runtime = QtRuntime::new("en", SchemeChoice::System).expect("Qt starts");
        let localizer = tessera_i18n::Localizer::with_locale("en");
        let mut model = tessera_ui::preferences::PreferencesModel::new(&localizer);
        model.welcome = Some(tessera_ui::preferences::Welcome { start_at_login: Some(true), can_arrange: true, needs_permission: false });
        let services = tessera_ui_qt::preferences::window::Services::new(model.drawn, Rc::new(move || model.clone()), Rc::new(|_| Ok(())));
        let preview = tessera_ui_qt::runtime::open_first_start(services).expect("welcome opens");
        let page = preview.root();
        let image = "welcome-after-artwork";
        assert!(page.set_text(image, "reducedMotion", "false"));
        assert!(support::until(|| page.text_of(image, "ready").as_deref() == Some("true")));
        let rect = page.item_rect(image).unwrap();
        let (width, height) = (rect[2].round() as u32, rect[3].round() as u32);
        let first = page.item_rgba(image, width, height).unwrap();
        assert!(support::until(|| page.item_rgba(image, width, height).is_some_and(|pixels| pixels != first)));
        drop(preview);
        page.invoke("deleteLater");
        shim::flush_deferred_deletes();
    }

    fn welcome_artwork_paints_the_neutral_still() {
        use tessera_ui::preview::artwork::{Artwork, Diagram, Playback};
        let _runtime = QtRuntime::new("en", SchemeChoice::System).expect("Qt starts");
        let localizer = tessera_i18n::Localizer::with_locale("en");
        let mut model = tessera_ui::preferences::PreferencesModel::new(&localizer);
        model.welcome = Some(tessera_ui::preferences::Welcome { start_at_login: Some(true), can_arrange: true, needs_permission: false });
        let drawn = model.drawn.with_accent_in_force();
        let services = tessera_ui_qt::preferences::window::Services::new(model.drawn, Rc::new(move || model.clone()), Rc::new(|_| Ok(())));
        let preview = tessera_ui_qt::runtime::open_first_start(services).expect("welcome opens");
        let page = preview.root();
        let image = "welcome-after-artwork";
        assert!(page.set_text(image, "reducedMotion", "true"));
        assert!(support::until(|| page.text_of(image, "ready").as_deref() == Some("true") && page.text_of(image, "wakePending").as_deref() == Some("false")));
        let dark = page.text_of(image, "dark").as_deref() == Some("true");
        let frame = Artwork::Diagram(Diagram::Welcome).frame(dark, Some(tessera_ui::preview::preview_palette(&drawn, dark)), None, Playback::Still).unwrap();
        support::settle();
        let rect = page.item_rect(image).unwrap();
        let (width, height) = (rect[2].round() as u32, rect[3].round() as u32);
        let expected = frame.raster(width, height).unwrap();
        let mut colored_matches = 0;
        for x in [0.15, 0.25, 0.35, 0.45, 0.55, 0.65, 0.75, 0.85] {
            for y in [0.15, 0.25, 0.35, 0.45, 0.55] {
                let (px, py) = ((x * f64::from(width)) as usize, (y * f64::from(height)) as usize);
                let rgba = &expected.rgba[(py * expected.width + px) * 4..][..4];
                let alpha = u16::from(rgba[3]);
                let want = [rgba[3], (u16::from(rgba[0]) * alpha / 255) as u8, (u16::from(rgba[1]) * alpha / 255) as u8, (u16::from(rgba[2]) * alpha / 255) as u8];
                let got = page.item_pixel(image, px as f64, py as f64).unwrap();
                if want[0] > 240 && want[1..].iter().any(|&v| v < 200) && (0..4).all(|i| got[i].abs_diff(want[i]) <= 12) {
                    colored_matches += 1;
                }
            }
        }
        assert!(colored_matches >= 4, "only {colored_matches} artwork pixels matched");
        drop(preview);
        page.invoke("deleteLater");
        shim::flush_deferred_deletes();
    }

    fn a_trigger_runs_on_the_ui_thread_and_after_the_loop_does_nothing() {
        if let Some(reason) = support::unrun_reason() {
            reason.skip("wake_trigger");
            return;
        }
        let Ok(runtime) = QtRuntime::new("en", SchemeChoice::System) else {
            support::skip_test("wake_trigger", "Qt could not start offscreen");
            return;
        };
        let runtime = Rc::new(runtime);
        let ui_thread = std::thread::current().id();
        let calls = Rc::new(Cell::new(0_u32));
        let (seen, quitter) = (Rc::clone(&calls), Rc::clone(&runtime));
        let (registration, trigger) = runtime
            .register_wake(Box::new(move || {
                assert_eq!(std::thread::current().id(), ui_thread);
                seen.set(seen.get() + 1);
                quitter.quit();
                true
            }))
            .expect("a wake source registers");

        let posted = trigger.clone();
        std::thread::spawn(move || posted.trigger())
            .join()
            .expect("posting does not panic off the UI thread");
        assert_eq!(calls.get(), 0, "posting never runs the callback inline");

        runtime.run(&[]);
        assert_eq!(calls.get(), 1, "the loop ran the pending post once");

        trigger.trigger();
        drop(registration);
        trigger.trigger();
        assert_eq!(calls.get(), 1, "after the loop and the drop nothing runs");

        // A post queued before the registration drops never runs its callback.
        let late = Rc::new(Cell::new(0_u32));
        let seen = Rc::clone(&late);
        let (registration, trigger) = runtime
            .register_wake(Box::new(move || {
                seen.set(seen.get() + 1);
                true
            }))
            .expect("a second wake source registers");
        trigger.trigger();
        drop(registration);
        let quitter = Rc::clone(&runtime);
        runtime.once_after(
            Duration::from_millis(100),
            Box::new(move || quitter.quit()),
        );
        runtime.run(&[]);
        assert_eq!(late.get(), 0, "a queued wake after unregistering ran");
    }

    /// The first page keeps the margin that the core declares around its text and its buttons, and
    /// the line about all shortcuts stands apart from the shortcuts.
    fn the_first_page_keeps_a_margin_around_its_text_and_its_buttons() {
        if let Some(reason) = support::unrun_reason() {
            reason.skip("wake_trigger");
            return;
        }
        let Ok(_runtime) = QtRuntime::new("en", SchemeChoice::System) else {
            support::skip_test("wake_trigger", "Qt could not start offscreen");
            return;
        };
        let page = shim::load("qrc:/qt/qml/app/tesseratiling/tessera/qml/WelcomeWindow.qml")
            .expect("the first page loads");
        let drawn = tessera_ui_qt::peers::json::drawn_json(&DrawnValues::DEFAULT);
        let share = f64::from(DrawnValues::for_design(tessera_ui::Design::Kde).primary_button_fill_alpha) / 255.0;
        let line = |label: &str| serde_json::json!({
            "label": {"text": label, "decorative": true},
            "parts": (["Alt", "+", "Shift", "+", "K"].into_iter().enumerate().map(|(i, text)|
                serde_json::json!({"text": text, "keycap": i % 2 == 0, "decorative": true})
            ).collect::<Vec<_>>()),
            "spoken": label,
        });
        let mut payload = serde_json::json!({
            "margin": "page", "gap": "related", "buttonGap": "related",
            "width": 640, "title": "Welcome to Tessera",
            "head": {"symbol": "ownapplication", "size": "brandmarksize", "weight": DrawnValues::DEFAULT.page_heading_weight.css(), "title": "Welcome to Tessera", "intro": "Intro"},
            "notice": {"symbol": "level(warning)", "boxed": true, "title": "Missing", "detail": "Detail"},
            "row": {"inline": 14, "block": 6, "least": 34}, "login": "Login", "available": true, "five": "Shortcuts", "rows": [line("Focus next window"), line("Swap with main window")],
            "all": line("All shortcuts"), "cap": drawn["keycap"], "card": drawn["card"], "later": "Later", "main": "Main", "primaryFill": share, "enabled": true,
        });
        assert!(page.set_text("welcome", "payload", &payload.to_string()));
        assert!(page.invoke("present"));
        support::settle();
        let rect = |name: &str| page.item_rect(name).unwrap_or_else(|| panic!("no {name}"));
        let size = |side: &str| -> f64 {
            page.text_of("welcome", side).and_then(|text| text.parse().ok()).expect("a size")
        };
        let [margin, gap] = [DesignValues::PAGE_TOP, DesignValues::spacing(Spacing::Related)].map(f64::from);
        let [mark, rows, note, login, later, main] =
            ["welcome-mark", "welcome-shortcuts", "welcome-all", "welcome-login", "welcome-later", "welcome-main"].map(rect);
        let found = [
            mark[0],
            // The line of all shortcuts stands in the fixed part, one gap over the login choice.
            login[1] - note[1] - note[3],
            login[0],
            main[0] - later[0] - later[2],
            size("width") - main[0] - main[2],
            size("height") - main[1] - main[3],
        ];
        for (found, wanted) in found.into_iter().zip([margin, gap, margin, gap, margin, margin]) {
            assert!((found - wanted).abs() < 1.0, "{found} in place of {wanted}: {mark:?} {rows:?} {note:?} {login:?} {later:?} {main:?}");
        }
        assert_eq!(page.text_of("welcome-main-fill", "visible").as_deref(), Some("true"), "the main button is filled with the accent");
        // The face is that share of the accent over the window, not the solid accent. The edge is
        // the accent.
        let channels = |name: &str, property: &str| {
            let text = page.text_of(name, property).unwrap_or_else(|| panic!("no {property} of {name}"));
            let hex = &text[text.len() - 6..];
            [0, 2, 4].map(|at| f64::from(u8::from_str_radix(&hex[at..at + 2], 16).expect("a colour")))
        };
        for dark in [false, true] {
            let _scheme = support::fixtures::PinnedScheme::new(dark);
            let (ground, accent) = (channels("welcome", "color"), channels("welcome-main", "palette.highlight"));
            assert_eq!(ground[0] < 128.0, dark, "the window follows the scheme: {ground:?}");
            let middle = rect("welcome-main-fill")[3] / 2.0;
            // The edge is the first pixel; the fifth is the face, before the words.
            let [edge, face] = [0.0, 4.0].map(|x| {
                let [alpha, painted @ ..] = page.item_pixel("welcome-main-fill", x, middle).expect("the main button is painted");
                assert_eq!(alpha, 255, "dark={dark}: the main button is opaque at {x}");
                painted.map(f64::from)
            });
            let wanted: [f64; 3] = std::array::from_fn(|part| ground[part] + share * (accent[part] - ground[part]));
            let apart = |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
            assert!(apart(face, wanted) <= 2.0, "dark={dark}: face {face:?}, not {wanted:?}: {accent:?} over {ground:?}");
            assert!(apart(edge, accent) < apart(edge, face), "dark={dark}: edge {edge:?} of {accent:?} around {face:?}");
        }
        assert!(login[1] < later[1], "the login choice stands over the buttons: {login:?} {later:?}");
        assert_eq!(page.text_of("welcome-title", "text").as_deref(), Some("Welcome to Tessera"));
        assert_eq!(page.text_of("welcome-title", "font.pixelSize").as_deref(), Some("24"));
        assert_eq!(
            page.text_of("welcome-title", "font.weight").and_then(|weight| weight.parse::<u16>().ok()),
            Some(DrawnValues::DEFAULT.page_heading_weight.css()),
            "the welcome title follows the core page-heading weight"
        );
        assert_eq!(page.text_of("welcome-notice", "text").as_deref(), Some("Missing"));
        for (place, key) in ["Alt", "Shift", "K"].into_iter().enumerate() {
            for keys in ["welcome-shortcut-0", "welcome-shortcut-1", "welcome-all"] {
                let cap = format!("{keys}-key-{place}");
                assert_eq!(page.text_of(&cap, "text").as_deref(), Some(key), "{cap}");
            }
        }
        support::fixtures::keep_both_schemes(page, "welcome");
        // On a screen of 800 px both sizes end at the room the core leaves free.
        let [large, small, _] = [(300, 500), (400, 600), (0, 0)].map(|(width, height)| {
            payload["freeWidth"] = width.into();
            payload["freeHeight"] = height.into();
            assert!(page.set_text("welcome", "payload", &payload.to_string()));
            support::settle();
            [size("width"), size("height")]
        });
        assert_eq!([large[0] - small[0], large[1] - small[1]], [100.0, 100.0]);
        // On a low screen the content scrolls, and the line of all shortcuts and the answers stay
        // whole in the window.
        assert!(page.set_text("welcome", "height", "300"));
        support::settle();
        assert_eq!(size("height"), 300.0);
        for name in ["welcome-all", "welcome-login", "welcome-later", "welcome-main"] {
            let part = rect(name);
            assert!(
                part[3] > 0.0 && part[1] >= 0.0 && part[1] + part[3] <= size("height"),
                "{name} is cut in a low window: {part:?}"
            );
        }
        page.invoke("deleteLater");
        shim::flush_deferred_deletes();
    }
    fn welcome_shortcuts_expose_one_command_and_chord() {
        if let Some(reason) = support::unrun_reason() {
            reason.skip("welcome_shortcuts_expose_one_command_and_chord");
            return;
        }
        let _runtime = QtRuntime::new("en", SchemeChoice::System).expect("Qt starts offscreen");
        let localizer = tessera_i18n::Localizer::with_locale("en");
        let mut model = tessera_ui::preferences::PreferencesModel::new(&localizer);
        model.welcome = Some(tessera_ui::preferences::Welcome {
            start_at_login: Some(true),
            can_arrange: true,
            needs_permission: false,
        });
        let services = tessera_ui_qt::preferences::window::Services::new(
            model.drawn,
            Rc::new(move || model.clone()),
            Rc::new(|_| Ok(())),
        );
        let preview = tessera_ui_qt::runtime::open_first_start(services).expect("welcome window");
        let page = preview.root();
        support::settle();
        let names = page.accessible_names("welcome-shortcut-0");
        let all = page.accessible_names("welcome-all");
        let cap = page.text_of("welcome-shortcut-0-key-0", "text");
        drop(preview);
        page.invoke("deleteLater");
        shim::flush_deferred_deletes();
        assert_eq!(names.as_deref(), Some("Cycle layout forward   Alt+Shift+Space"));
        assert_eq!(all.as_deref(), Some("All shortcuts   Alt+Shift+/"));
        assert_eq!(cap.as_deref(), Some("Alt"));
    }

    /// The first page refuses each close of its window, also after it was put away. A stop of the
    /// program ends the loop all the same.
    fn a_quit_ends_the_loop_while_the_first_page_refuses_to_close() {
        if let Some(reason) = support::unrun_reason() {
            reason.skip("wake_trigger");
            return;
        }
        let Ok(runtime) = QtRuntime::new("en", SchemeChoice::System) else {
            support::skip_test("wake_trigger", "Qt could not start offscreen");
            return;
        };
        let runtime = Rc::new(runtime);
        let page = shim::load("qrc:/qt/qml/app/tesseratiling/tessera/qml/WelcomeWindow.qml")
            .expect("the first page loads");
        // The close button is an answer to the page: the runtime reads it and puts the page away.
        assert!(page.invoke("present"));
        support::settle();
        assert!(page.invoke("close"));
        support::settle();
        assert_eq!(page.text_of("welcome", "answer").as_deref(), Some("closed"));
        assert_eq!(page.text_of("welcome", "visible").as_deref(), Some("true"));
        for step in ["present", "dismiss"] {
            assert!(page.invoke(step), "{step}");
            support::settle();
            let quitter = Rc::clone(&runtime);
            runtime.once_after(Duration::from_millis(100), Box::new(move || quitter.quit()));
            // Without this a refused quit would hold the test: with its window gone, Qt lets it end.
            let ended = Rc::new(Cell::new(false));
            let stuck = Rc::new(Cell::new(false));
            let (over, held, quitter) = (Rc::clone(&ended), Rc::clone(&stuck), Rc::clone(&runtime));
            runtime.once_after(
                Duration::from_secs(5),
                Box::new(move || {
                    if !over.get() {
                        held.set(true);
                        page.invoke("deleteLater");
                        shim::flush_deferred_deletes();
                        quitter.quit();
                    }
                }),
            );
            assert_eq!(runtime.run(&[]), 0);
            ended.set(true);
            assert!(!stuck.get(), "after {step} the first page kept the program running");
        }
        page.invoke("deleteLater");
        shim::flush_deferred_deletes();
    }
}
