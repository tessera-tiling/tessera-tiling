// SPDX-License-Identifier: GPL-3.0-or-later
//! Publishes the real tray item and its menu on the session bus and keeps it there for a
//! capture, until the file named by `TESSERA_PREVIEW_DONE` appears.
//!
//! Env: `TESSERA_LANG` (default `pt-BR`), `TESSERA_PREVIEW_DONE` (required),
//! `TESSERA_PREVIEW_LAYOUT` (`tall` default, `column` for the GNOME 4.1 capture).

#[cfg(target_os = "linux")]
fn main() {
    use std::sync::Arc;
    use std::time::Duration;

    use tessera_core::layout::LayoutId;
    use tessera_i18n::Localizer;
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::tray::tray_menu_with;
    use tessera_ui::tray::{
        TrayActionCallback, TrayLayoutPlace, TrayMenuModel, TrayProfiles, TrayProvider,
        TrayShortcut,
    };
    use tessera_ui_test_support::test_support::extension::FakeTrayEntry;

    let done = std::env::var_os("TESSERA_PREVIEW_DONE").expect("TESSERA_PREVIEW_DONE is not set");
    let lang = std::env::var("TESSERA_LANG").unwrap_or_else(|_| "pt-BR".into());
    // 4.1 harness knob: the GNOME AppIndicator capture needs Columns selected.
    let selected = match std::env::var("TESSERA_PREVIEW_LAYOUT").as_deref() {
        Ok("column") => LayoutId::Column,
        _ => LayoutId::Tall,
    };
    // 6.3 knob: TESSERA_PREVIEW_PRO=1 exposes the Pro-gated rows (Perfil +
    // Restaurar sessao) as Available, as a licensed session does.
    let pro = std::env::var("TESSERA_PREVIEW_PRO").as_deref() == Ok("1");
    let model = TrayMenuModel::new(
        true,
        selected,
        vec![
            LayoutId::Tall,
            LayoutId::Wide,
            LayoutId::Column,
            LayoutId::Maximized,
        ],
    )
    .with_layout_place(Some(TrayLayoutPlace::Workspace {
        index: 0,
        name: Some("Trabalho".into()),
    }))
    .with_toggle_shortcut(TrayShortcut::parse("<Control><Alt><Shift>t"))
    .with_window_sessions(
        if pro {
            tessera_ui::extension::FeatureGate::Available
        } else {
            tessera_ui::extension::FeatureGate::Unsupported
        },
        if pro { vec!["Sessao 1".into()] } else { vec![] },
    )
    .with_profiles(if pro {
        Some(TrayProfiles {
            names: vec!["Pessoal".into()],
            manual: None,
            locked: false,
        })
    } else {
        None
    });
    let ignore: TrayActionCallback = Arc::new(|_| {});
    let handle = tessera_ui_platform_freedesktop::sni_tray_provider(&DrawnValues::DEFAULT)
        .spawn(
            model.icon(),
            // The extension entries come from the fake extension, after the core ones.
            &tray_menu_with(&model, &[std::rc::Rc::new(FakeTrayEntry)]),
            &DrawnValues::DEFAULT,
            Arc::new(Localizer::with_locale(&lang)),
            ignore,
        )
        .expect("the tray item registers");
    while !std::path::Path::new(&done).exists() {
        std::thread::sleep(Duration::from_millis(100));
    }
    handle.shutdown().expect("the tray item leaves the bus");
}

#[cfg(not(target_os = "linux"))]
fn main() {}
