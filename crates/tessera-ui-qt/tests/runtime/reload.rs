// SPDX-License-Identifier: GPL-3.0-or-later
//! `tessera service reload` on the Qt provider: the composition root runs
//! `PREFERENCES_RELOADED_ACTION` after an applied reload, and an open preferences window must
//! show the configuration it now holds, on the page it was on, without coming forward. With no
//! window open the action opens none, and a closed (hidden) window stays closed. A reload that
//! also switches the language rebuilds once.

use crate::support;
use std::cell::RefCell;
use std::rc::Rc;
use tessera_core::layout::LayoutId;
use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui::preferences::navigation::preferences_page_action;
use tessera_ui::preferences::{OpenWindowRow, OpenWindows, WindowPlacement, WorkspaceLayoutRow};
use tessera_ui::view_model::UiModel;
use tessera_ui::{ActionBus, AppLifecycle, PreferencesHost, PreferencesModel, SectionId};
use tessera_ui_qt::QtRuntime;
use tessera_ui_qt::platform::{bridge, shim};

/// What the application holds now: the snapshot the window is built from.
type Held = Rc<RefCell<PreferencesModel>>;

thread_local! {
    static HELD: Held = Rc::new(RefCell::new(UiModel::for_locale("en").preferences));
    /// The windows the session lists now, on the first workspace.
    static WINDOWS: RefCell<Vec<OpenWindowRow>> = const { RefCell::new(Vec::new()) };
    /// The one runtime of the process, preferences configured as the composition root does.
    static RUNTIME: Option<QtRuntime> = QtRuntime::new("en", SchemeChoice::System)
        .ok()
        .inspect(|runtime| {
            let held = HELD.with(Rc::clone);
            let model = held.borrow().clone();
            runtime.configure_preferences(
                model,
                Rc::new(move || held.borrow().clone()),
                Rc::new(|| OpenWindows::Listed(WINDOWS.with(|windows| windows.borrow().clone()))),
                None,
                Rc::new(|_| Ok(())),
            );
        });
}

/// Whether Qt could not start (no display, no platform plugin): then nothing here can run.
pub fn qt_failed() -> bool {
    RUNTIME.with(Option::is_none)
}

/// Runs `f` on the one runtime of the process, shared with the tray tests.
pub fn with_runtime<T>(f: impl FnOnce(&QtRuntime) -> T) -> T {
    RUNTIME.with(|runtime| {
        f(runtime
            .as_ref()
            .expect("Qt started on the offscreen platform"))
    })
}

pub fn with_missing_integration() -> PreferencesModel {
    HELD.with(|model| {
        let mut model = model.borrow_mut();
        let previous = model.clone();
        tessera_ui::preferences::capture::missing_integration(&mut model);
        previous
    })
}

pub fn restore_integration(previous: PreferencesModel) {
    HELD.with(|model| *model.borrow_mut() = previous);
}

/// How many times the runtime opened or rebuilt the window over a fresh snapshot
/// (`bridge::open_window`); snapshots alone do not count: a look is not a rebuild.
fn rebuilds() -> usize {
    bridge::window_opens()
}

fn reload() {
    with_runtime(|runtime| runtime.activate_action(tessera_ui::PREFERENCES_RELOADED_ACTION));
    support::settle();
}

pub fn position_of(section: SectionId) -> i32 {
    let app = bridge::app().expect("the runtime built a window");
    let position = app
        .sections()
        .iter()
        .position(|shown| *shown == section)
        .unwrap_or_else(|| panic!("no {section:?} page"));
    i32::try_from(position).expect("a small index")
}

/// The object name of the focus-follows-mouse switch, on the Mouse page the window shows: the
/// settings panel names each row by the control the tree declares for it.
fn switch_name() -> String {
    const ANCHOR: &str = "general.focus-follows-mouse";
    let control = ANCHOR;
    format!("settings-row-{control}")
}

/// Opens the window on its Mouse page (or shows it again there), as the tray's action does.
pub fn open_on_mouse() -> shim::Root {
    open_on(SectionId::Mouse)
}

/// Opens the window on `section` (or shows it again there), as the tray's action does.
pub fn open_on(section: SectionId) -> shim::Root {
    with_runtime(|runtime| runtime.activate_action(&preferences_page_action(section)));
    support::settle();
    let window = with_runtime(QtRuntime::preferences_window).expect("the page action opened");
    assert_eq!(
        window.text_of("preferences", "visible").as_deref(),
        Some("true"),
        "the page action did not show the window"
    );
    window
}

/// Closes `window` as the reader does: it is only hidden.
fn close(window: shim::Root) {
    assert!(window.invoke("close"), "the window has no close()");
    support::settle();
    assert_eq!(
        window.text_of("preferences", "visible").as_deref(),
        Some("false"),
        "the window did not close"
    );
}

/// A tiled window on the first workspace.
fn firefox() -> OpenWindowRow {
    OpenWindowRow {
        identity: Default::default(),
        app_name: None,
        size: None,
        app: "Firefox".to_owned(),
        instance: "firefox".to_owned(),
        title: Some("Docs".to_owned()),
        placement: Some(WindowPlacement {
            output: None,
            state: tessera_ui::preferences::PlacementState::Tiled,
            ..WindowPlacement::new(tessera_core::layout::WindowId::new(1), 0)
        }),
        workspace: Some(0),
    }
}

crate::support::qt_tests! {
    /// With no window shown (none built yet, or one closed), a reload is answered and shows none.
    fn a_reload_is_answered_and_opens_no_window_by_itself() {
        with_runtime(|runtime| {
            assert!(runtime.has_action(tessera_ui::PREFERENCES_RELOADED_ACTION));
            assert!(
                runtime.preferences_window().is_none(),
                "the window exists before anybody asked for it"
            );
        });
        reload();
        with_runtime(|runtime| {
            assert!(
                runtime.take_failures().is_empty(),
                "no window was asked for"
            );
            assert!(
                runtime.preferences_window().is_none(),
                "a reload opened a window"
            );
        });
    }

    fn a_reload_shows_the_reloaded_value_on_the_page_the_window_is_on() {
        let window = open_on_mouse();
        let name = switch_name();
        let shown = || {
            support::wait_for("the switch", || window.text_of(&name, "checked"))
                .parse::<bool>()
                .expect("a boolean")
        };
        let before = shown();

        HELD.with(|held| held.borrow_mut().mouse.focus_follows_mouse = !before);
        reload();

        assert_eq!(shown(), !before, "the open page still shows the old value");
        assert_eq!(
            with_runtime(QtRuntime::preferences_window),
            Some(window),
            "a reload replaced the window"
        );
        assert_eq!(
            window
                .text_of("preferences", "section")
                .and_then(|text| text.parse().ok()),
            Some(position_of(SectionId::Mouse)),
            "a reload moved the window off its page"
        );
    }

    fn a_reload_that_switches_the_language_rebuilds_once() {
        open_on_mouse();
        let before = rebuilds();
        reload();
        assert_eq!(
            rebuilds() - before,
            1,
            "a reload alone rebuilds the window once"
        );

        let before = rebuilds();
        with_runtime(|runtime| runtime.set_language("pt-BR"));
        reload();
        assert_eq!(
            rebuilds() - before,
            1,
            "the switch and the reload rebuilt the window more than once"
        );
        with_runtime(|runtime| runtime.set_language("en"));
        support::settle();
    }

    /// A window the reader closed is only hidden. A reload (also run on a monitor hotplug)
    /// leaves it alone, as GTK does: it is neither rebuilt, shown nor presented, and it stays
    /// the one window of the process. Opening it again shows the configuration held by then,
    /// and an open one still follows a reload.
    fn a_reload_leaves_a_closed_window_closed_and_reopening_shows_the_held_value() {
        let window = open_on_mouse();
        let name = switch_name();
        let shown = || {
            support::wait_for("the switch", || window.text_of(&name, "checked"))
                .parse::<bool>()
                .expect("a boolean")
        };
        let visible = || window.text_of("preferences", "visible");
        let before = shown();
        close(window);

        HELD.with(|held| held.borrow_mut().mouse.focus_follows_mouse = !before);
        let taken = rebuilds();
        reload();
        assert_eq!(rebuilds(), taken, "a reload rebuilt a closed window");
        with_runtime(|runtime| {
            assert!(
                runtime.take_failures().is_empty(),
                "a reload of a closed window failed"
            );
            assert_eq!(
                runtime.preferences_window(),
                Some(window),
                "a reload replaced the closed window"
            );
        });
        assert_eq!(
            visible().as_deref(),
            Some("false"),
            "a reload showed the closed window"
        );

        assert_eq!(open_on_mouse(), window, "reopening built a second window");
        assert_eq!(shown(), !before, "the reopened window shows a stale value");

        HELD.with(|held| held.borrow_mut().mouse.focus_follows_mouse = before);
        let taken = rebuilds();
        reload();
        assert!(rebuilds() > taken, "a reload rebuilt no open window");
        assert_eq!(shown(), before, "the open window missed the reload");
    }

    /// A window that opened or closed on its own (`SESSION_CHANGED_ACTION`, sent by the poller):
    /// the open areas page lists the windows now; no new window state is built and the search
    /// the reader typed stays (only a reload reloads the whole window).
    fn a_session_change_lists_the_windows_now_on_the_open_areas_page() {
        assert!(
            with_runtime(|runtime| runtime.has_action(tessera_ui::SESSION_CHANGED_ACTION)),
            "the provider does not answer SESSION_CHANGED_ACTION"
        );
        HELD.with(|held| {
            held.borrow_mut().workspace_layout_rows = (0..2)
                .map(|workspace| WorkspaceLayoutRow {
                    workspace,
                    name: format!("Workspace {}", workspace + 1),
                    layout: LayoutId::Tall,
                })
                .collect();
        });
        WINDOWS.with(|windows| windows.borrow_mut().clear());
        with_runtime(|runtime| {
            runtime.activate_action(&preferences_page_action(SectionId::Session));
        });
        support::settle();
        let window = with_runtime(QtRuntime::preferences_window).expect("the page action opened");
        // The windows the page lists: the rows of its tree keyed by a window id.
        fn windows_of(node: &serde_json::Value, found: &mut Vec<u64>) {
            if node["name"] == "row"
                && let Some(id) = node["key"].as_str().and_then(|key| key.parse().ok())
            {
                found.push(id);
            }
            for child in node["children"].as_array().into_iter().flatten() {
                windows_of(child, found);
            }
        }
        let listed = || -> Option<Vec<u64>> {
            let data = window.text_of("areas-controller", "data")?;
            let data: serde_json::Value = serde_json::from_str(&data).ok()?;
            let mut found = Vec::new();
            windows_of(data.get("tree").filter(|tree| tree.is_object())?, &mut found);
            Some(found)
        };
        assert_eq!(
            support::wait_for("the areas page", listed),
            Vec::<u64>::new()
        );

        WINDOWS.with(|windows| windows.borrow_mut().push(firefox()));
        assert!(window.set_text("search", "text", "mouse"));
        support::settle();
        let taken = rebuilds();
        with_runtime(|runtime| runtime.activate_action(tessera_ui::SESSION_CHANGED_ACTION));
        support::settle();

        assert!(
            support::until(|| listed() == Some(vec![1])),
            "the open areas page did not list the window that opened: {:?}",
            listed()
        );
        assert_eq!(
            window.text_of("search", "text").as_deref(),
            Some("mouse"),
            "a session change cleared the search the reader typed"
        );
        assert_eq!(rebuilds(), taken, "a session change rebuilt the window");
    }

    /// The licence ends on its own, and the reader looks at a page that lists no window.
    fn the_sidebar_follows_a_session_change_on_a_page_that_lists_no_window() {
        use tessera_ui_test_support::test_support::extension::navigation_fixture::{register, update};
        let name = concat!(module_path!(), "::the_sidebar_follows_a_session_change_on_a_page_that_lists_no_window");
        // The sections are registered for the whole process.
        if !support::rerun::is_rerun() {
            let status = support::rerun::rerun_with_env(&["--exact", name], &[], &[]);
            assert!(status.success(), "{name} failed in its child run: {status}");
            return;
        }
        let held = HELD.with(Rc::clone);
        let paid = update(&mut held.borrow_mut(), false).iter().filter(|(_, offered)| !offered).count();
        assert!(paid > 0, "the fixture has no page that needs Pro");
        with_runtime(|runtime| {
            runtime.set_sections(register());
            let (model, snapshot) = (held.borrow().clone(), Rc::clone(&held));
            runtime.configure_preferences(
                model,
                Rc::new(move || snapshot.borrow().clone()),
                Rc::new(|| OpenWindows::Listed(Vec::new())),
                None,
                Rc::new(|_| Ok(())),
            );
        });
        let pages = [SectionId::About, SectionId::Layouts];
        let rows = pages.map(|page| {
            let window = open_on(page);
            let count = || window.text_of("sections", "count").expect("the sidebar").parse::<usize>().expect("a count");
            let free = count();
            update(&mut held.borrow_mut(), true);
            reload();
            assert_eq!(count(), free + paid, "{page:?}: the pages of Pro are not there to leave");
            let follow = |active| {
                update(&mut held.borrow_mut(), active);
                with_runtime(|runtime| runtime.activate_action(tessera_ui::SESSION_CHANGED_ACTION));
                support::settle();
                count() - free
            };
            let rows = (page, follow(false), follow(true));
            update(&mut held.borrow_mut(), false);
            reload();
            rows
        });
        assert_eq!(rows, pages.map(|page| (page, 0, paid)), "the rows of Pro after it ended and after it came back");
    }

    /// A desktop that has colours for one appearance only.
    fn a_chosen_scheme_is_drawn_on_a_desktop_of_the_other_one() {
        use tessera_ui::color_scheme::SchemeChoice::{Dark, Light, System};
        use tessera_ui::toolkit::names::Color;
        const LIGHT: (i32, i32) = (0xef_f0_f1, 0x23_26_29);
        const DARK: (i32, i32) = (0x20_23_26, 0xfc_fc_fc);
        assert!(with_runtime(|_| true));
        let rgb = |color: i32| {
            [16, 8, 0].map(|shift| f64::from((color >> shift) & 0xff))
        };
        for (choice, desktop) in [(Dark, LIGHT), (Light, DARK)] {
            let [face, ink, link] = shim::scheme_on_desktop(choice, desktop, false);
            assert_eq!(rgb(ink)[1] > rgb(face)[1], choice == Dark, "{choice:?}");
            // A scheme file of the desktop brings the link colour of that scheme with it.
            let core_face = Color::WindowBackground.srgb(choice == Dark).map(f64::from);
            let texts = if rgb(face) == core_face { vec![ink, link] } else { vec![ink] };
            for text in texts {
                let ratio = tessera_ui::wcag::contrast_ratio(rgb(text), rgb(face));
                assert!(ratio >= tessera_ui::wcag::AA_NORMAL_TEXT_RATIO, "{choice:?}: {text:06x} on {face:06x} has {ratio:.2}:1");
            }
        }
        let kept = |choice, desktop, high_contrast| {
            let [face, ink, _] = shim::scheme_on_desktop(choice, desktop, high_contrast);
            (face, ink)
        };
        for desktop in [LIGHT, DARK] {
            assert_eq!(kept(System, desktop, false), desktop);
            for choice in [System, Light, Dark] {
                assert_eq!(
                    kept(choice, desktop, true),
                    desktop,
                    "{choice:?} took the colours of high contrast away"
                );
            }
        }
    }

    /// Each KDE desktop has a scheme file for the appearance it does not show.
    fn a_link_of_a_chosen_scheme_has_the_colour_of_the_scheme_file() {
        let name = concat!(module_path!(), "::a_link_of_a_chosen_scheme_has_the_colour_of_the_scheme_file");
        if !support::rerun::is_rerun() {
            let data = tempfile::tempdir().expect("a data folder");
            let schemes = data.path().join("color-schemes");
            std::fs::create_dir(&schemes).expect("a folder for the schemes");
            for (file, roles) in [
                ("BreezeDark", ["32,35,38", "252,252,252", "29,153,243"]),
                ("BreezeLight", ["239,240,241", "35,38,41", "41,128,185"]),
            ] {
                let [face, ink, link] = roles;
                std::fs::write(
                    schemes.join(format!("{file}.colors")),
                    format!("[Colors:Window]\nBackgroundNormal={face}\nForegroundNormal={ink}\nForegroundLink={link}\n"),
                )
                .expect("a scheme");
            }
            let system = std::env::var_os("XDG_DATA_DIRS").unwrap_or("/usr/local/share:/usr/share".into());
            let dirs = std::env::join_paths(
                std::iter::once(data.path().to_owned()).chain(std::env::split_paths(&system)),
            )
            .expect("the data folders");
            let envs = [("XDG_DATA_DIRS", dirs.as_os_str())];
            let status = support::rerun::rerun_with_env(&["--exact", name], &envs, &[]);
            assert!(status.success(), "{name} failed in its child run: {status}");
            return;
        }
        let window = open_on_mouse();
        let dark = [0x20_23_26, 0xfc_fc_fc, 0x1d_99_f3];
        let light = [0xef_f0_f1, 0x23_26_29, 0x29_80_b9];
        for (choice, [face, ink, _], chosen) in [
            (SchemeChoice::Dark, light, dark),
            (SchemeChoice::Light, dark, light),
        ] {
            assert_eq!(shim::scheme_on_desktop(choice, (face, ink), false), chosen, "{choice:?}");
        }
        // Kirigami reads its colours from the file that Tessera publishes. A choice that the desktop
        // already shows publishes none: the scheme of the desktop stays.
        let (choice, face, link) = match window.text_of("preferences", "dark").as_deref() {
            Some("true") => (SchemeChoice::Light, [239, 240, 241], [41, 128, 185]),
            _ => (SchemeChoice::Dark, [32, 35, 38], [29, 153, 243]),
        };
        println!("the test chooses {choice:?}");
        let free = [0xc2, 0x41, 0x0f];
        tessera_ui::plugin::notify_scheme(choice);
        support::settle();
        let plain = std::fs::read_to_string(shim::scheme_path()).expect("the selected scheme");
        tessera_ui::plugin::notify_accent(Some(free));
        support::settle();
        let (fill, ink) = tessera_ui::accent::accent_fill(free);
        let hex = tessera_ui::accent::to_hex;
        let published = published_scheme(&hex(face)[1..], &hex(fill)[1..]);
        let triple = |[r, g, b]: [u8; 3]| format!("{r},{g},{b}");
        assert!(published.contains(&format!(
            "[Colors:Selection]\nBackgroundNormal={}\nForegroundNormal={}\n", triple(fill), triple(ink)
        )), "the selected scheme did not publish both free-colour roles: {published}");
        let link = format!("\nForegroundLink={}\n", triple(link));
        assert_eq!(plain.matches(&link).count(), 3, "the chosen scheme's native link is present");
        assert_eq!(
            published.matches(&link).count(),
            3,
            "the window, the view or the button set has another link colour: {published}"
        );
    }

    fn a_scheme_change_forces_the_appearance_the_choice_names() {
        use tessera_ui::color_scheme::SchemeChoice;
        let window = open_on_mouse();
        let initial_dark = window.text_of("preferences", "dark");
        println!("the desktop is dark: {initial_dark:?}");
        let colors = || (shim::window_background(), shim::window_text());
        let desktop = colors();
        let brightness = |(red, green, blue): (u8, u8, u8)| {
            u32::from(red) * 299 + u32::from(green) * 587 + u32::from(blue) * 114
        };
        let ink_over_face =
            || brightness(shim::window_text()).cmp(&brightness(shim::window_background()));

        tessera_ui::plugin::notify_scheme(SchemeChoice::Light);
        support::settle();
        tessera_ui::plugin::notify_scheme(SchemeChoice::Dark);
        support::settle();
        assert_eq!(
            window.text_of("preferences", "dark").as_deref(),
            Some("true"),
            "forced dark did not draw dark"
        );
        assert_eq!(
            ink_over_face(),
            std::cmp::Ordering::Greater,
            "the text of forced dark is not lighter than its window"
        );
        tessera_ui::plugin::notify_scheme(SchemeChoice::Light);
        support::settle();
        assert_eq!(
            window.text_of("preferences", "dark").as_deref(),
            Some("false"),
            "forced light did not draw light"
        );
        assert_eq!(
            ink_over_face(),
            std::cmp::Ordering::Less,
            "the text of forced light is not darker than its window"
        );
        tessera_ui::plugin::notify_scheme(SchemeChoice::System);
        support::settle();
        assert_eq!(
            window.text_of("preferences", "dark"),
            initial_dark,
            "System did not put the live theme back"
        );
        assert_eq!(colors(), desktop, "System did not put the colours back");
        // The scheme file Kirigami reads must name every set an accent-painted widget draws
        // from: a set it leaves out falls back to the Breeze defaults (teal highlight, light
        // cards under forced dark).
        // The selected caption pairs with the neutral free-colour face, not the mark shade.
        let free = [0xc2, 0x41, 0x0f];
        tessera_ui::plugin::notify_accent(Some(free));
        let ([ar, ag, ab], _) = tessera_ui::accent::accent_fill(free);
        support::settle();
        shim::set_window_background((0x10, 0x20, 0x30));
        support::settle();
        let published = published_scheme("102030", &format!("{ar:02x}{ag:02x}{ab:02x}"));
        assert!(
            published.contains("[Colors:Window]\nBackgroundNormal=16,32,48\n"),
            "the window set went missing from {published}"
        );
        assert!(
            published.contains("[Colors:View]\nBackgroundNormal=16,32,48\n"),
            "the set a card segment draws from went missing from {published}"
        );
        assert!(published.contains("[Colors:Button]\n"), "{published}");
        assert!(
            published.contains(&format!("[Colors:Selection]\nBackgroundNormal={ar},{ag},{ab}\n")),
            "chosen lines fell back to the theme default instead of the accent in force: {published}"
        );
        // An accent change republishes: the old name would keep KSharedConfig's cached parse.
        // Over a dark face the accent in force is the drawn shade of the request, and the file
        // name keys on that.
        tessera_ui::plugin::notify_accent(Some([0x1d, 0x9e, 0x04]));
        support::settle();
        let (hr, hg, hb) = shim::highlight();
        let published = published_scheme("102030", &format!("{hr:02x}{hg:02x}{hb:02x}"));
        assert!(
            published.contains(&format!("[Colors:Selection]\nBackgroundNormal={hr},{hg},{hb}\n")),
            "an accent refresh left the scheme file behind: {published}"
        );
        tessera_ui::plugin::notify_accent(None);
        tessera_ui::plugin::notify_scheme(SchemeChoice::System);
        support::settle();
        close(window);
    }

    fn keep_the_colour_scheme_file_in_the_folder_of_the_user() {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let window = open_on_mouse();
        let original = shim::window_background();
        let face = (original.0 ^ 0xff, original.1, original.2);
        shim::set_window_background(face);
        let first = shim::scheme_path();
        let folder = first.parent().expect("scheme folder");
        let parent = folder.parent().expect("runtime folder");
        match std::env::var_os("XDG_RUNTIME_DIR") {
            Some(runtime) => assert_eq!(parent, std::path::Path::new(&runtime)),
            // Without a login session, as in a container, Qt makes a folder for the user.
            None => {
                let name = parent.file_name().expect("folder name").to_string_lossy();
                assert!(name.starts_with("runtime-"), "{parent:?}");
                assert_eq!(parent.metadata().expect("runtime folder").uid(), folder.metadata().expect("folder").uid());
            }
        }
        let metadata = folder.symlink_metadata().expect("private folder");
        assert!(metadata.is_dir());
        assert_eq!(metadata.permissions().mode() & 0o777, 0o700);
        assert_eq!(metadata.uid(), first.metadata().expect("scheme file").uid());
        assert!(first.symlink_metadata().expect("scheme").is_file());
        let contents = std::fs::read(&first).expect("published file");
        shim::set_window_background(face);
        // The same roles keep their file: a new name would make the desktop theme read it again.
        assert_eq!(shim::scheme_path(), first);
        assert_eq!(std::fs::read(&first).expect("published file"), contents);
        tessera_ui::plugin::notify_scheme(SchemeChoice::System);
        support::settle();
        close(window);
    }
}

/// Read exactly the file the application named for these roles.
fn published_scheme(face: &str, highlight: &str) -> String {
    let path = shim::scheme_path();
    let name = path.file_name().expect("scheme name").to_string_lossy();
    assert!(
        name.starts_with(&format!("tessera-scheme-{face}-")),
        "{name}"
    );
    assert!(name.contains(&format!("-{highlight}-")), "{name}");
    std::fs::read_to_string(path).expect("published scheme")
}
