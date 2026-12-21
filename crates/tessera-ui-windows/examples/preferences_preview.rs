// SPDX-License-Identifier: GPL-3.0-or-later
//! Win32 preferences preview for capture evidence: opens the real Preferences window on one
//! page with sample data (the windows, the rules, the margins), as the GTK and
//! AppKit previews do. The maintainers' Windows capture harness (`windows.ps1 -Preview`) drives it.
//!
//! The page is the first argument, or:
//! Env:
//!   TESSERA_PREVIEW_PAGE=areas|layouts|rules|appearance|shortcuts|mouse|application|about|pro
//!   TESSERA_PREVIEW_PRO_STATE=offer|licensed|invalid  licensed shows holder
//!     "Alex Exemplo"; invalid is the refused-key error state for the synthetic key
//!     TESSERA-INVALID-KEY on the pro page (default offer; no backend involved)
//!
//! The preview accepts every edit and keeps the window up until the process is stopped.

#[cfg(windows)]
pub(crate) mod imp {
    use std::rc::Rc;

    use tessera_core::layout::LayoutId;
    use tessera_i18n::Localizer;
    use tessera_settings::Settings;
    use tessera_ui::Platform;
    use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
    use tessera_ui::preferences::{
        AboutPaneModel, DiagnosticSummary, Margins, OpenWindowRow, OpenWindows, SessionKind,
        WindowManagerId, WindowPlacement, WorkspaceLayoutRow,
    };
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::{ActionBus, AppLifecycle, Design, PreferencesHost, PreferencesModel};
    use tessera_ui_windows::Win32RuntimeAdapter;

    fn page(name: &str) -> SectionId {
        match name {
            "application" | "aplicativo" => SectionId::Application,
            "areas" | "session" => SectionId::Session,
            "layouts" => SectionId::Layouts,
            "rules" | "regras" => SectionId::Rules,
            "spacing" | "aparencia" => SectionId::Spacing,
            "shortcuts" | "atalhos" => SectionId::Shortcuts,
            "mouse" => SectionId::Mouse,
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

    fn sample_windows(lang: &str) -> Vec<OpenWindowRow> {
        let row = |app: &str, name: &str, title: &str, window: u64, area: u32, floating: bool| {
            OpenWindowRow {
                identity: Default::default(),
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
            row("firefox.exe", "Firefox", "Caixa de entrada", 7, 2, false),
            row(
                "firefox.exe",
                "Firefox",
                "Documentação do projeto",
                1,
                0,
                false,
            ),
            row(
                "WindowsTerminal.exe",
                "Terminal",
                "tessera — desenvolvimento",
                2,
                0,
                false,
            ),
            row(
                "notepad.exe",
                "Editor",
                "Preferências — desenho",
                3,
                0,
                false,
            ),
            row(
                "CalculatorApp.exe",
                "Calculadora",
                "Calculadora",
                4,
                0,
                true,
            ),
            row(
                "notepad.exe",
                "Editor",
                "tessera-ui — navigation.rs",
                5,
                1,
                false,
            ),
            // Named by the system, placed by no one: the rule of the tester that names it by title.
            OpenWindowRow {
                identity: Default::default(),
                app_name: Some("Gimp".to_owned()),
                size: None,
                app: "gimp.exe".to_owned(),
                instance: "gimp".to_owned(),
                title: Some("Caixa de ferramentas".to_owned()),
                placement: None,
                workspace: None,
            },
            row("explorer.exe", "Arquivos", "Downloads", 6, 1, false),
            // The vertical monitor holds two arranged windows.
            on_output(
                row("WindowsTerminal.exe", "Terminal", "logs", 8, 0, false),
                2,
            ),
            on_output(row("notepad.exe", "Editor", "notas.txt", 9, 0, false), 2),
        ]
    }

    fn on_output(mut row: OpenWindowRow, output: u32) -> OpenWindowRow {
        if let Some(placement) = row.placement.as_mut() {
            placement.output = Some(output);
        }
        row
    }

    /// Opens the window with the sections of `extension`, in the state it leaves.
    pub fn main(
        tessera_ui_test_support::test_support::extension::PreviewExtension {
            sections,
            reference,
        }: tessera_ui_test_support::test_support::extension::PreviewExtension,
    ) {
        let requested = std::env::args()
            .nth(1)
            .or_else(|| std::env::var("TESSERA_PREVIEW_PAGE").ok())
            .unwrap_or_else(|| "areas".into());
        let page = page(&requested);
        let lang = std::env::var("TESSERA_LANG").unwrap_or_else(|_| "pt-BR".to_owned());

        let localizer = Localizer::with_locale(&lang);
        let mut model = PreferencesModel::from_config(Settings::default(), &localizer);
        tessera_ui::preferences::preview_monitors(&mut model);
        tessera_ui::preferences::capture::reference(&mut model);
        // A Free install keeps the custom layouts locked; TESSERA_PREVIEW_PRO_STATE=licensed
        // grants them. No backend is consulted and no real key exists.
        model.custom_layouts = match std::env::var("TESSERA_PREVIEW_PRO_STATE").as_deref() {
            Ok("licensed") => tessera_ui::extension::FeatureGate::Available,
            _ => tessera_ui::extension::FeatureGate::Locked,
        };
        reference(&mut model);
        model.drawn = DrawnValues::for_design(Design::Windows);
        model.layouts.active_cycle = vec![
            LayoutId::Tall,
            LayoutId::Wide,
            LayoutId::Column,
            LayoutId::Maximized,
        ];
        model.mouse.mouse_swaps_windows = true;
        model.mouse.mouse_resizes_windows = true;
        model.floating.add_application("CalculatorApp.exe");
        model.floating.add_application("gimp.exe");
        let _ = model
            .floating
            .set_rule_titles(1, vec!["^Caixa de ferramentas".to_owned()]);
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
        // State: the margins on, the autostart on, the HUD notices and the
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
        // The rows the Windows session cannot back, with the reasons the application gives.
        tessera_ui_test_support::test_support::platform_session::apply_platform_session(
            &mut model,
            &localizer,
            Platform::Windows,
        );
        model.application.autostart = tessera_ui::autostart::AutostartState::Enabled;
        model.shortcuts.registration = tessera_ui::ShortcutRegistration::Registered;
        model.about = AboutPaneModel {
            ui_provider: "Win32".to_owned(),
            toolkit_version: String::new(),
            session: SessionKind::Windows { major: 11 },
            window_manager: WindowManagerId::Named("DWM".to_owned()),
            language: tessera_i18n::language_name(&lang),
        };
        model.debug.diagnostic_summary = Some(DiagnosticSummary {
            outputs: model.outputs.clone(),
            window_count: 9,
            managed_window_count: 9,
            ..tessera_ui_test_support::adapters::quiet_summary()
        });

        let adapter = Win32RuntimeAdapter::new();
        adapter.set_sections(sections);
        let taken = model.clone();
        let preview_lang = lang.clone();
        adapter.configure_preferences(
            model,
            Rc::new(move || taken.clone()),
            Rc::new(move || OpenWindows::Listed(sample_windows(&preview_lang))),
            None,
            Rc::new(|_| Ok(())),
        );
        adapter.activate_action(&preferences_page_action(page));
        adapter.run(&[]);
    }
}

#[cfg(windows)]
fn main() {
    // The fake extension stands in for any extension: its section joins the core ones.
    imp::main(tessera_ui_test_support::test_support::extension::PreviewExtension::fake());
}

#[cfg(not(windows))]
fn main() {}
