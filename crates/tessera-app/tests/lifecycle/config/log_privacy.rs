// SPDX-License-Identifier: GPL-3.0-or-later
//! A person sends the log with a report: no line of it holds a window title, a title pattern of a
//! rule, or the name of a file or a folder.

use tessera_app::runtime::hud_controller::{report, report_diagnostic};
use tessera_app::{AppError, PrivateLog, path_for_log};
use tessera_core::observed::WindowTitle;
use tessera_i18n::Localizer;

use crate::config::common::*;

/// Stands in each private text; no message of Tessera has it.
const MARK: &str = "Marked";

/// What the log of a run that keeps its lines holds.
fn kept_log(run: impl FnOnce()) -> String {
    let log = LogCapture::default();
    let sink = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_ansi(false)
        .with_writer(move || PrivateLog(sink.clone()))
        .finish();
    tracing::subscriber::with_default(subscriber, run);
    log.text()
}

#[test]
fn no_line_of_the_log_holds_a_title_a_pattern_or_a_name_of_the_person() {
    let words = Localizer::with_locale("en");
    let dir = tempfile::tempdir().expect("a folder");
    let folder = dir.path().join(format!("{MARK} folder"));
    std::fs::create_dir(&folder).expect("a folder of the person");
    let file = folder.join(format!("{MARK} file.yaml"));
    let load = |text: &str| {
        std::fs::write(&file, text).expect("the file is written");
        tessera_config::load_config(&file)
    };

    let (_, patterns) = load(&format!(
        "layouts: [tall, {MARK}]\nfloating:\n  - id: app\n    window-titles: [\"{MARK}*\", \"{MARK}(\"]\n\
         tessera-workspace-layouts:\n  \"0\":\n    layout: {MARK}\n\
         workspace-assignments: {MARK}\n"
    ))
    .expect("the file loads with diagnostics");
    assert_eq!(
        patterns
            .iter()
            .filter(|found| { found.detail.contains(MARK) || found.text(&words).contains(MARK) })
            .count(),
        5,
        "Preferences and the command line read the text here: {patterns:?}"
    );
    let not_a_list = load(&format!("floating: \"{MARK}\"\n")).expect_err("a text is no list");
    std::fs::remove_file(&file).expect("the file goes");
    let missing = tessera_config::load_config(&file).expect_err("the file is away");

    let log = kept_log(|| {
        for found in &patterns {
            report_diagnostic(&words, found);
        }
        for error in [&not_a_list, &missing] {
            report(&words, &AppError::config_error(error));
            tracing::warn!(%error, "shown");
            tracing::warn!(?error, "whole");
        }
        tracing::warn!(path = %path_for_log(&file), error = "denied", "named");
        tracing::debug!(title = ?WindowTitle::new(MARK), "a window");
        tracing::warn!(command = %format!("select-custom-{MARK}"), "a key in use");
    });

    assert!(!log.contains(MARK), "{log}");
    for place in [
        "window-titles[0]",
        "window-titles[1]",
        "layouts",
        "tessera-workspace-layouts",
    ] {
        assert!(log.contains(place), "the log names {place}: {log}");
    }
    let lines = patterns.len() + 2 * 3 + 3;
    assert_eq!(log.lines().count(), lines, "no line is left out: {log}");
}
