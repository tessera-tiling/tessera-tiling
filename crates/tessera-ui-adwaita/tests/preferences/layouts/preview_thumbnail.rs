// SPDX-License-Identifier: GPL-3.0-or-later
//! The area thumbnail and the spacing preview, drawn by the real preferences window.
//!
//! Needs a display: the `x11` live session runs `cargo test -p tessera-ui-adwaita --test layout_preview_thumbnail`.
//! With `TESSERA_CAPTURE_DIR` set, each page is saved as `<look>-<theme>-<page>.png`.

use crate::support;

use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use gtk4::glib;
use gtk4::prelude::*;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::preferences::{
    OpenWindowRow, OpenWindows, PreferenceTab, PreferencesModel, WindowPlacement,
    WorkspaceLayoutRow,
};
use tessera_ui_gtk_toolkit::preferences::GtkLook;
use tessera_ui_gtk_toolkit::{PreferencesServices, present_preferences_with_services};

use crate::support::{section_stack, settle, settle_for, wait_until};

pub(crate) fn placed(
    app: &str,
    title: &str,
    window: u64,
    area: u32,
    floating: bool,
) -> OpenWindowRow {
    OpenWindowRow {
        identity: Default::default(),
        app_name: None,
        size: None,
        app: app.to_owned(),
        instance: app.to_lowercase(),
        title: Some(title.to_owned()),
        placement: Some(WindowPlacement {
            output: None,
            state: if floating {
                tessera_ui::preferences::PlacementState::Floating
            } else {
                tessera_ui::preferences::PlacementState::Tiled
            },
            ..WindowPlacement::new(tessera_core::layout::WindowId::new(window), area)
        }),
        workspace: Some(area),
    }
}

/// A sample session: Work holds three arranged windows and a floating one,
/// Development two, Personal one.
pub(crate) fn model() -> PreferencesModel {
    let mut model = PreferencesModel::from_config(
        tessera_settings::Settings::default(),
        &Localizer::with_locale("pt-BR"),
    );
    model.active_tab = PreferenceTab::Session;
    model.outputs = vec!["DP-2".to_owned()];
    model.workspace_layout_rows = [
        ("Trabalho", LayoutId::Tall),
        ("Desenvolvimento", LayoutId::Wide),
        ("Pessoal", LayoutId::Column),
    ]
    .into_iter()
    .zip(0..)
    .map(|((name, layout), workspace)| WorkspaceLayoutRow {
        workspace,
        name: name.to_owned(),
        layout,
    })
    .collect();
    model.layouts.active_cycle = vec![
        LayoutId::Tall,
        LayoutId::Wide,
        LayoutId::Column,
        LayoutId::Maximized,
    ];
    model.selected_layout = LayoutId::Tall;
    // Appearance settings: margins on at 10 px, 12 px at each screen edge, and
    // the desktop panel left alone.
    model.general.window_margins = true;
    model.general.window_margin_size = 10;
    model.general.screen_padding = tessera_ui::preferences::Margins {
        top: 12,
        right: 12,
        bottom: 12,
        left: 12,
    };
    model.general.ignore_menu_bar = false;
    model
}

pub(crate) fn windows() -> OpenWindows {
    OpenWindows::Listed(vec![
        placed("Firefox", "Documentação do projeto", 1, 0, false),
        placed("Terminal", "tessera — desenvolvimento", 2, 0, false),
        placed("Editor", "Preferências — desenho", 3, 0, false),
        placed("Calculadora", "Calculadora", 4, 0, true),
        placed("Editor", "Código", 5, 1, false),
        placed("Arquivos", "Home", 6, 1, false),
        placed("Firefox", "Notícias", 7, 2, false),
    ])
}

/// The window as the renderer paints it.
pub(crate) fn save(window: &gtk4::ApplicationWindow, file: &str) {
    let Some(dir) = std::env::var_os("TESSERA_CAPTURE_DIR").map(PathBuf::from) else {
        return;
    };
    // The pictures take a frame after the page is shown for their height to follow the width.
    settle_for(60, Duration::from_millis(20));
    let (width, height) = (window.width(), window.height());
    let snapshot = gtk4::Snapshot::new();
    gtk4::WidgetPaintable::new(Some(window)).snapshot(
        &snapshot,
        f64::from(width),
        f64::from(height),
    );
    let node = snapshot.to_node().expect("the window drew a render node");
    let texture = window
        .native()
        .and_then(|native| native.renderer())
        .expect("the window has a renderer")
        .render_texture(&node, None);
    std::fs::create_dir_all(&dir).expect("the capture directory is created");
    texture
        .save_to_png(dir.join(file))
        .expect("the capture is saved");
}

/// Forces the dark scheme on the libadwaita style manager or on the plain GTK settings.
pub(crate) fn set_dark(look: &str, dark: bool) {
    if look == "adwaita" {
        let adw =
            tessera_ui_linux_test_support::adwaita::widget_suite_look().expect("libadwaita look");
        let manager = adw.adw().style_manager().expect("a style manager");
        let value = manager.property_value("color-scheme");
        let class = glib::EnumClass::with_type(value.type_()).expect("an enum");
        let nick = if dark { "force-dark" } else { "force-light" };
        manager.set_property_from_value(
            "color-scheme",
            &class.value_by_nick(nick).expect("nick").to_value(&class),
        );
    } else if let Some(settings) = gtk4::Settings::default() {
        settings.set_gtk_application_prefer_dark_theme(dark);
    }
    settle_for(20, Duration::from_millis(20));
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_thumbnail_and_the_previews_are_drawn_in_both_themes() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        // Animations off: the picture shows the finished arrangement at once.
        gtk4::Settings::default()
            .expect("GTK settings")
            .set_gtk_enable_animations(false);
        let mut serial = 0;
        for (look_name, look) in support::looks() {
            let look: Rc<dyn GtkLook> = look;
            for (theme, dark) in [("claro", false), ("escuro", true)] {
                set_dark(look_name, dark);
                serial += 1;
                let app = support::application(format!(
                    "app.tesseratiling.test.layout_preview_thumbnail.{look_name}{serial}"
                ));
                let window = present_preferences_with_services(
                    &app,
                    look.as_ref(),
                    &PreferencesServices::new(Rc::new(model), Rc::new(|_| Ok(())))
                        .with_open_windows(Rc::new(windows)),
                );
                window.present();
                let stack = section_stack(window.upcast_ref());
                for (name, file) in [
                    ("session", "01-areas-e-janelas"),
                    ("layouts", "02-layouts"),
                    ("spacing", "04-aparencia"),
                ] {
                    stack.set_visible_child_name(name);
                    assert!(wait_until(|| window.is_active() && stack.is_mapped()));
                    settle();
                    save(&window, &format!("{look_name}-{theme}-{file}.png"));
                }
                window.destroy();
            }
        }
    });
}
