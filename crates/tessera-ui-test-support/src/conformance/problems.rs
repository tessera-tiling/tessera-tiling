// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared scenes for the recovery buttons and the file diagnostics sheet.
use std::rc::Rc;
use tessera_ui::{
    preferences::{
        AboutState, FileWarning, PreferencesModel, ShortcutAction, ShortcutCollisionRow,
        pages::{about, dialogs},
        problems::present_problems,
    },
    toolkit::component::{NodeKind, Tree, TreeNode},
};

/// The production notice for a representative file with ignored settings.
pub fn ignored_settings_notice(localizer: &tessera_i18n::Localizer) -> tessera_ui::hud::HudNotice {
    use tessera_ui::preferences::problems::{self, Problem};
    let mut model = PreferencesModel::new(localizer);
    model.debug.file_warnings = ["1  not-a-setting", "3  padding", "layouts"]
        .map(|row| FileWarning {
            row: row.to_owned(),
            ..Default::default()
        })
        .into();
    problems::notice(
        &model,
        &[Problem::Settings],
        true,
        false,
        false,
        true,
        localizer,
    )
}

/// A fixed-text notice card matching the prototype notice kinds, without touching the desktop.
#[cfg(target_os = "linux")]
pub fn preview_notice(
    kind: &str,
    localizer: &tessera_i18n::Localizer,
) -> Option<tessera_ui::hud::HudNotice> {
    use tessera_core::layout::LayoutId;
    use tessera_ui::hud::{HudMessage, HudNotice};
    use tessera_ui::preferences::problems::{self, Problem};
    let notice = match kind {
        "ignored-settings" => ignored_settings_notice(localizer),
        "layout" => HudNotice::layout_card(LayoutId::Tall, None, None, localizer),
        "layout-count" => HudNotice::layout_card(LayoutId::Tall, None, Some(3), localizer),
        "tres-problemas-ao-iniciar" => {
            let mut model = PreferencesModel::new(localizer);
            model.debug.file_warnings = ["1  not-a-setting"]
                .map(|row| FileWarning {
                    row: row.to_owned(),
                    ..Default::default()
                })
                .into();
            model.debug.last_write_failure = Some("disk full".to_owned());
            model.debug.first_arrangement_failure = Some("timeout".to_owned());
            problems::notice(
                &model,
                &[Problem::Settings, Problem::Save, Problem::Arrangement],
                true,
                false,
                false,
                true,
                localizer,
            )
        }
        "tamanhos-nao-guardados" => {
            let mut model = PreferencesModel::new(localizer);
            model.debug.last_write_failure = Some("disk full".to_owned());
            model.debug.window_sizes_unsaved = true;
            problems::notice(
                &model,
                &[Problem::Save],
                false,
                false,
                false,
                true,
                localizer,
            )
        }
        "erro-na-configuracao" => {
            HudNotice::stopped(&localizer.text(tessera_i18n::ids::ERROR_CONFIG_PAUSED))
        }
        "contato-perdido" => {
            HudNotice::stopped(&localizer.text(tessera_i18n::ids::ERROR_WINDOW_STOPPED))
        }
        "versao-1-1" => HudNotice::new(
            HudMessage::NewVersion {
                version: "1.1",
                running: "1.0.0",
            },
            localizer,
        ),
        "janelas-devolvidas" => HudNotice::told(
            tessera_ui::toolkit::component::Level::Info,
            localizer.text("hud-windows-restored"),
        ),
        _ => return None,
    };
    Some(notice)
}

pub fn problem_trees() -> [Tree; 2] {
    let l = Rc::new(tessera_i18n::Localizer::with_locale("en"));
    let mut model = PreferencesModel::new(&l);
    model.debug.file_warnings = ["1  not-a-setting", "3  padding", "layouts"]
        .map(|row| FileWarning {
            row: row.to_owned(),
            ..Default::default()
        })
        .into();
    model.debug.first_arrangement_failure = Some("timeout".to_owned());
    model.debug.last_write_failure = Some("disk full".to_owned());
    model.debug.window_sizes_unsaved = true;
    model.debug.log_folder = Some("logs".to_owned());
    model.shortcuts.collisions = vec![ShortcutCollisionRow {
        command: ShortcutAction::ALL[0].action_id().to_owned(),
        accelerator: "<Alt>space".to_owned(),
        owner: "the desktop".to_owned(),
    }];
    assert_eq!(present_problems(&model).len(), 4);
    let window = dialogs::window_id();
    let content = window.child("content");
    let page = about::page(&content, &AboutState::new(model.clone(), l), &model);
    let sheet = dialogs::file_warnings(&window, &model.debug.file_warning_rows());
    [
        Tree::new(
            TreeNode::new(window.clone(), NodeKind::Window)
                .with_child(TreeNode::new(content, NodeKind::Page).with_child(page)),
        )
        .unwrap(),
        Tree::new(TreeNode::new(window, NodeKind::Window).with_child(sheet)).unwrap(),
    ]
}
