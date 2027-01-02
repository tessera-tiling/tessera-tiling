// SPDX-License-Identifier: GPL-3.0-or-later
//! The table of every capture state, by page.

use super::state_setups::*;
use super::*;

pub const STATES: &[State] = &[
    with(
        broken_configuration,
        on(
            "broken-configuration",
            SectionId::Application,
            Mode::Reject,
            &[],
        ),
    ),
    with(
        missing_integration,
        on(
            "areas-sem-integracao",
            SectionId::Session,
            Mode::Accept,
            &[],
        ),
    ),
    first("boas-vindas", first_start),
    first("boas-vindas-sem-integracao", first_start_missing),
    // Application (S3e, S5)
    with(
        |model| model.general.updates.answer = crate::preferences::VersionAnswer::Failed,
        on(
            "aplicativo-lista-de-versoes-nao-lida",
            SectionId::Application,
            Mode::Reject,
            &[],
        ),
    ),
    on(
        "aplicativo-salvo",
        SectionId::Application,
        Mode::Accept,
        &[Step::Flip(Text::Id("ui-label-autostart"), 0)],
    ),
    with(
        access_granted,
        on(
            "aplicativo-acesso-a-notificacoes-ligado",
            SectionId::Application,
            Mode::Reject,
            &[],
        ),
    ),
    with(
        own_accent,
        on(
            "aplicativo-cor-propria",
            SectionId::Application,
            Mode::Reject,
            &[],
        ),
    ),
    with(
        access_denied,
        on(
            "aplicativo-acesso-a-notificacoes-negado",
            SectionId::Application,
            Mode::Reject,
            &[],
        ),
    ),
    with(
        access_alerts_off,
        on(
            "aplicativo-acesso-a-notificacoes-alertas-desligados",
            SectionId::Application,
            Mode::Reject,
            &[],
        ),
    ),
    on(
        "aplicativo-aviso-com-contagem",
        SectionId::Application,
        Mode::Accept,
        &[Step::Flip(Text::Id("ui-label-enables-window-count-hud"), 0)],
    ),
    with(
        access_not_asked,
        only(
            SystemNotices::NotificationCenter,
            on(
                "aplicativo-avisos-pelas-notificacoes-do-sistema",
                SectionId::Application,
                Mode::Accept,
                &[press("ui-notification-style-system-macos")],
            ),
        ),
    ),
    with(
        fresh_config_duration,
        on(
            "aplicativo-config-nova-tempo-1200",
            SectionId::Application,
            Mode::Reject,
            &[],
        ),
    ),
    with(
        new_version_available,
        on(
            "aplicativo-nova-versao",
            SectionId::Application,
            Mode::Reject,
            &[],
        ),
    ),
    // Areas and windows (S3a, S5)
    on(
        "areas-uma-janela-selecionada",
        SectionId::Session,
        Mode::Reject,
        &[Step::Flip(SELECT, 0)],
    ),
    on(
        "areas-duas-janelas-selecionadas",
        SectionId::Session,
        Mode::Reject,
        &[Step::Flip(SELECT, 0), Step::Flip(SELECT, 1)],
    ),
    on(
        "areas-filtro-sem-resultado",
        SectionId::Session,
        Mode::Reject,
        &[Step::Type(Text::Id("ui-areas-search"), "zzz")],
    ),
    with(
        follow_moves,
        on(
            "areas-janela-movida-com-desfazer",
            SectionId::Session,
            Mode::Accept,
            &[Step::Choose(
                Text::Named("ui-areas-move-to-for", &["app"]),
                0,
            )],
        ),
    ),
    on(
        "areas-barra-com-aviso",
        SectionId::Session,
        Mode::Accept,
        &[
            Step::Flip(SELECT, 1),
            Step::Choose(Text::Named("ui-areas-move-to-for", &["app"]), 0),
        ],
    ),
    on(
        "areas-segundo-monitor",
        SectionId::Session,
        Mode::Reject,
        &[Step::Press(
            Text::Named("ui-areas-filter-for", &["name"]),
            1,
        )],
    ),
    on(
        "busca-com-resultados",
        SectionId::Session,
        Mode::Reject,
        &[Step::Type(Text::Id("ui-nav-search-placeholder"), "layout")],
    ),
    on(
        "busca-sem-resultado",
        SectionId::Session,
        Mode::Reject,
        &[Step::Type(Text::Id("ui-nav-search-placeholder"), "zzz")],
    ),
    with(
        broken_configuration,
        on(
            "areas-erro-na-configuracao",
            SectionId::Session,
            Mode::Reject,
            &[],
        ),
    ),
    with(
        contact_lost,
        on(
            "areas-contato-perdido",
            SectionId::Session,
            Mode::Reject,
            &[],
        ),
    ),
    with(
        organization_off,
        on(
            "areas-organizacao-desativada",
            SectionId::Session,
            Mode::Reject,
            &[],
        ),
    ),
    with(
        integration_outdated,
        on(
            "areas-integracao-antiga",
            SectionId::Session,
            Mode::Reject,
            &[],
        ),
    ),
    with(
        integration_disabled,
        on(
            "areas-integracao-desligada",
            SectionId::Session,
            Mode::Reject,
            &[],
        ),
    ),
    with(
        missing_integration,
        on(
            "areas-instalar-integracao",
            SectionId::Session,
            Mode::Reject,
            &[press("ui-integration-action-install"), Step::Wait(1000)],
        ),
    ),
    // Layouts (S3b, S4)
    with(
        capacity_limits,
        on(
            "layouts-dobras-abertas",
            SectionId::Layouts,
            Mode::Reject,
            // The three behavior groups stand open on every page: nothing to press.
            &[],
        ),
    ),
    on(
        "layouts-um-layout-por-monitor",
        SectionId::Layouts,
        Mode::Accept,
        &[Step::Flip(Text::Id("ui-label-independent-per-output"), 0)],
    ),
    on(
        "layouts-previa-de-outro-layout",
        SectionId::Layouts,
        Mode::Accept,
        &[Step::Press(
            Text::Named("ui-layouts-row-label", &["position", "name"]),
            1,
        )],
    ),
    sheet(
        "ui-layouts-add-title",
        on(
            "layouts-adicionar-ao-ciclo",
            SectionId::Layouts,
            Mode::Accept,
            &[press("ui-layouts-add-layout"), Step::Wait(1000)],
        ),
    ),
    with(
        layouts_full,
        on(
            "layouts-nao-cabe-mais-uma",
            SectionId::Layouts,
            Mode::Reject,
            &[],
        ),
    ),
    // Rules (S3c, S4, S5)
    with(
        no_rules,
        on("regras-nenhuma", SectionId::Rules, Mode::Reject, &[]),
    ),
    sheet(
        "ui-rules-dialog-new",
        on(
            "regras-editor-com-erro",
            SectionId::Rules,
            Mode::Reject,
            &[
                press("ui-rules-new"),
                Step::Wait(1000),
                press("ui-rule-editor-save"),
                Step::Wait(500),
            ],
        ),
    ),
    on(
        "regras-testar-com-uma-janela",
        SectionId::Rules,
        Mode::Reject,
        &[Step::Choose(
            Text::Lit("Firefox — Documentação do projeto"),
            6,
        )],
    ),
    on(
        "regras-padrao-deixar-flutuantes",
        SectionId::Rules,
        Mode::Accept,
        &[press("ui-rules-mode-float-unlisted")],
    ),
    on(
        "regras-removida-com-desfazer",
        SectionId::Rules,
        Mode::Accept,
        &[Step::Press(Text::Named("ui-rules-remove-for", &["app"]), 0)],
    ),
    on(
        "regras-restaurada-foco",
        SectionId::Rules,
        Mode::Accept,
        &[
            Step::Press(Text::Named("ui-rules-remove-for", &["app"]), 0),
            Step::Wait(700),
            press("ui-rules-undo"),
        ],
    ),
    sheet(
        "ui-rules-dialog-new",
        on(
            "regras-editor-escolher-janela-com-clique",
            SectionId::Rules,
            Mode::Reject,
            &[
                press("ui-rules-new"),
                Step::Wait(1000),
                press("ui-button-pick-by-click"),
                Step::Wait(1000),
            ],
        ),
    ),
    sheet(
        "ui-rules-dialog-new",
        on(
            "regras-editor-regra-nova",
            SectionId::Rules,
            Mode::Reject,
            &[press("ui-rules-new"), Step::Wait(1000)],
        ),
    ),
    sheet(
        "ui-rules-edit",
        on(
            "regras-editor-editar-regra",
            SectionId::Rules,
            Mode::Reject,
            &[
                Step::Press(Text::Named("ui-rules-edit-for", &["app"]), 0),
                Step::Wait(1000),
            ],
        ),
    ),
    // The editor of the rule written by hand shows its expression and offers the effect only.
    sheet(
        "ui-rules-edit",
        on(
            "regras-editor-regra-escrita-a-mao",
            SectionId::Rules,
            Mode::Reject,
            &[
                Step::Press(Text::Named("ui-rules-edit-for", &["app"]), 1),
                Step::Wait(1000),
            ],
        ),
    ),
    // Spacing (S3e, S5, S6)
    on(
        "aparencia-ajustar-cada-lado",
        SectionId::Spacing,
        Mode::Accept,
        &[
            Step::Flip(Text::Id("ui-label-padding-sides"), 0),
            Step::Type(Text::Id("ui-label-padding-top"), "12"),
        ],
    ),
    on(
        "aparencia-sem-margens",
        SectionId::Spacing,
        Mode::Accept,
        &[Step::Flip(Text::Id("ui-label-window-margins"), 0)],
    ),
    on(
        "aparencia-falha-ao-salvar",
        SectionId::Spacing,
        Mode::NotSaved,
        &[Step::Flip(Text::Id("ui-label-smart-window-margins"), 0)],
    ),
    with(
        own_margins,
        on(
            "aparencia-fora-do-padrao",
            SectionId::Spacing,
            Mode::Reject,
            &[],
        ),
    ),
    with(
        own_margins,
        sheet(
            "ui-restore-page",
            on(
                "aparencia-restaurar-pagina",
                SectionId::Spacing,
                Mode::Reject,
                &[Step::Wait(700), press("ui-restore-page"), Step::Wait(1000)],
            ),
        ),
    ),
    // Shortcuts (S3d)
    on(
        "atalhos-todos",
        SectionId::Shortcuts,
        Mode::Reject,
        &[chip("ui-shortcuts-filter-all")],
    ),
    on(
        "atalhos-grupo-layouts",
        SectionId::Shortcuts,
        Mode::Reject,
        &[chip("ui-shortcuts-group-layouts")],
    ),
    on(
        "atalhos-grupo-monitores",
        SectionId::Shortcuts,
        Mode::Reject,
        &[chip("ui-shortcuts-group-monitors")],
    ),
    on(
        "atalhos-grupo-janelas",
        SectionId::Shortcuts,
        Mode::Reject,
        &[chip("ui-shortcuts-group-windows")],
    ),
    on(
        "atalhos-grupo-sessao",
        SectionId::Shortcuts,
        Mode::Reject,
        &[chip("ui-shortcuts-group-session")],
    ),
    // Keep one collision in the capture so the Conflicts tab and About warning have content.
    with(
        shortcut_conflict,
        on(
            "atalhos-conflitos",
            SectionId::Shortcuts,
            Mode::Reject,
            &[chip("ui-shortcuts-group-conflicts")],
        ),
    ),
    with(
        shortcut_conflict,
        on(
            "atalhos-em-conflito",
            SectionId::Shortcuts,
            Mode::Reject,
            &[],
        ),
    ),
    on(
        "atalhos-combinacoes-base-abertas",
        SectionId::Shortcuts,
        Mode::Reject,
        &[press("ui-shortcuts-bases-title")],
    ),
    on(
        "atalhos-filtro-sem-resultado",
        SectionId::Shortcuts,
        Mode::Reject,
        &[
            Step::Wait(700),
            Step::Type(Text::Id("ui-shortcuts-filter"), "zzz"),
        ],
    ),
    on(
        "atalhos-gravando",
        SectionId::Shortcuts,
        Mode::Reject,
        &[Step::Press(
            Text::Named("ui-shortcut-change-for", &["action"]),
            0,
        )],
    ),
    with(
        own_shortcuts,
        sheet(
            "ui-restore-page",
            on(
                "atalhos-restaurar-pagina-confirmar",
                SectionId::Shortcuts,
                Mode::Reject,
                &[Step::Wait(700), press("ui-restore-page"), Step::Wait(1000)],
            ),
        ),
    ),
    // About (S3f, S4)
    with(
        |model| {
            model.general.updates.checked = true;
            model.general.updates.available = Some("1.1".into());
        },
        on("sobre-versao-nova", SectionId::About, Mode::Reject, &[]),
    ),
    on(
        "sobre-dobras-abertas",
        SectionId::About,
        Mode::Reject,
        &[
            press("ui-section-debug-details"),
            press("ui-section-debug-recovery"),
            press("ui-section-debug-advanced"),
            press("ui-label-about-license"),
        ],
    ),
    sheet(
        "ui-reset-layouts-confirm-title",
        on(
            "sobre-restaurar-layouts-confirmar",
            SectionId::About,
            Mode::Reject,
            &[
                press("ui-section-debug-recovery"),
                Step::Wait(700),
                press("ui-button-reset-layouts"),
                Step::Wait(1000),
            ],
        ),
    ),
    // The states the captures of the page need: the folds open with the report wording the
    // tiling off, the copy made, and the diagnostics refreshed with the ring of the keyboard
    // focus still on its button.
    with(
        organization_off,
        on(
            "sobre-organizacao-desativada",
            SectionId::About,
            Mode::Reject,
            &[
                press("ui-section-debug-details"),
                press("ui-section-debug-recovery"),
                press("ui-section-debug-advanced"),
                press("ui-label-about-license"),
            ],
        ),
    ),
    on(
        "sobre-copiado",
        SectionId::About,
        Mode::Reject,
        &[keyboard("ui-button-about-copy")],
    ),
    on(
        "sobre-diagnostico-atualizado",
        SectionId::About,
        Mode::Reject,
        &[keyboard("ui-debug-refresh")],
    ),
    with(
        broken_configuration,
        on(
            "sobre-erro-na-configuracao",
            SectionId::About,
            Mode::Reject,
            &[],
        ),
    ),
    with(
        about_problems,
        on("sobre-problemas", SectionId::About, Mode::Reject, &[]),
    ),
    with(
        about_sizes_unsaved,
        on(
            "sobre-tamanhos-nao-guardados",
            SectionId::About,
            Mode::Reject,
            &[],
        ),
    ),
    IGNORED_ADJUSTMENTS,
    REMOVE_INTEGRATION,
];
