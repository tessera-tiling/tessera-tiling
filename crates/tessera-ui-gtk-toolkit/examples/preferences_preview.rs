// SPDX-License-Identifier: GPL-3.0-or-later
//! GTK preferences preview for capture evidence: opens the real Preferences
//! window on one page and hands its window ids to the capture script.
//!
//! Env:
//!   TESSERA_PREVIEW_PAGE=areas|layouts|rules|appearance|shortcuts|mouse|application|about
//!   TESSERA_PREVIEW_SIZE=<w>x<h>       content size in px (default 1120x780)
//!   TESSERA_PREVIEW_HOLD_WIDTH=<px>    pin the window to this width (narrow captures)
//!   TESSERA_PREVIEW_HOLD=<secs>        how long the window stays open without DONE (default 30)
//!   TESSERA_PREVIEW_WID=<file>         written as "<frame xid> <client xid>" once the window maps
//!   TESSERA_PREVIEW_DONE=<file>        the script touches it after the grab; the preview then exits
//!   TESSERA_PREVIEW_MEASURE=<file>     JSON of widget geometry, computed text color and rendered
//!                                      surface/radius samples; off when unset
//!   TESSERA_PREVIEW_SWITCH_TO=<page>   scroll the page to its bottom, then open <page> through
//!                                      its sidebar row before the measure and the grab; a comma
//!                                      separates several pages
//!   TESSERA_PREVIEW_STATE=<name>       one state of the shared capture table
//!                                      (`tessera_ui::preferences::capture`; `list` prints the names)
//!   TESSERA_PREVIEW_FOCUS=<label>       focus a button or list row whose name contains <label>
//!                                      without activating it
//!   TESSERA_PREVIEW_WINDOWS=none|unlisted  the Areas page lists no window / the session lists none
//!                                      (default: the sample windows)
//!   TESSERA_LANG=<tag>                 model language (default pt-BR)
//!
//! A state opens its page, presses, flips, chooses and types in the real widgets, then hands
//! over the window, or the sheet it opened ("<frame> <client> sheet" in the wid file).
//! Without a state the preview accepts no edit and keeps the window up until `TESSERA_PREVIEW_DONE`
//! appears or 30 seconds pass, so the script can photograph it.

// The GTK mechanics of the capture states, shared with the libadwaita preview.
#[cfg(target_os = "linux")]
#[path = "support/preferences_measure.rs"]
mod preferences_measure;
#[cfg(target_os = "linux")]
#[path = "support/preferences_state_driver.rs"]
mod preferences_state_driver;
#[cfg(target_os = "linux")]
#[path = "support/preview_config.rs"]
mod preview_config;

// The scripted picker of the widget tests: the capture states press the pick button.
#[cfg(target_os = "linux")]
use tessera_ui_linux_test_support::gtk as fakes;

#[cfg(target_os = "linux")]
pub(crate) mod imp {
    use super::preferences_measure as measure;
    use super::preferences_state_driver as driver;
    use super::preview_config::PreviewConfig;

    use std::cell::RefCell;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use gtk4::prelude::*;
    use tessera_core::layout::LayoutId;
    use tessera_i18n::Localizer;
    use tessera_settings::Settings;
    use tessera_ui::preferences::capture::{self, Mode, Shot};
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::{
        AboutPaneModel, DiagnosticSummary, DisplayServer, Margins, OpenWindowRow, OpenWindows,
        SessionKind, WindowManagerId, WindowPlacement, WorkspaceAssignmentRow, WorkspaceLayoutRow,
    };
    use tessera_ui::toolkit::appearance::gtk_preview_design;
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::view_model::UiStyleChoice;
    use tessera_ui::{ChangeFailure, Design, PreferencesChange, PreferencesModel};
    use tessera_ui_gtk_toolkit::preferences::{GtkLook, PlainLook, PreferencesServices};
    use tessera_ui_gtk_toolkit::{
        configure_application_with_look, present_preferences_with_services,
    };
    use tessera_ui_test_support::test_support::extension::PreviewExtension;

    pub(super) fn page(name: &str) -> SectionId {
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

    /// The reference captures are English: the fixture's own names follow `TESSERA_LANG`.
    fn tr(lang: &str, pt: &str) -> String {
        let en = lang.starts_with("en");
        match (en, pt) {
            (true, "Documentação do projeto") => "Project documentation",
            (true, "tessera — desenvolvimento") => "tessera — development",
            (true, "Preferências — desenho") => "Preferences — design",
            (true, "Calculadora") => "Calculator",
            (true, "Arquivos") => "Files",
            (true, "Caixa de entrada") => "Inbox",
            _ => pt,
        }
        .to_owned()
    }

    pub(super) fn sample_windows(lang: &str) -> Vec<OpenWindowRow> {
        let toolbox_title = if lang.starts_with("en") {
            "Toolbox"
        } else {
            "Caixa de ferramentas"
        };
        let row = |app: &str, name: &str, title: &str, window: u64, area: u32, floating: bool| {
            OpenWindowRow {
                // The rules match a window by this identity, as the session reports it.
                identity: tessera_core::model::ApplicationIdentity::from_wm_class(app),
                app_name: Some(tr(lang, name).to_owned()),
                size: None,
                app: app.to_owned(),
                instance: app.to_lowercase(),
                title: Some(tr(lang, title).to_owned()),
                placement: Some(WindowPlacement {
                    output: Some(1),
                    state: if floating {
                        tessera_ui::preferences::PlacementState::Floating
                    } else {
                        tessera_ui::preferences::PlacementState::Tiled
                    },
                    scratchpad: title == "Calculadora",
                    sticky: title == "Downloads",
                    zoomed: title == "Caixa de entrada",
                    ..WindowPlacement::new(tessera_core::layout::WindowId::new(window), area)
                }),
                workspace: Some(area),
            }
        };
        vec![
            // The window the tester opens on (the first).
            row(
                "org.mozilla.firefox",
                "Firefox",
                "Caixa de entrada",
                7,
                2,
                false,
            ),
            row(
                "org.mozilla.firefox",
                "Firefox",
                "Documentação do projeto",
                1,
                0,
                false,
            ),
            row(
                "org.xfce.Terminal",
                "Terminal",
                "tessera — desenvolvimento",
                2,
                0,
                false,
            ),
            row(
                "org.xfce.Mousepad",
                "Editor",
                "Preferências — desenho",
                3,
                0,
                false,
            ),
            row(
                "org.xfce.Calculator",
                "Calculadora",
                "Calculadora",
                4,
                0,
                true,
            ),
            row(
                "org.xfce.Mousepad",
                "Editor",
                "tessera-ui — navigation.rs",
                5,
                1,
                false,
            ),
            // Named by the system, placed by no one: the rule of the tester that names it by title.
            OpenWindowRow {
                identity: tessera_core::model::ApplicationIdentity::from_wm_class("org.gimp.GIMP"),
                app_name: Some("Gimp".to_owned()),
                size: None,
                app: "org.gimp.GIMP".to_owned(),
                instance: "gimp".to_owned(),
                title: Some(toolbox_title.to_owned()),
                placement: None,
                workspace: None,
            },
            row("org.xfce.Thunar", "Arquivos", "Downloads", 6, 1, false),
        ]
    }

    /// The window id of `surface`, and of the window-manager frame that reparents it.
    fn xids(window: &impl IsA<gtk4::Native>) -> (u32, u32) {
        let surface = window
            .surface()
            .and_then(|surface| surface.downcast::<gdk4_x11::X11Surface>().ok())
            .expect("the preview sits on an X11 surface");
        use gdk4_x11::prelude::*;
        let client = surface.xid() as u32;
        let (connection, _) =
            x11rb::connect(None).expect("the private X server accepts a connection");
        use x11rb::protocol::xproto::ConnectionExt;
        let frame = connection
            .query_tree(client)
            .expect("the request is sent")
            .reply()
            .expect("the server answers")
            .parent;
        (frame, client)
    }

    /// Prints the effective animation setting, then each picture's rectangle in the window
    /// whenever it changes, in order with the player's first-frame lines.
    fn log_slots(window: gtk4::Widget) {
        let enabled =
            tessera_ui_gtk_toolkit::preferences::pictures::picture::are_animations_enabled();
        let setting = gtk4::Settings::default().map(|s| s.is_gtk_enable_animations());
        eprintln!("first-frame gtk-enable-animations={setting:?} effective_animations={enabled}");
        let seen = RefCell::new(std::collections::HashMap::new());
        gtk4::glib::timeout_add_local(Duration::from_millis(16), move || {
            let mut widgets = vec![window.clone()];
            while let Some(widget) = widgets.pop() {
                let mut child = widget.first_child();
                while let Some(next) = child {
                    child = next.next_sibling();
                    widgets.push(next);
                }
                if widget.is_mapped()
                    && widget.has_css_class(tessera_ui_tables::gtk::PREVIEW_ACCENT_CLASS)
                    && let Some(rect) = widget.compute_bounds(&window)
                {
                    let now = (rect.x(), rect.y(), rect.width(), rect.height());
                    if seen.borrow_mut().insert(widget.as_ptr() as usize, now) != Some(now) {
                        eprintln!("first-frame slot={:p} rect={now:?}", widget.as_ptr());
                    }
                }
            }
            gtk4::glib::ControlFlow::Continue
        });
    }

    /// Opens the window with the sections of `extension`, in the state it leaves.
    pub fn main(extension: PreviewExtension) {
        let PreviewExtension {
            sections: extension,
            reference,
        } = extension;
        let cfg = PreviewConfig::from_env();
        let hud = cfg
            .state()
            .as_deref()
            .and_then(super::preferences_measure::hud_count);
        let state = if hud.is_some() {
            None
        } else {
            driver::state_of_env()
        };
        let mode = state.map_or(Mode::Reject, |state| state.mode);
        let page = state.map_or_else(
            || page(&cfg.page().unwrap_or_else(|| "areas".into())),
            |state| state.page,
        );
        let lang = cfg.lang().unwrap_or_else(|| "pt-BR".to_owned());
        let (mut width, mut height) = (1120, 780);
        if let Some((w, h)) = cfg.size().and_then(|size| {
            size.split_once('x')
                .map(|(w, h)| (w.to_owned(), h.to_owned()))
        }) {
            width = w.parse().expect("TESSERA_PREVIEW_SIZE width is a number");
            height = h.parse().expect("TESSERA_PREVIEW_SIZE height is a number");
        }
        let hold = cfg
            .hold_width()
            .filter(|value| !value.is_empty())
            .map(|value| {
                value
                    .parse()
                    .expect("TESSERA_PREVIEW_HOLD_WIDTH is a number")
            });

        let app = gtk4::Application::builder()
            .application_id("app.tesseratiling.Tessera.PreferencesPreview")
            .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
            .build();
        app.register(None::<&gtk4::gio::Cancellable>)
            .expect("the preview application registers");

        if cfg
            .gtk_theme()
            .is_some_and(|t| t.to_lowercase().contains("dark"))
            && let Some(settings) = gtk4::Settings::default()
        {
            settings.set_gtk_application_prefer_dark_theme(true);
        }

        let mut model =
            PreferencesModel::from_config(Settings::default(), &Localizer::with_locale(&lang));
        tessera_ui::preferences::preview_monitors(&mut model);
        let xdg = cfg.xdg_desktop().unwrap_or_default();
        let design = gtk_preview_design(&xdg);
        model.about = AboutPaneModel {
            ui_provider: if design == Design::Xfce {
                "GTK 4 · Greybird".to_owned()
            } else {
                "GTK 4".to_owned()
            },
            toolkit_version: String::new(),
            session: SessionKind::Desktop {
                desktop: Some(
                    xdg.split(':')
                        .filter(|n| !n.is_empty())
                        .map(str::to_owned)
                        .collect(),
                ),
                display: Some(if cfg.wayland() {
                    DisplayServer::Wayland
                } else {
                    DisplayServer::X11
                }),
            },
            window_manager: if design == Design::Xfce {
                WindowManagerId::Named("xfwm4 (X11)".to_owned())
            } else {
                WindowManagerId::Unreported
            },
            language: tessera_i18n::language_name(&lang),
        };
        capture::reference(&mut model);
        reference(&mut model);
        model.drawn = DrawnValues::for_design(design);
        model.active_tab = page;
        model.general.ui_styles = vec![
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
        model.layouts.active_cycle = vec![
            LayoutId::Tall,
            LayoutId::Wide,
            LayoutId::Column,
            LayoutId::Maximized,
        ];
        model.mouse.mouse_swaps_windows = true;
        model.mouse.mouse_resizes_windows = true;
        let english = lang.starts_with("en");
        model.workspace_assignment_rows = vec![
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
                id: "org.xfce.Terminal".to_owned(),
                window_titles: Vec::new(),
                destination: tessera_core::rules::RuleDestination::named(
                    tessera_core::model::WorkspaceId::new(1),
                ),
                enabled: true,
            },
        ];
        model.floating.add_application("org.xfce.Calculator");
        model.floating.add_application("org.gimp.GIMP");
        let _ = model.floating.set_rule_titles(
            1,
            vec![
                if english {
                    "^Toolbox"
                } else {
                    "^Caixa de ferramentas"
                }
                .to_owned(),
            ],
        );
        model.workspace_layout_rows = vec![
            WorkspaceLayoutRow {
                workspace: 0,
                name: "Work".to_owned(),
                layout: LayoutId::Tall,
            },
            WorkspaceLayoutRow {
                workspace: 1,
                name: "Development".to_owned(),
                layout: LayoutId::Wide,
            },
            WorkspaceLayoutRow {
                workspace: 2,
                name: "Personal".to_owned(),
                layout: LayoutId::Column,
            },
        ];
        // The sample state: the margins on, the autostart on, the HUD notices and the
        // environment the About page names.
        model.general.window_margins = true;
        model.general.window_margin_size = 10;
        model.general.screen_padding = Margins {
            top: 12,
            right: 12,
            bottom: 12,
            left: 12,
        };
        model.general.notification_style = tessera_settings::NotificationStyle::Hud;
        model.general.language = None;
        model.application.autostart = tessera_ui::autostart::AutostartState::Enabled;
        model.shortcuts.registration = tessera_ui::ShortcutRegistration::Registered;
        // The window-manager adapter hides decorations, so the page offers the title bars.
        model.general.decorations_support =
            tessera_ui::preferences::DecorationsSupport::Supported {
                refusals: Vec::new(),
            };
        model.fill_desktop_copy(tessera_ui::Desktop::named_by(&xdg));
        model.debug.diagnostic_summary = Some(DiagnosticSummary {
            outputs: model.outputs.clone(),
            window_count: 9,
            managed_window_count: 9,
            ..tessera_ui_test_support::adapters::quiet_summary()
        });
        if let Some(state) = state {
            (state.prepare)(&mut model);
        }
        tessera_ui::plugin::notify_accent(
            (!model.general.accent_follow)
                .then(|| tessera_ui::accent::parse_hex_rgb(&model.general.accent_color))
                .flatten(),
        );
        // The look the real application draws with on the session's desktop.
        let look: Rc<dyn GtkLook> = if design == Design::Xfce {
            Rc::new(PlainLook::xfce())
        } else {
            Rc::new(PlainLook)
        };
        let snapshot = Rc::new(RefCell::new(model));
        let taken = Rc::clone(&snapshot);
        let kept = Rc::clone(&snapshot);
        let preview_lang = lang.clone();
        let mut seeded = sample_windows(&preview_lang);
        if !snapshot.borrow().debug.window_manager_reachable() {
            for row in &mut seeded {
                row.placement = None;
            }
        }
        let windows = Rc::new(RefCell::new(seeded));
        let moved = Rc::clone(&windows);
        let on_change = move |change: PreferencesChange| match mode {
            Mode::Accept => {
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
                capture::keep(&mut kept.borrow_mut(), &change);
                Ok(())
            }
            Mode::NotSaved => Err(ChangeFailure::NotSaved {
                message: kept.borrow().localizer().text("ui-feedback-not-saved"),
                detail: "TESSERA_PREVIEW_STATE: the write is refused on purpose".to_owned(),
            }),
            Mode::Reject => {
                if state.is_some() {
                    Err(ChangeFailure::Rejected(
                        kept.borrow()
                            .localizer()
                            .text("ui-preferences-mcp-mode-read-only"),
                    ))
                } else {
                    Ok(())
                }
            }
        };
        let services =
            PreferencesServices::new(Rc::new(move || taken.borrow().clone()), Rc::new(on_change))
                .with_sections(extension)
                .with_open_windows(Rc::new(move || {
                    match std::env::var("TESSERA_PREVIEW_WINDOWS").as_deref() {
                        Ok("none") => OpenWindows::Listed(Vec::new()),
                        Ok("unlisted") => OpenWindows::Unsupported,
                        _ => OpenWindows::Listed(windows.borrow().clone()),
                    }
                }))
                // The sheet offers "Clicar numa janela" only when a picker is wired; the
                // pick itself is not part of any capture, so a scripted one stands in.
                .with_click_picker(Rc::new(super::fakes::ScriptedPicker::default()));
        let first_start = state.filter(|state| matches!(state.shot, Shot::FirstStart));
        let window = if let Some(state) = first_start {
            let model = snapshot.borrow().clone();
            configure_application_with_look(&app, look, model, services);
            app.activate_action(&state.action(), None);
            app.windows()
                .into_iter()
                .find_map(|window| window.downcast::<gtk4::ApplicationWindow>().ok())
                .expect("the window of the first start opens")
        } else {
            let window = present_preferences_with_services(&app, &*look, &services);
            window.set_default_size(width, height);
            if let Some(width) = hold {
                tessera_ui_gtk_toolkit::preferences::hold_width(&window, width);
            }
            window
        };
        window.present();
        if std::env::var_os("TESSERA_PREVIEW_SLOTS").is_some() {
            log_slots(window.clone().upcast());
        }
        driver::settle_rounds(20, Duration::from_millis(25));
        eprintln!("capture stage: window mapped={}", window.is_mapped());
        for target in cfg.switch_to().iter().flat_map(|pages| pages.split(',')) {
            driver::switch_page(window.upcast_ref(), target);
        }

        let mut sheet = false;
        if let Some(state) = state {
            let localizer = Localizer::with_locale(&lang);
            driver::reach(window.upcast_ref(), &localizer, state);
            sheet = matches!(state.shot, Shot::Sheet(_));
        }
        // The window, or the sheet the state shows over it.
        let shown = match state.map(|state| state.shot) {
            Some(Shot::Sheet(_)) if !driver::has_mapped_sheet_layer(window.upcast_ref()) => {
                driver::open_sheet(window.upcast_ref()).unwrap_or_else(|| {
                    eprintln!("the state shows no sheet");
                    std::process::exit(1);
                })
            }
            _ => window.clone().upcast(),
        };
        if let Some(label) = cfg.get("TESSERA_PREVIEW_FOCUS") {
            eprintln!("capture stage: looking for focus target {label:?}");
            if let Err(error) = driver::focus_button(window.upcast_ref(), shown.upcast_ref(), label)
            {
                eprintln!("preview focus failed: {error}");
                std::process::exit(1);
            }
            eprintln!("capture stage: focus target found {label:?}");
        }
        if let Some(interaction) = cfg.get("TESSERA_PREVIEW_MEASURE_INTERACTION") {
            driver::prepare_interaction(
                shown.upcast_ref(),
                &Localizer::with_locale(&lang),
                interaction,
            );
        }
        if let Some(path) = cfg.measure() {
            if let Some(count) = hud {
                super::preferences_measure::dump_hud(&shown, &path, count, design, &lang);
            }
            measure::dump(shown.upcast_ref(), std::path::Path::new(&path));
        }
        if let Some(path) = cfg.wid() {
            let (frame, client) = xids(&shown);
            let tail = if sheet { " sheet" } else { "" };
            std::fs::write(path, format!("{frame} {client}{tail}\n"))
                .expect("the wid file is written");
            eprintln!("capture stage: wid written");
        }
        let done = cfg.done();
        let hold = cfg.hold().and_then(|secs| secs.parse().ok()).unwrap_or(30);
        let until = Instant::now() + Duration::from_secs(hold);
        // Serve the main context while the window is held: a screen reader asks the window many
        // small questions over D-Bus per focus change, and the answers come from this loop. A
        // sleep between rounds would put its length on every one of them; a blocking iteration
        // answers at once, and a tick lets the loop look at `done` and the deadline.
        let context = gtk4::glib::MainContext::default();
        let _tick = gtk4::glib::timeout_add_local(Duration::from_millis(100), || {
            gtk4::glib::ControlFlow::Continue
        });
        while Instant::now() < until {
            context.iteration(true);
            if done
                .as_ref()
                .is_some_and(|path| std::path::Path::new(path).exists())
            {
                break;
            }
        }
    }
}

#[cfg(target_os = "linux")]
fn main() {
    tessera_ui_test_support::first_frame::print();
    // The fake extension stands in for any extension: its section joins the core ones.
    imp::main(tessera_ui_test_support::test_support::extension::PreviewExtension::fake());
}

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    /// The rules reach the sample windows, so the Rules page names their applications and the
    /// tester gives the verdict of the rule that matches, as the Qt preview does.
    #[test]
    fn the_rules_reach_the_sample_windows() {
        use tessera_ui::preferences::app_display_name;
        let windows = super::imp::sample_windows("pt-BR");
        assert_eq!(app_display_name(&windows, "org.mozilla.firefox"), "Firefox");
        assert_eq!(app_display_name(&windows, "org.xfce.Terminal"), "Terminal");
        let windows = super::imp::sample_windows("en");
        let toolbox = windows
            .iter()
            .find(|window| window.app == "org.gimp.GIMP")
            .expect("the Rules preview includes the Gimp toolbox window");
        let rule = tessera_core::rules::WindowRule::with_titles("org.gimp.GIMP", ["^Toolbox"]);
        assert!(rule.matches(
            &toolbox.identity,
            tessera_core::model::WindowRole::Normal,
            toolbox.title.as_deref(),
        ));
    }

    #[test]
    fn the_window_lists_every_page_the_capture_names() {
        let mut model = tessera_ui::view_model::UiModel::for_locale("pt-BR").preferences;
        tessera_ui::preferences::preview_monitors(&mut model);
        tessera_ui::preferences::capture::reference(&mut model);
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
            let section = super::imp::page(name);
            assert!(
                section.offered(&model),
                "{name} ({section:?}) is not listed"
            );
        }
    }
}
