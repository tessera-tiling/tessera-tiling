// SPDX-License-Identifier: GPL-3.0-or-later
//! Coarse capture driver for the libadwaita preferences window.
//!
//! Opens the preferences window on one section and writes the rendered widget
//! snapshot to a PNG. The snapshot is the same rendering path the parity tests
//! use (`tests/parity/paintable_snapshots.rs`): it draws with the active theme
//! but without window-manager decorations.
//!
//! Environment:
//!   `TESSERA_PREVIEW_OUT`          output PNG path (required)
//!   `TESSERA_PREVIEW_PAGE`         section slug (default `session`)
//!   `TESSERA_PREVIEW_APPEARANCE`   `light` | `dark` (default `light`)
//!   `TESSERA_PREVIEW_SIZE`         `WxH` (default `1120x780`)
//!   `TESSERA_LANG`                 locale (default `pt-BR`)
//!   `TESSERA_PREVIEW_STATE`        one state of the shared capture table
//!                                  (`tessera_ui::preferences::capture`; `list` prints the names);
//!                                  its steps drive the real widgets and the PNG is the window, or
//!                                  the sheet a `Shot::Sheet` state opens
//!   `TESSERA_PREVIEW_ANY_COLLAPSE` accept the window in whichever (wide or compact) form it settles
//!   `TESSERA_PREVIEW_HOLD`         seconds the window stays open after the capture
//!   `TESSERA_PREVIEW_SCROLL`       `bottom` or a point offset: scrolls the page that far before
//!                                  the capture, to show what lies below the fold
//!   `TESSERA_PREVIEW_SWITCH_TO`    scroll the page to its bottom, then open this section through
//!                                  its sidebar row before the capture
//!   `TESSERA_PREVIEW_MEASURE`      JSON of the widget tree (geometry, text, icon, scroll) of what
//!                                  the capture shows; off when unset
//!
//! A state opens its page and answers the host the way the core table says (`Mode`); without a
//! state the window is the read-only preview of `TESSERA_PREVIEW_PAGE`.

#[cfg(target_os = "linux")]
#[path = "../../tessera-ui-gtk-toolkit/examples/support/preferences_measure.rs"]
mod preferences_measure;
#[cfg(target_os = "linux")]
#[path = "../../tessera-ui-gtk-toolkit/examples/support/preferences_state_driver.rs"]
mod preferences_state_driver;
#[cfg(target_os = "linux")]
#[path = "../../tessera-ui-gtk-toolkit/examples/support/preview_config.rs"]
mod preview_config;

#[cfg(target_os = "linux")]
fn main() {
    // The fake extension stands in for any extension: its section joins the core ones.
    imp::run(tessera_ui_test_support::test_support::extension::PreviewExtension::fake());
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("preferences_preview: Linux only");
}

#[cfg(target_os = "linux")]
pub(crate) mod imp {
    use super::preferences_state_driver as driver;
    use super::preview_config::PreviewConfig;
    use tessera_ui_test_support::test_support::extension::PreviewExtension;

    use std::cell::RefCell;
    use std::path::PathBuf;
    use std::rc::Rc;

    use gtk4::gdk::prelude::PaintableExt;
    use gtk4::glib;
    use gtk4::prelude::*;
    use tessera_ui::ChangeFailure;
    use tessera_ui::Design;
    use tessera_ui::application::{ActionBus, AppLifecycle, PreferencesHost};
    use tessera_ui::preferences::capture::{self, Mode, Shot};
    use tessera_ui::preferences::{
        AboutPaneModel, DiagnosticSummary, DisplayServer, Margins, OpenWindowRow, OpenWindows,
        PreferencesModel, SessionKind, WindowManagerId, WindowPlacement, WorkspaceAssignmentRow,
        WorkspaceLayoutRow,
    };
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::view_model::UiStyleChoice;
    use tessera_ui_adwaita::platform::color_scheme::{ColorScheme, ColorSchemeSource, local_from};
    use tessera_ui_adwaita::platform::loader::Adw;
    use tessera_ui_adwaita::runtime::start;
    use tessera_ui_gtk_toolkit::GtkRuntimeAdapter;

    /// A colour scheme that answers from the theme name alone, with no portal.
    struct NoPortal(String);

    impl ColorSchemeSource for NoPortal {
        fn portal(&self) -> Option<ColorScheme> {
            None
        }
        fn theme_name(&self) -> String {
            self.0.clone()
        }
        fn background(&self) -> Option<[f32; 3]> {
            None
        }
    }

    /// A picker the editor offers and never ends: the capture only shows its button.
    struct OfferedPicker;

    impl tessera_ui::preferences::WindowPicker for OfferedPicker {
        fn begin(
            &self,
            _done: Box<dyn FnOnce(tessera_ui::preferences::ClickPickOutcome)>,
        ) -> Result<(), tessera_ui::PickStartError> {
            Ok(())
        }

        fn cancel(&self) {}
    }

    /// Opens the window with the sections of `extension`, in the state it leaves.
    pub fn run(extension: PreviewExtension) {
        let cfg = PreviewConfig::from_env();
        let state = driver::state_of_env();
        let mode = state.map_or(Mode::Reject, |state| state.mode);
        let out = PathBuf::from(cfg.out().expect("TESSERA_PREVIEW_OUT is set"));
        let page = cfg.page().unwrap_or_else(|| {
            tessera_ui::preferences::navigation::SectionId::Session
                .id()
                .to_owned()
        });
        let theme = cfg.appearance().unwrap_or_else(|| "light".to_owned());
        let (width, height) = size(cfg.size().as_deref());
        let lang = cfg.lang().unwrap_or_else(|| "pt-BR".to_owned());

        gtk4::init().expect("the GTK display is available");
        if let Some(settings) = gtk4::Settings::default() {
            settings.set_gtk_enable_animations(false);
        }
        let look = tessera_ui_linux_test_support::adwaita::widget_suite_look()
            .expect("the libadwaita look is available");
        let adw: Adw = look.adw();
        adw.init().expect("libadwaita initializes");

        let theme_name = match theme.as_str() {
            "dark" => "Adwaita:dark",
            _ => "Adwaita",
        };
        let source = NoPortal(theme_name.to_owned());
        assert_eq!(
            local_from(&source),
            if theme == "dark" {
                ColorScheme::Dark
            } else {
                ColorScheme::Light
            },
            "{theme_name} resolves"
        );
        start(
            &adw,
            tessera_ui::color_scheme::SchemeChoice::System,
            &source,
        )
        .expect("libadwaita starts");
        // `start` leaves a light request on the system scheme; the capture must be the requested one.
        let manager = adw.style_manager().expect("the style manager");
        let nick = if theme == "dark" {
            "force-dark"
        } else {
            "force-light"
        };
        let class = glib::EnumClass::with_type(
            manager
                .find_property("color-scheme")
                .expect("color-scheme")
                .value_type(),
        )
        .expect("color-scheme enum");
        manager
            .set_property_from_value("color-scheme", &class.to_value_by_nick(nick).expect("nick"));

        let runtime = GtkRuntimeAdapter::new(Rc::new(look));
        runtime
            .register()
            .expect("the preview application registers");
        // A running Tessera owning the application id would take the activation and open its window, not ours.
        assert!(
            !runtime.is_remote(),
            "another process owns the application id on this session bus: run the preview on a private bus (dbus-run-session)"
        );

        let section = state.map_or_else(
            || {
                tessera_ui::preferences::navigation::SectionId::from_id(&page)
                    .unwrap_or(tessera_ui::preferences::navigation::SectionId::Session)
            },
            |state| state.page,
        );

        let localizer = tessera_i18n::Localizer::with_locale(&lang);
        let mut model = preview_model(&localizer, &lang, section);
        // A state is written against the reference pages of the core table; the page-only
        // preview keeps its own fixture.
        if state.is_some() {
            capture::reference(&mut model);
        }
        (extension.reference)(&mut model);
        if let Some(state) = state {
            (state.prepare)(&mut model);
        }
        let snapshot = Rc::new(RefCell::new(model));
        let taken = Rc::clone(&snapshot);
        let kept = Rc::clone(&snapshot);
        let windows = Rc::new(sample_windows(&lang));
        let on_change = move |change: tessera_ui::PreferencesChange| match mode {
            Mode::Accept => {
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
        runtime.set_sections(extension.sections);
        runtime.configure_preferences(
            snapshot.borrow().clone(),
            Rc::new(move || taken.borrow().clone()),
            Rc::new(move || OpenWindows::Listed((*windows).clone())),
            Some(Rc::new(OfferedPicker)),
            Rc::new(on_change),
        );
        runtime.activate();
        pump();
        let action = tessera_ui::preferences::navigation::preferences_page_action(section);
        runtime.activate_action(&action);

        let window = wait_window();
        window.set_visible(false);
        tessera_ui_gtk_toolkit::preferences::hold_width(&window, width);
        window.set_default_size(width, height);

        show_page(&window, section.id());
        window.present();
        let compact =
            width <= tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.compact_width() as i32;
        let split = find_widget(window.upcast_ref(), &|w| {
            w.type_().name() == "AdwOverlaySplitView"
        });
        // Wait for the window to reach the target width, apply its breakpoint, and draw a frame.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            pump();
            let snapshot = gtk4::Snapshot::new();
            gtk4::WidgetPaintable::new(Some(window.upcast_ref::<gtk4::Widget>())).snapshot(
                &snapshot,
                f64::from(width),
                f64::from(height),
            );
            // The requested width is the content width; any CSD shadow is outside it.
            let at_width = window.is_mapped() && window.width() == width;
            // A large text scale collapses the split view at a wide width on its own: a
            // capture of that state asks for it with `TESSERA_PREVIEW_ANY_COLLAPSE`.
            let at_collapse = cfg.any_collapse()
                || split
                    .as_ref()
                    .is_none_or(|s| s.property::<bool>("collapsed") == compact);
            if at_width && at_collapse && snapshot.to_node().is_some() {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "the window reaches {width}x{height} (got {}x{}, collapsed={:?})",
                window.width(),
                window.height(),
                split.as_ref().map(|s| s.property::<bool>("collapsed")),
            );
            settle();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        for i in 0..30 {
            if i % 5 == 4 {
                fn kick(w: &gtk4::Widget) {
                    if w.downcast_ref::<gtk4::DrawingArea>().is_some() {
                        w.queue_resize();
                    }
                    let mut c = w.first_child();
                    while let Some(x) = c {
                        kick(&x);
                        c = x.next_sibling();
                    }
                }
                kick(window.upcast_ref());
            }
            settle();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        if let Some(want) = cfg.scroll() {
            fn scrolled(w: &gtk4::Widget, out: &mut Vec<gtk4::ScrolledWindow>) {
                if let Some(s) = w.downcast_ref::<gtk4::ScrolledWindow>()
                    && s.is_mapped()
                {
                    out.push(s.clone());
                }
                let mut c = w.first_child();
                while let Some(x) = c {
                    scrolled(&x, out);
                    c = x.next_sibling();
                }
            }
            let mut all = Vec::new();
            scrolled(window.upcast_ref(), &mut all);
            let range = |s: &gtk4::ScrolledWindow| {
                let a = s.vadjustment();
                a.upper() - a.page_size()
            };
            // The page is the scrolled window with the most to scroll.
            let page = all
                .iter()
                .max_by(|a, b| range(a).total_cmp(&range(b)))
                .expect("a mapped scrolled window");
            let target = || {
                if want == "bottom" {
                    range(page)
                } else {
                    want.parse::<f64>()
                        .expect("TESSERA_PREVIEW_SCROLL is `bottom` or points")
                        .min(range(page))
                }
            };
            let adjustment = page.vadjustment();
            adjustment.set_value(target());
            for _ in 0..30 {
                settle();
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            // A late layout moves the end: scroll again once the page has settled.
            adjustment.set_value(target());
            settle();
        }
        if let Some(target) = cfg.switch_to() {
            driver::switch_page(window.upcast_ref(), &target);
        }
        let shot = state.map(|state| state.shot);
        if let Some(state) = state {
            driver::reach(window.upcast_ref(), &localizer, state);
        }
        // The window, or the sheet the state shows over it: a toplevel in the plain look, a
        // dialog inside the window (named `preferences.sheet-layer`) in libadwaita, which the
        // window snapshot already holds.
        let is_sheet = matches!(shot, Some(Shot::Sheet(_)));
        if is_sheet {
            driver::settle_rounds(10, std::time::Duration::from_millis(50));
        }
        let in_window_sheet = is_sheet && driver::has_mapped_sheet_layer(window.upcast_ref());
        let shown: gtk4::Window = if is_sheet && !in_window_sheet {
            driver::open_sheet(window.upcast_ref())
                .or_else(|| {
                    // An `AdwDialog` floats inside its window instead of being a toplevel.
                    window
                        .find_property("visible-dialog")
                        .and_then(|_| window.property::<Option<glib::Object>>("visible-dialog"))
                        .map(|_| window.clone().upcast())
                })
                .unwrap_or_else(|| {
                    eprintln!("the state shows no sheet");
                    std::process::exit(1);
                })
        } else {
            window.clone().upcast()
        };
        let (shot_width, shot_height) = if is_sheet && !in_window_sheet {
            driver::settle_rounds(3, std::time::Duration::from_millis(50));
            (shown.width().max(1), shown.height().max(1))
        } else {
            (width, height)
        };
        // A real-compositor capture of the search results popover: it is its own surface, so
        // the widget snapshot above never holds it. The window stays open for `vm.sh --shot`.
        if let Some(text) = cfg.search() {
            let entry = find_widget(window.upcast_ref(), &|w| w.is::<gtk4::SearchEntry>())
                .and_downcast::<gtk4::SearchEntry>()
                .expect("the sidebar search field");
            let popover = find_widget(window.upcast_ref(), &|w| w.is::<gtk4::Popover>())
                .and_downcast::<gtk4::Popover>()
                .expect("the search results popover");
            entry.grab_focus();
            entry.set_text(&text);
            while !popover.is_mapped() {
                glib::MainContext::default().iteration(true);
            }
            settle();
            render_png(
                &popover,
                popover.width().max(1),
                popover.height().max(1),
                &out.with_extension("search.png"),
            );
            let hold = cfg.hold().map_or(8, |s| s.parse().expect("seconds"));
            let until = std::time::Instant::now() + std::time::Duration::from_secs(hold);
            while std::time::Instant::now() < until {
                settle();
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        }
        render_png(&shown, shot_width, shot_height, &out);
        if let Some(interaction) = cfg.get("TESSERA_PREVIEW_MEASURE_INTERACTION") {
            driver::prepare_interaction(shown.upcast_ref(), &localizer, interaction);
        }
        if let Some(path) = cfg.measure() {
            super::preferences_measure::dump(shown.upcast_ref(), &path);
            // The dump writer lives in the GTK toolkit crate, which this change may not edit, so
            // the icon load state is joined onto its output here.
            annotate_icon_load(shown.upcast_ref(), &path);
            // The same writer samples a rendered surface only for the window and the sidebar, so a
            // label, a box or a row reports no paint and the colour rule reads it as unmeasured.
            annotate_paint(shown.upcast_ref(), &path);
        }
        eprintln!("preferences_preview: wrote {}", out.display());
        if cfg.editor() {
            let lbl = find_widget(window.upcast_ref(), &|w| {
                w.downcast_ref::<gtk4::Label>()
                    .is_some_and(|b| b.label().as_str() == localizer.text("ui-rules-new"))
            })
            .expect("new rule label");
            let new = lbl
                .ancestor(gtk4::Button::static_type())
                .and_downcast::<gtk4::Button>()
                .expect("new rule button");
            new.emit_clicked();
            for _ in 0..30 {
                settle();
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            render_png(&window, width, height, &out.with_extension("editor.png"));
            let names = RefCell::new(Vec::new());
            let _ = find_widget(window.upcast_ref(), &|w| {
                if let Some(c) = w.downcast_ref::<gtk4::CheckButton>() {
                    names.borrow_mut().push(format!("{:?}", c.label()));
                }
                false
            });
            eprintln!("checks: {:?}", names.borrow());
            let lbl = find_widget(window.upcast_ref(), &|w| {
                w.downcast_ref::<gtk4::Label>()
                    .is_some_and(|b| b.label().as_str() == localizer.text("ui-rules-effect-float"))
            })
            .expect("float label");
            let mut up = lbl.parent();
            let float = loop {
                let node = up.expect("a switch near the label");
                if let Some(sw) = find_widget(&node, &|w| w.is::<gtk4::Switch>()) {
                    break sw.downcast::<gtk4::Switch>().unwrap();
                }
                up = node.parent();
            };
            float.set_active(!float.is_active());
            for _ in 0..30 {
                settle();
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            render_png(&window, width, height, &out.with_extension("floating.png"));
        }
        // The window stays open for an assistive-technology run or a compositor capture.
        if let Some(hold) = cfg.hold().and_then(|s| s.parse::<u64>().ok()) {
            let until = std::time::Instant::now() + std::time::Duration::from_secs(hold);
            while std::time::Instant::now() < until {
                settle();
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        }
    }

    fn size(spec: Option<&str>) -> (i32, i32) {
        let default_size = format!(
            "{}x{}",
            tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.width(),
            tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.height()
        );
        let spec = spec.unwrap_or(&default_size);
        let (w, h) = spec.split_once('x').expect("TESSERA_PREVIEW_SIZE is WxH");
        (
            w.parse().expect("a numeric width"),
            h.parse().expect("a numeric height"),
        )
    }

    fn preview_model(
        localizer: &tessera_i18n::Localizer,
        lang: &str,
        section: tessera_ui::preferences::navigation::SectionId,
    ) -> PreferencesModel {
        use tessera_core::layout::LayoutId;

        let mut model =
            PreferencesModel::from_config(tessera_settings::Settings::default(), localizer);
        model.drawn = DrawnValues::for_design(Design::Gnome);
        model.active_tab = section;
        tessera_ui::preferences::preview_monitors(&mut model);
        // The Pro pages and the prototype's sample rows; the fixture below keeps its own facts.
        capture::reference(&mut model);
        model.workspace_layout_rows = vec![
            WorkspaceLayoutRow {
                workspace: 0,
                name: tr(lang, "Trabalho"),
                layout: LayoutId::Tall,
            },
            WorkspaceLayoutRow {
                workspace: 1,
                name: tr(lang, "Desenvolvimento"),
                layout: LayoutId::Wide,
            },
            WorkspaceLayoutRow {
                workspace: 2,
                name: tr(lang, "Pessoal"),
                layout: LayoutId::Column,
            },
        ];
        model.layouts.active_cycle = vec![
            LayoutId::Tall,
            LayoutId::Wide,
            LayoutId::Column,
            LayoutId::Maximized,
        ];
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
        model.application.autostart = tessera_ui::autostart::AutostartState::Enabled;
        model.workspace_assignment_rows = vec![
            WorkspaceAssignmentRow {
                id: "org.mozilla.firefox".to_owned(),
                window_titles: vec![tr(lang, "Caixa de entrada")],
                workspace: 2,
                enabled: true,
            },
            WorkspaceAssignmentRow {
                id: "org.mozilla.firefox".to_owned(),
                window_titles: Vec::new(),
                workspace: 0,
                enabled: true,
            },
            WorkspaceAssignmentRow {
                id: "org.gnome.Terminal".to_owned(),
                window_titles: Vec::new(),
                workspace: 1,
                enabled: true,
            },
        ];
        model.floating.add_application("org.gnome.Calculator");
        model.floating.add_application("org.gimp.GIMP");
        let _ = model
            .floating
            .set_rule_titles(1, vec![tr(lang, "^Caixa de ferramentas")]);
        model.shortcuts.registration = tessera_ui::ShortcutRegistration::Registered;
        // The window-manager adapter hides decorations, so the page offers the title bars.
        model.general.decorations_support =
            tessera_ui::preferences::DecorationsSupport::Supported {
                refusals: Vec::new(),
            };
        // The Shortcuts page counts one conflict (`Conflitos (1)`).
        model.shortcuts.collisions = vec![tessera_ui::preferences::ShortcutCollisionRow {
            command: tessera_core::actions::ids::FOCUS_MAIN.to_owned(),
            accelerator: "<Alt><Shift>M".to_owned(),
            owner: "GNOME Shell".to_owned(),
        }];
        model.about = AboutPaneModel {
            ui_provider: "GTK 4 · libadwaita".to_owned(),
            toolkit_version: String::new(),
            session: SessionKind::Desktop {
                desktop: Some(vec!["GNOME".to_owned()]),
                display: Some(DisplayServer::Wayland),
            },
            window_manager: WindowManagerId::GnomeShell,
            language: tessera_i18n::language_name(localizer.locale()),
        };
        model.fill_desktop_copy(tessera_ui::Desktop::named_by("GNOME"));
        model.debug.diagnostic_summary = Some(DiagnosticSummary {
            outputs: model.outputs.clone(),
            window_count: 9,
            managed_window_count: 9,
            ..tessera_ui_test_support::adapters::quiet_summary()
        });
        model
    }

    /// The reference captures are English: the fixture's own names follow `TESSERA_LANG`.
    fn tr(lang: &str, pt: &str) -> String {
        let en = lang.starts_with("en");
        match (en, pt) {
            (true, "Principal") => "Primary",
            (true, "Trabalho") => "Work",
            (true, "Desenvolvimento") => "Development",
            (true, "Pessoal") => "Personal",
            (true, "Documentação do projeto") => "Project documentation",
            (true, "tessera — desenvolvimento") => "tessera — development",
            (true, "Preferências — desenho") => "Preferences — design",
            (true, "Calculadora") => "Calculator",
            (true, "Arquivos") => "Files",
            (true, "Caixa de entrada") => "Inbox",
            (true, "^Caixa de ferramentas") => "^Toolbox",
            _ => pt,
        }
        .to_owned()
    }

    fn sample_windows(lang: &str) -> Vec<OpenWindowRow> {
        let row = |app: &str, name: &str, title: &str, window: u64, area: u32, floating: bool| {
            OpenWindowRow {
                identity: tessera_core::model::ApplicationIdentity::from_wm_class(app),
                app_name: Some(tr(lang, name)),
                size: None,
                app: app.to_owned(),
                instance: app.to_lowercase(),
                title: Some(tr(lang, title)),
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
            row(
                "org.mozilla.firefox",
                "Firefox",
                "Documentação do projeto",
                1,
                0,
                false,
            ),
            row(
                "org.gnome.Terminal",
                "Terminal",
                "tessera — desenvolvimento",
                2,
                0,
                false,
            ),
            row(
                "org.gnome.TextEditor",
                "Editor",
                "Preferências — desenho",
                3,
                0,
                false,
            ),
            row(
                "org.gnome.Calculator",
                "Calculadora",
                "Calculadora",
                4,
                0,
                true,
            ),
            row(
                "org.gnome.TextEditor",
                "Editor",
                "tessera-ui — navigation.rs",
                5,
                1,
                false,
            ),
            row("org.gnome.Nautilus", "Arquivos", "Downloads", 6, 1, false),
            row(
                "org.mozilla.firefox",
                "Firefox",
                "Caixa de entrada",
                7,
                2,
                false,
            ),
        ]
    }

    fn wait_window() -> gtk4::ApplicationWindow {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        loop {
            pump();
            if let Some(window) = gtk4::Window::list_toplevels()
                .into_iter()
                .find_map(|top| top.downcast::<gtk4::ApplicationWindow>().ok())
                && window.is_mapped()
                && window.width() > 0
            {
                return window;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "the preferences window opens"
            );
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }

    fn show_page(window: &gtk4::ApplicationWindow, page: &str) {
        let stack = find_stack(window.upcast_ref())
            .unwrap_or_else(|| panic!("the window has a section stack"));
        assert!(
            stack.child_by_name(page).is_some(),
            "the window has a {page} page"
        );
        stack.set_visible_child_name(page);
        settle();
    }

    fn render_png(
        window: &impl IsA<gtk4::Widget>,
        target_width: i32,
        target_height: i32,
        out: &std::path::Path,
    ) {
        let paintable = gtk4::WidgetPaintable::new(Some(window.upcast_ref::<gtk4::Widget>()));
        let snapshot = gtk4::Snapshot::new();
        paintable.snapshot(&snapshot, f64::from(target_width), f64::from(target_height));
        let node = snapshot.to_node().expect("the window drew a render node");
        let renderer = window
            .upcast_ref::<gtk4::Widget>()
            .native()
            .and_then(|native| native.renderer())
            .expect("the window has a renderer");
        let texture = renderer.render_texture(&node, None);
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent).expect("the output directory exists");
        }
        texture.save_to_png(out).expect("the texture saves as PNG");
    }

    fn settle() {
        for _ in 0..20 {
            glib::MainContext::default().iteration(false);
        }
    }

    fn pump() {
        while glib::MainContext::default().iteration(false) {}
    }

    fn find_stack(root: &gtk4::Widget) -> Option<gtk4::Stack> {
        find_widget(root, &|widget| {
            widget.downcast_ref::<gtk4::Stack>().is_some_and(|stack| {
                stack
                    .child_by_name(tessera_ui::preferences::navigation::SectionId::Spacing.id())
                    .is_some()
            })
        })
        .and_downcast()
    }

    fn find_widget(
        root: &gtk4::Widget,
        test: &dyn Fn(&gtk4::Widget) -> bool,
    ) -> Option<gtk4::Widget> {
        if test(root) {
            return Some(root.clone());
        }
        let mut child = root.first_child();
        while let Some(node) = child {
            if let Some(found) = find_widget(&node, test) {
                return Some(found);
            }
            child = node.next_sibling();
        }
        None
    }
    /// The widgets under `root` in the order the dump writer emits them, so each load state joins
    /// the entry of the same widget.
    fn widget_order(root: &gtk4::Widget) -> Vec<gtk4::Widget> {
        let mut stack = vec![root.clone()];
        let mut order = Vec::new();
        while let Some(widget) = stack.pop() {
            let mut child = widget.first_child();
            while let Some(next) = child {
                child = next.next_sibling();
                stack.push(next);
            }
            order.push(widget);
        }
        order
    }

    /// `Some(true)` when the image resolved an icon, `Some(false)` when it holds none or a name
    /// the theme lacks, `None` for a widget that is not an image. A named icon the theme lacks is
    /// how GTK draws the missing-image fallback the icon rule rejects.
    fn icon_load_state(widget: &gtk4::Widget) -> Option<bool> {
        let image = widget.downcast_ref::<gtk4::Image>()?;
        Some(match image.storage_type() {
            gtk4::ImageType::IconName => image
                .icon_name()
                .is_some_and(|name| gtk4::IconTheme::for_display(&image.display()).has_icon(&name)),
            gtk4::ImageType::Paintable | gtk4::ImageType::Gicon => true,
            _ => false,
        })
    }

    fn annotate_icon_load(root: &gtk4::Widget, path: &std::path::Path) {
        let loaded: Vec<Option<bool>> = widget_order(root).iter().map(icon_load_state).collect();
        let dump = std::fs::read_to_string(path).expect("the measure file is readable");
        std::fs::write(path, super::annotate_dump(&dump, &loaded))
            .expect("the measure file is written");
    }

    fn annotate_paint(root: &gtk4::Widget, path: &std::path::Path) {
        let paints = paint_samples(root);
        let dump = std::fs::read_to_string(path).expect("the measure file is readable");
        std::fs::write(path, super::fill_paint(&dump, &paints))
            .expect("the measure file is written");
    }

    /// The toolkit ink of a widget as the JSON RGBA array the dump reports.
    fn rgba_json(color: gtk4::gdk::RGBA) -> String {
        let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
        format!(
            "[{},{},{},{}]",
            channel(color.red()),
            channel(color.green()),
            channel(color.blue()),
            channel(color.alpha())
        )
    }

    /// The paint each dump entry still lacks, in the order the dump writer emits them.
    fn paint_samples(root: &gtk4::Widget) -> Vec<super::Paint> {
        let owner = root
            .root()
            .and_then(|root| root.downcast::<gtk4::Window>().ok())
            .expect("the measured widget has a window root");
        let (width, height) = (root.width().max(1), root.height().max(1));
        let snapshot = gtk4::Snapshot::new();
        gtk4::WidgetPaintable::new(Some(root)).snapshot(
            &snapshot,
            f64::from(width),
            f64::from(height),
        );
        let node = snapshot.to_node().expect("the preview has a render node");
        let texture = owner
            .native()
            .and_then(|native| native.renderer())
            .expect("the preview has a renderer")
            .render_texture(
                &node,
                Some(&gtk4::graphene::Rect::new(
                    0.0,
                    0.0,
                    width as f32,
                    height as f32,
                )),
            );
        let (pixel_width, pixel_height) = (texture.width() as usize, texture.height() as usize);
        let (scale_x, scale_y) = (
            pixel_width as f64 / f64::from(width),
            pixel_height as f64 / f64::from(height),
        );
        let mut pixels = vec![0; pixel_width * pixel_height * 4];
        texture.download(&mut pixels, pixel_width * 4);
        widget_order(root)
            .iter()
            .map(|widget| {
                // A widget that is not mapped or has no area draws nothing, so it reports no paint:
                // a sample from its box would claim a paint it never made.
                if !super::is_painted(widget.is_mapped(), widget.width(), widget.height()) {
                    return super::Paint {
                        surface: None,
                        foreground: None,
                    };
                }
                let (x, y) = widget
                    .compute_point(root, &gtk4::graphene::Point::new(0.0, 0.0))
                    .map_or((0.0, 0.0), |point| {
                        (f64::from(point.x()), f64::from(point.y()))
                    });
                super::Paint {
                    surface: super::rendered_rgba(
                        &pixels,
                        pixel_width,
                        scale_x,
                        scale_y,
                        x + 1.0,
                        y + 1.0,
                    ),
                    // The toolkit's own ink of the widget: the text colour of a label, the theme
                    // foreground of any other node. The writer reports it only for group titles.
                    foreground: Some(rgba_json(widget.color())),
                }
            })
            .collect()
    }
}

/// Joins the icon load state onto a measure dump. `loaded[i]` describes the widget at dump index
/// `i`: `Some` for an image, `None` for anything else. The dump writer emits one JSON object per
/// line in that same order and nothing else; a dump of any other shape is refused rather than
/// mislabelled.
#[cfg(any(target_os = "linux", test))]
fn annotate_dump(dump: &str, loaded: &[Option<bool>]) -> String {
    let entries: Vec<&str> = dump
        .lines()
        .filter(|line| line.starts_with('{'))
        .map(|line| line.strip_suffix(',').unwrap_or(line))
        .collect();
    assert_eq!(
        entries.len(),
        loaded.len(),
        "the measure dump has {} entries but the widget tree has {}",
        entries.len(),
        loaded.len(),
    );
    let entries: Vec<String> = entries
        .iter()
        .zip(loaded)
        .map(|(entry, state)| match state {
            Some(resolved) => {
                let mut body = entry.to_string();
                assert!(body.ends_with('}'), "a measure entry is one JSON object");
                body.pop();
                body.push_str(&format!(",\"icon_loaded\":{resolved}}}"));
                body
            }
            None => entry.to_string(),
        })
        .collect();
    format!("[\n{}\n]\n", entries.join(",\n"))
}

/// The paint one dump entry still lacks, as the JSON arrays the dump already reports. `None` where
/// the dump writer reported one.
#[cfg(any(target_os = "linux", test))]
struct Paint {
    surface: Option<String>,
    foreground: Option<String>,
}

/// Fills the `surface_rgba` and `foreground_rgba` the dump writer left `null`, entry by entry.
/// `paints[i]` describes the widget at dump index `i`. The dump writer emits one JSON object per
/// line in that same order and nothing else; a dump of any other shape is refused rather than
/// mislabelled. A field the writer already reports is never overwritten.
#[cfg(any(target_os = "linux", test))]
fn fill_paint(dump: &str, paints: &[Paint]) -> String {
    let entries: Vec<&str> = dump
        .lines()
        .filter(|line| line.starts_with('{'))
        .map(|line| line.strip_suffix(',').unwrap_or(line))
        .collect();
    assert_eq!(
        entries.len(),
        paints.len(),
        "the measure dump has {} entries but the widget tree has {}",
        entries.len(),
        paints.len(),
    );
    let entries: Vec<String> = entries
        .iter()
        .zip(paints)
        .map(|(entry, paint)| {
            let mut body = entry.to_string();
            for (field, value) in [
                ("surface_rgba", paint.surface.as_deref()),
                ("foreground_rgba", paint.foreground.as_deref()),
            ] {
                let Some(value) = value else { continue };
                body = body.replace(
                    &format!("\"{field}\":null"),
                    &format!("\"{field}\":{value}"),
                );
            }
            body
        })
        .collect();
    format!("[\n{}\n]\n", entries.join(",\n"))
}

/// Whether a widget draws anything the dump may sample. A widget that is not mapped or has no
/// area paints no pixel of its own, so reporting a colour for it would claim a paint it never made.
#[cfg(any(target_os = "linux", test))]
fn is_painted(mapped: bool, width: i32, height: i32) -> bool {
    mapped && width > 0 && height > 0
}

/// The rendered colour at window point (`x`, `y`) as a JSON RGBA array, or `None` outside the
/// snapshot. The texture is BGRA and the dump reports RGBA.
#[cfg(target_os = "linux")]
fn rendered_rgba(
    pixels: &[u8],
    width: usize,
    scale_x: f64,
    scale_y: f64,
    x: f64,
    y: f64,
) -> Option<String> {
    let (x, y) = (
        (x * scale_x).round() as usize,
        (y * scale_y).round() as usize,
    );
    if x >= width {
        return None;
    }
    let index = (y * width + x) * 4;
    if index + 3 >= pixels.len() {
        return None;
    }
    Some(format!(
        "[{},{},{},{}]",
        pixels[index + 2],
        pixels[index + 1],
        pixels[index],
        pixels[index + 3]
    ))
}

#[cfg(test)]
mod tests {
    use super::{Paint, annotate_dump, fill_paint, is_painted};

    /// Only a widget that is on screen and has an area draws a pixel worth reporting. A real
    /// Adwaita dump is mostly widgets that are not mapped or have no area.
    #[test]
    fn only_a_drawn_widget_reports_its_paint() {
        assert!(is_painted(true, 120, 24));
        assert!(!is_painted(false, 120, 24));
        assert!(!is_painted(true, 0, 24));
        assert!(!is_painted(true, 120, 0));
    }

    /// An image gains the boolean the icon rule reads; a widget that is not an image is unchanged.
    #[test]
    fn the_icon_load_state_is_joined_onto_image_widgets_only() {
        let dump = "[\n{\"scroll\":null},\n{\"scroll\":1.0},\n{\"scroll\":null}\n]\n";
        let annotated = annotate_dump(dump, &[None, Some(true), Some(false)]);
        assert_eq!(
            annotated,
            "[\n{\"scroll\":null},\n{\"scroll\":1.0,\"icon_loaded\":true},\n{\"scroll\":null,\"icon_loaded\":false}\n]\n",
        );
    }

    /// The colour rule reads `surface_rgba` and `foreground_rgba` as four channels; a field the
    /// writer already reported keeps its value, and one no sample reaches stays `null`.
    #[test]
    fn the_paint_is_joined_only_where_the_writer_reported_none() {
        let dump = "[\n{\"surface_rgba\":null,\"foreground_rgba\":null},\n{\"surface_rgba\":[1,2,3,255],\"foreground_rgba\":null}\n]\n";
        let annotated = fill_paint(
            dump,
            &[
                Paint {
                    surface: Some("[220,220,220,255]".to_owned()),
                    foreground: Some("[10,10,10,255]".to_owned()),
                },
                Paint {
                    surface: Some("[9,9,9,255]".to_owned()),
                    foreground: None,
                },
            ],
        );
        assert_eq!(
            annotated,
            "[\n{\"surface_rgba\":[220,220,220,255],\"foreground_rgba\":[10,10,10,255]},\n{\"surface_rgba\":[1,2,3,255],\"foreground_rgba\":null}\n]\n",
        );
    }
}
