// SPDX-License-Identifier: GPL-3.0-or-later
//! Qt/KDE preferences preview for capture evidence: opens the real Preferences
//! window on one page and hands its window id to the capture script.
//!
//! Build with `--features probe` (the harness does) so the event loop settles.
//!
//! Env:
//!   TESSERA_PREVIEW_PAGE=areas|layouts|rules|appearance|shortcuts|mouse|application|about
//!   TESSERA_PREVIEW_SIZE=<w>x<h>       content size in px (default 1120x780)
//!   TESSERA_PREVIEW_WID=<file>         written as "<frame xid> <client xid>" once the window maps
//!   TESSERA_PREVIEW_DONE=<file>        the script touches it after the grab; the preview then exits
//!   TESSERA_PREVIEW_HOLD=<secs>        how long the window stays open without DONE (default 30)
//!   TESSERA_PREVIEW_GRAB=<png>         write the window's own render there and exit (offscreen)
//!   TESSERA_PREVIEW_SEARCH=<text>      typed in the sidebar search (probe feature)
//!   TESSERA_PREVIEW_SCROLL=<px>        Rules page scrolled by <px> (probe feature)
//!   TESSERA_PREVIEW_SWITCH_TO=<page>   page scrolled to its end, then a switch to <page>
//!                                      (probe feature); a comma separates several pages
//!   TESSERA_PREVIEW_DUMP=<file>        visible item tree, tab-separated (probe feature)
//!   TESSERA_PREVIEW_APPEARANCE=light|dark  drawn with the KDE colour scheme of that appearance
//!                                      over the platform theme (dark falls back to the dark
//!                                      Adwaita palette), unless QT_QPA_PLATFORMTHEME is set
//!   TESSERA_PREVIEW_STATE=<name>       a state below, a shared no-control state, or one of the two HUD capture states
//!   TESSERA_PREVIEW_MEASURE_INTERACTION=hover|pressed  the pointer over "New rule" of the Rules page, or holding it (probe feature)
//!   TESSERA_PREVIEW_STATE_EVIDENCE=<file> writes `{"present": boolean}`: the HUD window is up, or the button reads the pointer (probe feature)
//!   TESSERA_LANG=<tag>                 model language (default pt-BR)
//!
//! The preview accepts no edit and keeps the window up until `TESSERA_PREVIEW_DONE`
//! appears or 30 seconds pass, so the script can photograph it.

#[cfg(all(target_os = "linux", tessera_qt_available))]
pub(crate) mod imp {
    use std::rc::Rc;
    #[cfg(feature = "probe")]
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use tessera_core::actions::ConfigurableAction;
    #[cfg(feature = "probe")]
    use tessera_core::geometry::Rect;
    use tessera_core::layout::LayoutId;
    #[cfg(feature = "probe")]
    use tessera_ui::hud::{Hud, HudNotice};
    use tessera_ui::preferences::{
        AboutPaneModel, DiagnosticSummary, DisplayServer, Margins, OpenWindowRow, OpenWindows,
        SessionKind, ShortcutCollisionRow, ShortcutRegistration, WindowManagerId, WindowPlacement,
        WorkspaceAssignmentRow, WorkspaceLayoutRow,
    };
    use tessera_ui::preferences::{ArrangementChoice, PreferencesChange};
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::view_model::{UiModel, UiStyleChoice};
    use tessera_ui::{ChangeFailure, Design, HudSurface, SectionId};
    #[cfg(feature = "probe")]
    use tessera_ui_qt::hud::QtHud;
    use tessera_ui_qt::platform::bridge;
    use tessera_ui_qt::platform::shim;
    use tessera_ui_qt::preferences::window::Services;
    use tessera_ui_qt::runtime::PREFERENCES_URL;

    /// The facts of a Plasma session on Wayland. The interface has the name the application gives it.
    fn about(localizer: &tessera_i18n::Localizer) -> AboutPaneModel {
        use tessera_ui::UiProviderFactory as _;
        let toolkit = tessera_ui_qt::QtProvider.toolkit().unwrap_or_default();
        AboutPaneModel {
            ui_provider: tessera_ui::Desktop::Plasma.about_provider(&toolkit),
            toolkit_version: String::new(),
            session: SessionKind::Desktop {
                desktop: Some(vec!["Plasma".to_owned()]),
                display: Some(DisplayServer::Wayland),
            },
            window_manager: WindowManagerId::KWin,
            language: tessera_i18n::language_name(localizer.locale()),
        }
    }

    fn hud_count_state(name: &str) -> Option<bool> {
        match name {
            "10-aviso-na-tela-troca-de-layout" => Some(false),
            "10-aviso-na-tela-com-contagem-de-janelas" => Some(true),
            _ => None,
        }
    }

    /// `tessera_qt_windows` writes `name class shown|hidden`. The HUD is present when that window is shown.
    #[cfg(any(test, feature = "probe"))]
    fn hud_window_shown(report: &str) -> bool {
        report.lines().any(|line| {
            let mut fields = line.split_whitespace();
            fields.next() == Some("hud") && fields.nth(1) == Some("shown")
        })
    }

    #[cfg(feature = "probe")]
    fn capture_hud_state(
        name: &str,
        page: SectionId,
        width: i32,
        height: i32,
        lang: &str,
        drawn: &DrawnValues,
    ) -> Option<QtHud> {
        let with_count = hud_count_state(name)?;
        let state_page = if with_count {
            SectionId::Application
        } else {
            SectionId::Session
        };
        assert_eq!(page, state_page, "{name} is a HUD state for {state_page:?}");
        let localizer = Arc::new(tessera_i18n::Localizer::with_locale(lang));
        let notice = std::env::var("TESSERA_NOTICE_CAPTURE_KIND")
            .ok()
            .and_then(|kind| {
                tessera_ui_test_support::conformance::preview_notice(&kind, &localizer)
            })
            .unwrap_or_else(|| {
                HudNotice::layout_card(LayoutId::Tall, None, with_count.then_some(3), &localizer)
            });
        hud.place_within(
            Rect::new(0, 0, width as u32, height as u32).expect("preview work area is non-empty"),
        );
        hud.show(&Hud::tree(&notice));
        Some(hud)
    }

    struct PreviewPicker(OpenWindowRow);

    impl tessera_ui::preferences::WindowPicker for PreviewPicker {
        fn begin(
            &self,
            done: Box<dyn FnOnce(tessera_ui::preferences::ClickPickOutcome)>,
        ) -> Result<(), tessera_ui::preferences::PickStartError> {
            done(tessera_ui::preferences::ClickPickOutcome::Picked(Box::new(
                self.0.clone(),
            )));
            Ok(())
        }

        fn cancel(&self) {}
    }

    /// The sample text in the language of the capture: the reference is English.
    fn tr(lang: &str, pt: &str) -> String {
        match (lang.starts_with("en"), pt) {
            (true, "Caixa de entrada") => "Inbox",
            (true, "Documentação do projeto") => "Project documentation",
            (true, "tessera — desenvolvimento") => "tessera — development",
            (true, "Preferências — desenho") => "Preferences — design",
            (true, "Calculadora") => "Calculator",
            (true, "Arquivos") => "Files",
            (true, "Caixa de ferramentas") => "Toolbox",
            (true, "^Caixa de ferramentas") => "^Toolbox",
            _ => pt,
        }
        .to_owned()
    }

    fn sample_windows(lang: &str) -> Vec<OpenWindowRow> {
        let row = |app_id: &str,
                   name: &str,
                   title: Option<&str>,
                   window: u64,
                   area: u32,
                   output: u32,
                   floating: bool| OpenWindowRow {
            identity: tessera_core::model::ApplicationIdentity::from_wm_class(app_id),
            app_name: Some(tr(lang, name)),
            size: None,
            app: app_id.to_owned(),
            instance: app_id.to_lowercase(),
            title: title.map(|title| tr(lang, title)),
            placement: Some(WindowPlacement {
                output: Some(output),
                state: if floating {
                    tessera_ui::preferences::PlacementState::Floating
                } else {
                    tessera_ui::preferences::PlacementState::Tiled
                },
                scratchpad: app_id == "org.kde.kcalc",
                ..WindowPlacement::new(tessera_core::layout::WindowId::new(window), area)
            }),
            workspace: Some(area),
        };
        vec![
            row(
                "org.mozilla.firefox",
                "Firefox",
                Some("Caixa de entrada"),
                7,
                2,
                1,
                false,
            ),
            row(
                "org.mozilla.firefox",
                "Firefox",
                Some("Documentação do projeto"),
                1,
                0,
                1,
                false,
            ),
            row(
                "org.kde.konsole",
                "Terminal",
                Some("tessera — desenvolvimento"),
                2,
                0,
                1,
                false,
            ),
            row(
                "org.kde.kate",
                "Editor",
                Some("Preferências — desenho"),
                3,
                0,
                1,
                false,
            ),
            row(
                "org.kde.kcalc",
                "Calculadora",
                Some("Calculadora"),
                4,
                0,
                1,
                true,
            ),
            row(
                "org.kde.kate",
                "Editor",
                Some("tessera-ui — navigation.rs"),
                5,
                1,
                1,
                false,
            ),
            row(
                "org.kde.dolphin",
                "Arquivos",
                Some("Downloads"),
                6,
                1,
                1,
                false,
            ),
            row(
                "org.gimp.GIMP",
                "Gimp",
                Some("Caixa de ferramentas"),
                8,
                2,
                2,
                false,
            ),
        ]
    }

    fn page(name: &str) -> SectionId {
        match name {
            "application" | "aplicativo" => SectionId::Application,
            "areas" | "session" => SectionId::Session,
            "layouts" => SectionId::Layouts,
            "rules" | "regras" => SectionId::Rules,
            "spacing" | "aparencia" => SectionId::Spacing,
            "shortcuts" | "atalhos" => SectionId::Shortcuts,
            "mouse" => SectionId::Mouse,
            "about" | "sobre" => SectionId::About,
            other => SectionId::from_id(other).unwrap_or_else(|| panic!("unknown page {other}")),
        }
    }

    /// The frame (window-manager parent) of the X11 window `client`, or `client` itself.
    fn frame_of(client: u64) -> u64 {
        std::process::Command::new("xwininfo")
            .args(["-id", &client.to_string()])
            .output()
            .ok()
            .and_then(|out| {
                let text = String::from_utf8_lossy(&out.stdout);
                text.lines()
                    .find_map(|line| line.trim().strip_prefix("Parent window id: "))
                    .and_then(|rest| rest.trim().strip_prefix("0x"))
                    .and_then(|hex| u64::from_str_radix(hex, 16).ok())
            })
            .filter(|&parent| parent != 0)
            .unwrap_or(client)
    }

    /// Deletes the window on every way out of `main`: its render thread must stop before `exit`
    /// unloads EGL under the last frame.
    struct DeleteOnExit(shim::Root);

    impl Drop for DeleteOnExit {
        fn drop(&mut self) {
            self.0.invoke("deleteLater");
            shim::flush_deferred_deletes();
        }
    }

    fn settle() {
        #[cfg(feature = "probe")]
        shim::process_events(Duration::from_millis(200));
        #[cfg(not(feature = "probe"))]
        std::thread::sleep(Duration::from_millis(500));
    }

    /// [`settle`] that, with `TESSERA_PREVIEW_SLOTS`, prints each picture's rectangle in the
    /// window every time it changes, in order with the player's first-frame lines.
    #[cfg(feature = "probe")]
    fn settle_logging_slots(root: shim::Root) {
        if std::env::var_os("TESSERA_PREVIEW_SLOTS").is_none() {
            return settle();
        }
        let mut last = String::new();
        for _ in 0..12 {
            shim::process_events(Duration::from_millis(16));
            // Columns of the dump: depth, class, name, x, y, width, height.
            let slots: String = root
                .tree_dump()
                .unwrap_or_default()
                .lines()
                .map(|line| line.split('\t').take(7).collect::<Vec<_>>())
                .filter(|cell| cell.len() == 7 && cell[1].contains("Artwork"))
                .map(|cell| format!("first-frame slot={} rect={:?}\n", cell[2], &cell[3..]))
                .collect();
            if slots != last {
                eprint!("{slots}");
                last = slots;
            }
        }
    }

    /// Drives every step of `state` against the live QML tree, matching each control by the
    /// text or accessible name it shows.
    #[cfg(feature = "probe")]
    fn press_steps(
        root: shim::Root,
        localizer: &Localizer,
        state: &tessera_ui::preferences::capture::State,
    ) {
        use tessera_ui::preferences::capture::{Needle, Step};
        let unquote = |raw: &str| raw.trim_matches('"').replace("\\\"", "\"");
        let find_named = |needle: &Needle,
                          nth: usize,
                          loose: bool,
                          accept: &dyn Fn(&str) -> bool|
         -> Option<String> {
            let dump = root.tree_dump().unwrap_or_default();
            dump.lines()
                .filter_map(|line| {
                    let fields: Vec<&str> = line.split('\t').collect();
                    let class = fields.get(1)?;
                    let name = fields.get(2)?;
                    let shown = fields.get(7)?;
                    let accessible = fields.get(16).map(|s| unquote(s)).unwrap_or_default();
                    (accept(class)
                        && !name.is_empty()
                        && (needle.matches(shown, loose) || needle.matches(&accessible, loose)))
                    .then(|| (*name).to_owned())
                })
                .nth(nth)
        };
        for step in state.steps {
            match step {
                Step::Press(text, nth) | Step::Keyboard(text, nth) => {
                    let needle = text.needle(localizer);
                    let is_button = |class: &str| class.contains("Button") || class.contains("Row");
                    let press = || {
                        find_named(&needle, *nth, false, &is_button)
                            .or_else(|| find_named(&needle, *nth, true, &is_button))
                            .is_some_and(|name| root.emit(&name, "clicked"))
                    };
                    assert!(retry(press), "{}: no button shows {needle:?}", state.name);
                }
                Step::Flip(text, nth) => {
                    let needle = text.needle(localizer);
                    let is_switch = |class: &str| {
                        class.contains("Switch") || class.contains("Check") || class.contains("Row")
                    };
                    let flip = || {
                        find_named(&needle, *nth, false, &is_switch)
                            .or_else(|| find_named(&needle, *nth, true, &is_switch))
                            .is_some_and(|name| {
                                root.emit(&name, "toggle") || root.emit(&name, "clicked")
                            })
                    };
                    assert!(retry(flip), "{}: no switch shows {needle:?}", state.name);
                }
                Step::Choose(text, index) => {
                    let needle = text.needle(localizer);
                    let is_choice =
                        |class: &str| class.contains("ComboBox") || class.contains("Choice");
                    let idx = i32::try_from(*index).expect("choice index fits i32");
                    let choose = || {
                        find_named(&needle, 0, false, &is_choice)
                            .or_else(|| find_named(&needle, 0, true, &is_choice))
                            .is_some_and(|name| {
                                root.activate(&name, idx) || root.emit_int(&name, "activated", idx)
                            })
                    };
                    assert!(retry(choose), "{}: no choice shows {needle:?}", state.name);
                }
                Step::Segment(text) => {
                    let needle = text.needle(localizer);
                    let is_seg = |class: &str| class.contains("Button") || class.contains("Tab");
                    let pick = || {
                        find_named(&needle, 0, true, &is_seg)
                            .is_some_and(|name| root.emit(&name, "clicked"))
                    };
                    assert!(retry(pick), "{}: no segment shows {needle:?}", state.name);
                }
                Step::Type(text, typed) => {
                    let needle = text.needle(localizer);
                    let is_field = |class: &str| {
                        class.contains("TextField")
                            || class.contains("TextInput")
                            || class.contains("Entry")
                            || class.contains("Search")
                    };
                    let enter = || {
                        find_named(&needle, 0, false, &is_field)
                            .or_else(|| find_named(&needle, 0, true, &is_field))
                            .is_some_and(|name| {
                                let written = root.set_text(&name, "text", typed);
                                if written {
                                    let _ = root.emit(&name, "accepted")
                                        || root.emit(&name, "editingFinished");
                                }
                                written
                            })
                    };
                    assert!(retry(enter), "{}: no field shows {needle:?}", state.name);
                }
                Step::Wait(ms) => {
                    shim::process_events(Duration::from_millis(*ms));
                }
            }
            settle();
        }
    }

    /// Tries `step` until it works: the page's panel loads a moment after the section opens.
    fn retry(step: impl Fn() -> bool) -> bool {
        let until = Instant::now() + Duration::from_secs(10);
        while !step() {
            if Instant::now() >= until {
                return false;
            }
            settle();
        }
        true
    }

    /// How the window takes the scheme `appearance` names when the caller chose no platform
    /// theme. The preview keeps the platform theme, so its fonts and control sizes are the same in
    /// both schemes, and swaps only the colours: to the KDE colour scheme `colors` of that
    /// appearance when the system ships one (the session's own scheme may be either).
    #[derive(Debug, PartialEq)]
    enum Scheme {
        /// The platform as it is.
        Platform,
        /// The platform theme with the colours of this colour scheme file.
        KdeColors(std::path::PathBuf),
        /// shortcut: the dark Adwaita palette (`gtk3` platform theme) changes the fonts and the
        /// control sizes too; it only serves a host without the KDE colour schemes.
        Adwaita,
    }

    fn scheme(
        appearance: Option<&str>,
        platform_theme: Option<&str>,
        colors: Option<std::path::PathBuf>,
    ) -> Scheme {
        match (appearance, platform_theme, colors) {
            (Some("light" | "dark"), None, Some(colors)) => Scheme::KdeColors(colors),
            (Some("dark"), None, None) => Scheme::Adwaita,
            _ => Scheme::Platform,
        }
    }

    /// The KDE colour scheme file of `appearance` the system ships, if any.
    fn breeze(appearance: &str) -> Option<std::path::PathBuf> {
        let file = match appearance {
            "light" => "BreezeLight.colors",
            "dark" => "BreezeDark.colors",
            _ => return None,
        };
        let dirs = std::env::var("XDG_DATA_DIRS")
            .ok()
            .filter(|dirs| !dirs.is_empty())
            .unwrap_or_else(|| "/usr/local/share:/usr/share".to_owned());
        std::env::split_paths(&dirs)
            .map(|dir| dir.join("color-schemes").join(file))
            .find(|path| path.exists())
    }

    /// Sets the environment Qt starts with for `scheme`. The KDE platform theme reads its colours
    /// from `kdeglobals`, so a private configuration home holds the user's `kdeglobals` with the
    /// colour groups of the scheme over it.
    fn apply(scheme: Scheme) {
        let vars: Vec<(&str, std::ffi::OsString)> = match scheme {
            Scheme::Platform => Vec::new(),
            Scheme::Adwaita => vec![
                ("QT_QPA_PLATFORMTHEME", "gtk3".into()),
                ("GTK_THEME", "Adwaita:dark".into()),
            ],
            Scheme::KdeColors(colors) => {
                let home = std::env::var_os("XDG_CONFIG_HOME")
                    .map(std::path::PathBuf::from)
                    .or_else(|| std::env::home_dir().map(|home| home.join(".config")))
                    .unwrap_or_default();
                let mut globals =
                    std::fs::read_to_string(home.join("kdeglobals")).unwrap_or_default();
                globals.push('\n');
                globals.push_str(
                    &std::fs::read_to_string(&colors).expect("the colour scheme file is readable"),
                );
                let config = std::env::temp_dir()
                    .join(format!("tessera-preview-colors-{}", std::process::id()));
                std::fs::create_dir_all(&config).expect("the private configuration home is made");
                std::fs::write(config.join("kdeglobals"), globals)
                    .expect("the private kdeglobals is written");
                vec![("XDG_CONFIG_HOME", config.into_os_string())]
            }
        };
        for (key, value) in vars {
            // SAFETY: the preview has started no thread yet; Qt reads these when it starts below.
            unsafe { std::env::set_var(key, value) };
        }
    }

    /// Opens the window with the sections of `extension`, in the state it leaves.
    pub fn main(
        tessera_ui_test_support::test_support::extension::PreviewExtension {
            sections: extension,
            reference,
        }: tessera_ui_test_support::test_support::extension::PreviewExtension,
    ) {
        let appearance = std::env::var("TESSERA_PREVIEW_APPEARANCE").ok();
        let platform_theme = std::env::var("QT_QPA_PLATFORMTHEME").ok();
        apply(scheme(
            appearance.as_deref(),
            platform_theme.as_deref(),
            appearance.as_deref().and_then(breeze),
        ));
        let page = page(&std::env::var("TESSERA_PREVIEW_PAGE").unwrap_or_else(|_| "areas".into()));
        let lang = std::env::var("TESSERA_LANG").unwrap_or_else(|_| "pt-BR".to_owned());
        let (mut width, mut height) = (1120i32, 780i32);
        if let Some((w, h)) = std::env::var("TESSERA_PREVIEW_SIZE").ok().and_then(|size| {
            size.split_once('x')
                .map(|(w, h)| (w.to_owned(), h.to_owned()))
        }) {
            width = w.parse().expect("TESSERA_PREVIEW_SIZE width is a number");
            height = h.parse().expect("TESSERA_PREVIEW_SIZE height is a number");
        }

        tessera_ui_qt::init();
        let args = vec!["tessera-preferences-preview".to_owned()];
        assert!(
            shim::app_new(&args, tessera_ui::APPLICATION_ID),
            "the Qt application starts"
        );

        let localizer = tessera_i18n::Localizer::with_locale(&lang);
        let mut prefs = UiModel::for_locale(&lang).preferences;
        prefs.drawn = DrawnValues::for_design(Design::Kde);
        tessera_ui::preferences::preview_monitors(&mut prefs);
        prefs.about = about(&localizer);
        tessera_ui::preferences::capture::reference(&mut prefs);
        reference(&mut prefs);
        // Reuse the shared fixtures for static states and native moves.
        let shared = std::env::var("TESSERA_PREVIEW_STATE")
            .ok()
            .and_then(|name| tessera_ui::preferences::capture::find(&name));
        if let Some(state) = shared {
            (state.prepare)(&mut prefs);
        }
        let page = shared.map_or(page, |state| state.page);
        prefs.general.language = None;
        prefs.general.ui_styles = vec![
            UiStyleChoice::AUTO,
            UiStyleChoice {
                style: tessera_settings::UiStyle::new("adwaita"),
                label_id: tessera_i18n::ids::UI_UI_STYLE_ADWAITA,
            },
            UiStyleChoice {
                style: tessera_settings::UiStyle::new("gtk"),
                label_id: tessera_i18n::ids::UI_UI_STYLE_GTK,
            },
            UiStyleChoice {
                style: tessera_settings::UiStyle::new("qt"),
                label_id: tessera_i18n::ids::UI_UI_STYLE_QT,
            },
        ];
        // Application page: the autostart on and the overlay notices.
        prefs.general.notification_style = tessera_settings::NotificationStyle::Hud;
        prefs.application.autostart = tessera_ui::autostart::AutostartState::Enabled;
        prefs.general.window_margins = true;
        // KWin hides decorations, so the Spacing page offers the title-bars section.
        prefs.general.decorations_support =
            tessera_ui::preferences::DecorationsSupport::Supported {
                refusals: Vec::new(),
            };
        prefs.general.window_margin_size = 10;
        // Appearance captures: 12 from the screen edges.
        prefs.general.screen_padding = Margins {
            top: 12,
            right: 12,
            bottom: 12,
            left: 12,
        };
        prefs.mouse.mouse_swaps_windows = true;
        prefs.mouse.mouse_resizes_windows = true;
        // Shortcuts page: one combination the system already uses, which the
        // "Conflitos (1)" chip and the banner show.
        let colliding = ConfigurableAction::ALL[0].action_id().to_owned();
        prefs.shortcuts.registration = ShortcutRegistration::Registered;
        prefs.shortcuts.collisions = vec![ShortcutCollisionRow {
            accelerator: prefs.shortcuts.command_accelerators[&colliding].clone(),
            command: colliding,
            owner: "org.kde.kglobalaccel".to_owned(),
        }];
        prefs.layouts.active_cycle = vec![
            LayoutId::Tall,
            LayoutId::Wide,
            LayoutId::Column,
            LayoutId::Maximized,
        ];
        // The first-frame measurement of one card: the Layouts page draws one card of its
        // cycle, on the same path as every other.
        if std::env::var_os("TESSERA_PREVIEW_ISOLATED_CARD").is_some() {
            prefs.layouts.active_cycle.truncate(1);
        }
        prefs.workspace_layout_rows = vec![
            WorkspaceLayoutRow {
                workspace: 0,
                name: tessera_i18n::workspace_name(&localizer, 1),
                layout: LayoutId::Tall,
            },
            WorkspaceLayoutRow {
                workspace: 1,
                name: tessera_i18n::workspace_name(&localizer, 2),
                layout: LayoutId::Wide,
            },
            WorkspaceLayoutRow {
                workspace: 2,
                name: tessera_i18n::workspace_name(&localizer, 3),
                layout: LayoutId::Column,
            },
        ];
        prefs.workspace_assignment_rows = vec![
            WorkspaceAssignmentRow {
                id: "org.mozilla.firefox".to_owned(),
                window_titles: vec![tr(&lang, "Caixa de entrada")],
                destination: tessera_core::rules::RuleDestination::named(
                    tessera_core::model::WorkspaceId::new(2),
                ),
                enabled: true,
            },
            WorkspaceAssignmentRow {
                id: "org.mozilla.firefox".to_owned(),
                window_titles: Vec::new(),
                destination: tessera_core::rules::RuleDestination::named(
                    tessera_core::model::WorkspaceId::new(0),
                ),
                enabled: true,
            },
            WorkspaceAssignmentRow {
                id: "org.kde.konsole".to_owned(),
                window_titles: Vec::new(),
                destination: tessera_core::rules::RuleDestination::named(
                    tessera_core::model::WorkspaceId::new(1),
                ),
                enabled: true,
            },
        ];
        prefs.floating.add_application("org.kde.kcalc");
        prefs.floating.add_application("org.gimp.GIMP");
        let _ = prefs
            .floating
            .set_rule_titles(1, vec![tr(&lang, "^Caixa de ferramentas")]);
        // The desktop a Plasma session reports in `XDG_CURRENT_DESKTOP`, as the app reads it.
        prefs.fill_desktop_copy(tessera_ui::Desktop::named_by("KDE"));
        prefs.debug.diagnostic_summary = Some(DiagnosticSummary {
            outputs: prefs.outputs.clone(),
            window_count: 9,
            managed_window_count: 9,
            ..tessera_ui_test_support::adapters::quiet_summary()
        });
        let write_fails =
            std::env::var("TESSERA_PREVIEW_STATE").is_ok_and(|s| s == "aparencia-falha-ao-salvar");
        let pick_window = std::env::var("TESSERA_PREVIEW_STATE").is_ok_and(|state| {
            matches!(
                state.as_str(),
                "regras-editor-regra-nova" | "regras-editor-escolher-janela-com-clique"
            )
        });
        if write_fails {
            // The page offers the four edges once they differ; the failing edit is on one of them.
            prefs.general.screen_padding.top += 4;
        }
        // The runtime hands the window the accent the platform theme has now; so does the preview.
        let (red, green, blue) = shim::highlight();
        prefs.drawn = prefs
            .drawn
            .with_accent(tessera_ui::preview::PreviewColor(red, green, blue));
        let drawn = prefs.drawn;
        #[cfg(feature = "probe")]
        let hud_drawn = drawn;
        let model = Rc::new(prefs);
        let held = Rc::clone(&model);
        let mut seeded = sample_windows(&lang);
        if !model.debug.window_manager_reachable() {
            for row in &mut seeded {
                row.placement = None;
            }
        }
        let windows = Rc::new(std::cell::RefCell::new(seeded));
        let moved = Rc::clone(&windows);
        let click_picker = pick_window.then(|| {
            Rc::new(PreviewPicker(windows.borrow()[0].clone()))
                as Rc<dyn tessera_ui::preferences::WindowPicker>
        });
        // The state that shows a failed save makes every edit fail to write; the others accept it.
        let apply = Rc::new(move |change: PreferencesChange| {
            if write_fails {
                Err(ChangeFailure::NotSaved {
                    message: "O disco está cheio.".to_owned(),
                    detail: "no space left on device".to_owned(),
                })
            } else {
                match &change {
                    PreferencesChange::MoveWindowToArea { window, area } => {
                        for row in moved.borrow_mut().iter_mut() {
                            if let Some(placement) = row.placement.as_mut()
                                && placement.window == *window
                            {
                                placement.workspace = *area;
                                row.workspace = Some(*area);
                            }
                        }
                    }
                    PreferencesChange::MoveWindowToMonitor { window, output } => {
                        for row in moved.borrow_mut().iter_mut() {
                            if let Some(placement) = row.placement.as_mut()
                                && placement.window == *window
                            {
                                placement.output = Some(*output);
                            }
                        }
                    }
                    _ => {}
                }
                Ok(())
            }
        });
        let services = Services::new(drawn, Rc::new(move || (*held).clone()), apply)
            .with_open_windows(Rc::new(move || {
                OpenWindows::Listed(windows.borrow().clone())
            }))
            .with_click_picker(click_picker)
            .with_sections(extension);
        let model = (services.snapshot)();
        bridge::open_window(&services, &localizer, &model);
        let sections = bridge::app().expect("the window").sections();
        let first_start = shared.is_some_and(|state| {
            matches!(
                state.shot,
                tessera_ui::preferences::capture::Shot::FirstStart
            )
        });
        let preview = first_start.then(|| {
            tessera_ui_qt::runtime::open_first_start(services.clone())
                .expect("the window of the first start opens")
        });
        let root = if let Some(preview) = &preview {
            preview.root()
        } else {
            shim::load_with(
                PREFERENCES_URL,
                &[
                    ("fixedWidth", width),
                    ("openHeight", height),
                    ("minHeight", height),
                    (
                        "compactWidth",
                        tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.compact_width() as i32,
                    ),
                ],
            )
            .unwrap_or_else(|error| panic!("{PREFERENCES_URL} does not load: {error}"))
        };
        let _delete_on_exit = DeleteOnExit(root);
        assert!(root.invoke("present"));
        settle();

        // Navigate to the requested page by its sidebar index.
        let target = page;
        let index = sections
            .iter()
            .position(|p| *p == target)
            .unwrap_or_else(|| panic!("no {target:?} page"));
        assert!(
            first_start || root.invoke_text("selectSection", "", i32::try_from(index).unwrap()),
            "selectSection({index}) runs"
        );
        #[cfg(feature = "probe")]
        settle_logging_slots(root);
        #[cfg(not(feature = "probe"))]
        settle();

        // The states the pages can show besides their resting look, as when their buttons were
        // pressed or an edit was made.
        #[cfg(feature = "probe")]
        let mut captured_hud = None;
        if let Ok(which) = std::env::var("TESSERA_PREVIEW_STATE") {
            match which.as_str() {
                "regras-editor-regra-nova" => {
                    assert_eq!(target, SectionId::Rules, "{which} is a Rules state");
                    assert!(
                        root.emit("rules-new", "clicked"),
                        "the new-rule button is pressed"
                    );
                }
                "regras-editor-editar-regra" => {
                    assert_eq!(target, SectionId::Rules, "{which} is a Rules state");
                    assert!(
                        retry(|| root.emit("rules-exceptions-edit-0", "clicked")),
                        "the first exception opens in the rule editor"
                    );
                }
                "regras-editor-escolher-janela-com-clique" => {
                    assert_eq!(target, SectionId::Rules, "{which} is a Rules state");
                    assert!(
                        root.emit("rules-new", "clicked"),
                        "the new-rule button is pressed"
                    );
                    assert!(
                        retry(|| root.emit("rules-pick", "clicked")),
                        "the preview picker chooses the first open window"
                    );
                }
                "atalhos-gravando" => {
                    assert_eq!(target, SectionId::Shortcuts, "{which} is a Shortcuts state");
                    let first = tessera_ui::preferences::sections::describe_shortcuts(&localizer)
                        .first()
                        .expect("a shortcut row")
                        .key
                        .clone();
                    let command = first.strip_prefix("shortcuts.").unwrap_or(&first);
                    assert!(
                        root.emit(&format!("shortcuts-recorder-{command}"), "startCapturing"),
                        "the first recorder starts listening"
                    );
                }
                "atalhos-conflitos" => {
                    assert_eq!(target, SectionId::Shortcuts, "{which} is a Shortcuts state");
                    assert!(
                        retry(|| root.emit("shortcuts-group-conflicts", "clicked")),
                        "the conflicts group is selected"
                    );
                }
                "layouts-adicionar-ao-ciclo" => {
                    assert_eq!(target, SectionId::Layouts, "{which} is a Layouts state");
                    assert!(
                        root.emit("layouts-add", "clicked"),
                        "the add button is pressed"
                    );
                }
                // The notices the window floats: "Saved.", a removed rule with its Undo, and a
                // failed write (the toast and the banner of the page).
                "aplicativo-salvo" => {
                    bridge::app().expect("the window").post(
                        tessera_ui::preferences::window_controller::WindowInput::Submit(
                            PreferencesChange::SetArrangement(
                                ArrangementChoice::IndependentPerOutput,
                            ),
                        ),
                    );
                }
                "areas-janela-movida-com-desfazer" => {
                    assert_eq!(target, SectionId::Session, "{which} is an Areas state");
                    assert!(
                        retry(|| root.emit_int("areas-move-1", "activated", 0)),
                        "the first fixture window moves to its first offered destination"
                    );
                }
                "regras-removida-com-desfazer" => {
                    assert_eq!(target, SectionId::Rules, "{which} is a Rules state");
                    assert!(
                        retry(|| root.emit("rules-exceptions-remove-0", "clicked")),
                        "the first exception is removed"
                    );
                }
                "aparencia-falha-ao-salvar" => {
                    assert_eq!(target, SectionId::Spacing, "{which} is an Appearance state");
                    let field = "settings-row-spacing.padding-top-field";
                    assert!(retry(|| root.set_text(field, "value", "12")));
                    assert!(root.emit(field, "valueModified"));
                }
                "sobre-restaurar-layouts-confirmar" => {
                    assert_eq!(target, SectionId::About, "{which} is an About state");
                    assert!(
                        root.emit("diag-recovery", "clicked"),
                        "the recovery fold opens"
                    );
                    assert!(
                        retry(|| root.emit("diag-reset-layouts", "clicked")),
                        "the restore-layouts question opens"
                    );
                }
                _ if hud_count_state(&which).is_some() => {}
                _ => {
                    let state =
                        shared.unwrap_or_else(|| panic!("unknown TESSERA_PREVIEW_STATE {which}"));
                    #[cfg(feature = "probe")]
                    press_steps(root, &localizer, state);
                    #[cfg(not(feature = "probe"))]
                    let _ = state;
                }
            }
            #[cfg(feature = "probe")]
            {
                captured_hud = capture_hud_state(&which, target, width, height, &lang, &hud_drawn);
                settle();
            }
            #[cfg(not(feature = "probe"))]
            panic!("{which} needs the probe feature");
        }

        // The sidebar's search with an answer or none, and a page scrolled under its header.
        #[cfg(feature = "probe")]
        if let Ok(text) = std::env::var("TESSERA_PREVIEW_SEARCH") {
            assert!(
                root.set_text("search", "text", &text),
                "the search field takes the text"
            );
            settle();
        }
        #[cfg(feature = "probe")]
        if let Ok(px) = std::env::var("TESSERA_PREVIEW_SCROLL") {
            assert!(
                root.set_text("rules-view", "contentY", &px),
                "the rules page scrolls"
            );
            settle();
        }
        // A page switch from a page scrolled to its end, then the item tree the switch left.
        #[cfg(feature = "probe")]
        for name in std::env::var("TESSERA_PREVIEW_SWITCH_TO")
            .iter()
            .flat_map(|pages| pages.split(','))
        {
            assert!(root.scroll_to_end(), "the page scrolls to its end");
            settle();
            let to = self::page(name);
            let index = sections
                .iter()
                .position(|p| *p == to)
                .unwrap_or_else(|| panic!("no {to:?} page"));
            assert!(
                root.invoke_text("selectSection", "", i32::try_from(index).unwrap()),
                "selectSection({index}) runs"
            );
            settle();
        }
        #[cfg(feature = "probe")]
        let interaction = std::env::var("TESSERA_PREVIEW_MEASURE_INTERACTION")
            .ok()
            .map(|which| {
                assert_eq!(target, SectionId::Rules, "{which} is a Rules state");
                let flag = match which.as_str() {
                    "hover" => "hovered",
                    "pressed" => "down",
                    _ => panic!("unknown TESSERA_PREVIEW_MEASURE_INTERACTION {which}"),
                };
                assert!(
                    root.point_at("rules-new", which == "pressed"),
                    "the pointer reaches the new-rule button"
                );
                settle();
                flag
            });
        #[cfg(feature = "probe")]
        if let Some(path) = std::env::var_os("TESSERA_PREVIEW_DUMP") {
            let tree = root
                .settled_tree(Duration::from_secs(10))
                .expect("the page stands still within 10 s");
            std::fs::write(&path, tree).expect("the tree dump is written");
        }
        #[cfg(feature = "probe")]
        if let Some(path) = std::env::var_os("TESSERA_PREVIEW_STATE_EVIDENCE") {
            let present = if let Some(flag) = interaction {
                root.text_of("rules-new", flag).as_deref() == Some("true")
            } else {
                assert!(
                    captured_hud.is_some(),
                    "state evidence requires a HUD or a pointer state"
                );
                hud_window_shown(&shim::windows())
            };
            if captured_hud.is_some()
                && std::env::var("TESSERA_NOTICE_CAPTURE_KIND").as_deref() == Ok("ignored-settings")
            {
                assert!(present, "the ignored-settings notice is shown");
                let image = std::path::Path::new(&path).with_extension("notice.png");
                assert!(
                    shim::top_window("hud")
                        .expect("notice window")
                        .grab_png(&image),
                    "notice PNG"
                );
            }
            std::fs::write(path, format!("{{\"present\":{present}}}\n"))
                .expect("the HUD state evidence is written");
        }
        // Measure export: the sizes and colours the live window reports, written as DTCG tokens.
        #[cfg(feature = "probe")]
        if let Some(path) = std::env::var_os("TESSERA_PREVIEW_TOKENS") {
            use serde_json::{Value, json};
            let go = |section: SectionId| {
                let index = sections
                    .iter()
                    .position(|p| *p == section)
                    .unwrap_or_else(|| panic!("no {section:?} page"));
                assert!(root.invoke_text("selectSection", "", i32::try_from(index).unwrap()));
                settle();
            };
            let text = |object: &str, property: &str| -> String {
                root.text_of(object, property)
                    .unwrap_or_else(|| panic!("{object}.{property} is not readable"))
            };
            let number = |object: &str, property: &str| -> f64 {
                let value = text(object, property);
                value
                    .parse::<f64>()
                    .unwrap_or_else(|_| panic!("{object}.{property} is {value:?}, not a number"))
            };
            let px = |value: f64| ((value * 100.0).round()) / 100.0;
            let meta = |selector: &str| json!({"tessera.medida": {"selector": selector, "nivel": "metrica"}});
            let dim = |value: f64, selector: &str| json!({"$type": "dimension", "$value": {"value": px(value), "unit": "px"}, "$extensions": meta(selector)});
            let size = |object: &str, property: &str, selector: &str| {
                dim(number(object, property), selector)
            };
            let radius = |object: &str, selector: &str| {
                let own = format!("{object}.radius");
                let value = ["radius", "background.radius"]
                    .iter()
                    .find_map(|property| {
                        root.text_of(object, property)
                            .and_then(|v| v.parse::<f64>().ok())
                    })
                    .unwrap_or_else(|| panic!("{own} is not readable"));
                dim(value, selector)
            };
            let color = |object: &str, property: &str, selector: &str| -> Value {
                let raw = text(object, property);
                let digits = raw.trim_start_matches('#');
                let digits = if digits.len() == 8 {
                    &digits[2..]
                } else {
                    digits
                };
                assert!(
                    digits.len() == 6 && digits.chars().all(|c| c.is_ascii_hexdigit()),
                    "{object}.{property} is {raw:?}, not a colour"
                );
                let channel =
                    |at: usize| f64::from(u8::from_str_radix(&digits[at..at + 2], 16).unwrap());
                let unit = |value: f64| (value / 255.0 * 10000.0).round() / 10000.0;
                json!({
                    "$type": "color",
                    "$value": {
                        "colorSpace": "srgb",
                        "components": [unit(channel(0)), unit(channel(2)), unit(channel(4))],
                        "alpha": 1,
                        "hex": format!("#{}", digits.to_lowercase()),
                    },
                    "$extensions": meta(selector),
                })
            };

            let janela = json!({
                "largura": size("preferences", "width", ".window"),
                "altura": size("preferences", "height", ".window"),
                "cor-fundo": color("preferences", "color", ".window"),
            });
            let barra = json!({
                "largura": size("sidebar", "width", ".sidebar"),
                "cor-fundo": color("sidebar", "color", ".sidebar"),
            });
            // The delegate includes its group caption; measure the painted row background itself.
            let item = json!({
                "altura": dim(
                    number("section-0-row", "height"),
                    ".nav-item",
                ),
                "fonte": size("section-0-title", "font.pixelSize", ".nav-item"),
            });

            go(SectionId::Application);
            let group = "settings-group-ui-section-application-language-look";
            let titulo = json!({
                "altura": size(&format!("{group}-title"), "height", ".group>h3"),
                "fonte": size(&format!("{group}-title"), "font.pixelSize", ".group>h3"),
                "cor-texto": color(&format!("{group}-title"), "color", ".group>h3"),
            });
            let row = "settings-row-application.language";
            let linha = json!({
                "altura": size(row, "height", ".group .row"),
                "fonte": size(&format!("{row}-label"), "font.pixelSize", ".group .row"),
            });
            let switch = "settings-row-application.autostart-switch";
            let interruptor = json!({
                "largura": size(switch, "width", ".group .sw"),
                "altura": size(switch, "height", ".group .sw"),
            });
            let button = "settings-row-application.test-notification.button";
            let botao = json!({
                "altura": size(button, "height", ".group .btn"),
                "raio": radius(button, ".group .btn"),
                "fonte": size(button, "font.pixelSize", ".group .btn"),
            });

            go(SectionId::Layouts);
            let ciclo = json!({
                "largura": size("layouts-gallery", "width", ".cycle-box"),
                "altura": size("layouts-gallery", "height", ".cycle-box"),
            });
            let detalhe = json!({
                "largura": size("layouts-detail", "width", ".split>.detail"),
                "altura": size("layouts-detail", "height", ".split>.detail"),
            });

            go(SectionId::Rules);
            let regra = json!({"altura": size("rules-areas-line-0", "height", ".group .row")});

            go(SectionId::Spacing);
            let field = "settings-row-tiling.gap-field";
            let slider = "settings-row-tiling.gap-slider";
            let campo = json!({
                "largura": size(field, "width", "input[type=number]"),
                "altura": size(field, "height", "input[type=number]"),
                "raio": radius(field, "input[type=number]"),
            });
            let escala = json!({
                "largura": size(slider, "width", "input[type=range]"),
                "altura": size(slider, "height", "input[type=range]"),
            });

            // The live Plasma theme names the measurements: nothing pins a scheme here.
            let tema = if root
                .text_of("preferences", "dark")
                .is_some_and(|v| v == "true")
            {
                "escuro"
            } else {
                "claro"
            };
            let doc = json!({
                "$schema": "https://www.designtokens.org/schemas/2025.10/format.json",
                "$description": format!("Medidas vivas da janela de Preferências em Qt, tema {tema}."),
                "$extensions": {"tessera.medida": {"sistema": "kde", "tema": tema, "lado": "implementado", "unidade": "px lógico", "escala": 1}},
                "01-areas-e-janelas": {"janela": janela, "barra-lateral": barra, "item-da-barra-lateral": item},
                "07-aplicativo": {"titulo-de-grupo": titulo, "linha": linha, "interruptor": interruptor, "botao": botao},
                "02-layouts": {"coluna-do-ciclo": ciclo, "coluna-do-detalhe": detalhe},
                "03-regras": {"linha-de-regra": regra},
                "04-aparencia": {"campo-numerico": campo, "barra-de-escala": escala},
            });
            std::fs::write(&path, serde_json::to_string_pretty(&doc).unwrap() + "\n")
                .expect("the token file is written");
            return;
        }

        // Offscreen evidence: the window's own render, no X server and no window manager.
        #[cfg(feature = "probe")]
        if let Some(path) = std::env::var_os("TESSERA_PREVIEW_GRAB") {
            if root.text_of("layout-detail-preview", "visible").as_deref() == Some("true") {
                assert!(
                    retry(|| root
                        .text_of("layout-detail-preview", "paintReady")
                        .as_deref()
                        == Some("true")),
                    "the layout preview image loads before capture"
                );
                settle();
            }
            assert!(
                root.grab_png(std::path::Path::new(&path)),
                "the window renders"
            );
            return;
        }

        let client = root.window_id();
        let frame = frame_of(client);
        if let Some(path) = std::env::var_os("TESSERA_PREVIEW_WID") {
            std::fs::write(path, format!("{frame} {client}\n")).expect("the wid file is written");
        }

        let done = std::env::var_os("TESSERA_PREVIEW_DONE");
        let hold = std::env::var("TESSERA_PREVIEW_HOLD")
            .ok()
            .and_then(|secs| secs.parse().ok())
            .unwrap_or(30);
        let until = Instant::now() + Duration::from_secs(hold);
        while Instant::now() < until {
            settle();
            if done
                .as_ref()
                .is_some_and(|path| std::path::Path::new(path).exists())
            {
                break;
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use tessera_ui::view_model::UiModel;

        /// Both schemes keep the platform theme, and with it the same fonts and control sizes:
        /// each swaps only the colours to the KDE scheme of its appearance. The dark Adwaita
        /// palette serves only a system without one; no appearance, or a platform theme the
        /// caller chose, leaves the platform alone.
        #[test]
        fn a_preview_keeps_the_platform_theme_and_swaps_the_colours() {
            use super::Scheme;
            let dark = std::path::PathBuf::from("/usr/share/color-schemes/BreezeDark.colors");
            let light = std::path::PathBuf::from("/usr/share/color-schemes/BreezeLight.colors");
            assert_eq!(
                super::scheme(Some("dark"), None, Some(dark.clone())),
                Scheme::KdeColors(dark.clone())
            );
            assert_eq!(
                super::scheme(Some("light"), None, Some(light.clone())),
                Scheme::KdeColors(light)
            );
            assert_eq!(super::scheme(Some("dark"), None, None), Scheme::Adwaita);
            assert_eq!(super::scheme(Some("light"), None, None), Scheme::Platform);
            assert_eq!(super::scheme(None, None, None), Scheme::Platform);
            assert_eq!(
                super::scheme(Some("dark"), Some("kde"), Some(dark)),
                Scheme::Platform
            );
        }

        #[test]
        fn the_about_page_names_the_interface_as_the_application_does() {
            use tessera_ui::preferences::{AboutField, AboutState};
            let localizer = std::rc::Rc::new(tessera_i18n::Localizer::with_locale("en"));
            let mut prefs = UiModel::for_locale("en").preferences;
            prefs.about = super::about(&localizer);
            let state = AboutState::new(prefs, localizer);
            assert_eq!(state.fact(AboutField::Interface), "Qt 6 · Kirigami");
        }

        #[test]
        fn the_window_lists_every_page_the_capture_names() {
            let mut prefs = UiModel::for_locale("pt-BR").preferences;
            tessera_ui::preferences::preview_monitors(&mut prefs);
            tessera_ui::preferences::capture::reference(&mut prefs);
            for name in [
                "areas",
                "layouts",
                "rules",
                "spacing",
                "shortcuts",
                "mouse",
                "application",
                "about",
            ] {
                let section = super::page(name);
                assert!(
                    section.offered(&prefs),
                    "{name} ({section:?}) is not listed"
                );
            }
        }

        #[test]
        fn the_sample_text_follows_the_language() {
            let titles = |lang| {
                super::sample_windows(lang)
                    .into_iter()
                    .filter_map(|window| window.title)
                    .collect::<Vec<_>>()
            };
            assert!(titles("en").contains(&"Toolbox".to_owned()));
            assert!(titles("en").iter().all(|title| {
                ![
                    "Caixa",
                    "Documentação",
                    "Calculadora",
                    "desenho",
                    "desenvolvimento",
                ]
                .iter()
                .any(|word| title.contains(word))
            }));
            assert!(titles("pt-BR").contains(&"Caixa de ferramentas".to_owned()));
        }

        #[test]
        fn a_shown_hud_window_is_present() {
            assert!(super::hud_window_shown(
                "preferences QQuickWindow shown active\nhud QQuickWindow shown"
            ));
            assert!(!super::hud_window_shown("hud QQuickWindow hidden"));
            assert!(!super::hud_window_shown(
                "preferences QQuickWindow shown active focus"
            ));
        }

        #[test]
        fn the_two_hud_capture_states_choose_the_window_count() {
            assert_eq!(
                super::hud_count_state("10-aviso-na-tela-troca-de-layout"),
                Some(false)
            );
            assert_eq!(
                super::hud_count_state("10-aviso-na-tela-com-contagem-de-janelas"),
                Some(true)
            );
            assert_eq!(super::hud_count_state("other"), None);
        }
    }
}

#[cfg(all(target_os = "linux", tessera_qt_available))]
fn main() {
    tessera_ui_test_support::first_frame::print();
    // The fake extension stands in for any extension: its section joins the core ones.
    imp::main(tessera_ui_test_support::test_support::extension::PreviewExtension::fake());
}

#[cfg(not(all(target_os = "linux", tessera_qt_available)))]
fn main() {
    eprintln!("preferences_preview: Linux with Qt only");
}
