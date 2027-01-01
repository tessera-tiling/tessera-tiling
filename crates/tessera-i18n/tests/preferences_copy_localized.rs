// SPDX-License-Identifier: GPL-3.0-or-later
//! Preferences labels and actual rule values in each shipped locale.

use rstest::rstest;
use tessera_i18n::{FluentArgs, Localizer};

#[rstest]
#[case::english("en", "Report", "Pin to all workspaces")]
#[case::german("de", "Bericht", "Auf allen Arbeitsflächen anheften")]
#[case::spanish("es", "Informe", "Fijar en todos los espacios de trabajo")]
#[case::french("fr", "Rapport", "Épingler sur tous les espaces de travail")]
#[case::italian("it", "Resoconto", "Fissa su tutti gli spazi di lavoro")]
#[case::japanese("ja", "レポート", "すべてのワークスペースに固定")]
#[case::korean("ko", "보고서", "모든 작업 공간에 고정")]
#[case::portuguese("pt-BR", "Relatório", "Fixar em todas as áreas")]
#[case::russian("ru", "Отчёт", "Закрепить на всех рабочих пространствах")]
#[case::chinese("zh-CN", "报告", "固定到所有工作区")]
fn the_report_and_pinning_labels_use_the_right_terms(
    #[case] locale: &str,
    #[case] report: &str,
    #[case] pinning: &str,
) {
    let localizer = Localizer::with_locale(locale);
    assert_eq!(localizer.text("ui-section-debug-details"), report);
    assert_eq!(localizer.text("ui-rule-editor-effect-sticky"), pinning);
    let mut args = FluentArgs::new();
    args.set("position", 42);
    args.set("rule", "Chat");
    let rule = localizer.text_with("ui-rules-cause-area-rule", &args);
    assert!(
        rule.contains("42") && rule.contains("Chat"),
        "{locale}: {rule}"
    );
}
