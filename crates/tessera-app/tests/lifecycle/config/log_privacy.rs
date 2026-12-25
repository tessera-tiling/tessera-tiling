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

    let (_, mut patterns) = load(&format!(
        "layouts: [tall, {MARK}]\nfloating:\n  - id: app\n    window-titles: [\"{MARK}*\", \"{MARK}(\"]\n\
         tessera-workspace-layouts:\n  \"0\": {MARK}\n\
         workspace-assignments: {MARK}\n"
    ))
    .unwrap_or_else(|_| panic!("the file must load with diagnostics"));
    let (_, got_patterns) = load(&format!(
        "tessera-workspace-layouts:\n  \"0\":\n    layout: tall\n    main-pane-ratio: {MARK}\n"
    ))
    .unwrap_or_else(|_| panic!("the file must load with a ratio diagnostic"));
    assert_eq!(
        got_patterns.len(),
        1,
        "expected 1 ratio diagnostic before redaction"
    );
    assert!(
        got_patterns[0]
            .args
            .iter()
            .any(|(name, value)| *name == "got" && value.contains(MARK)),
        "expected the raw ratio diagnostic to carry the marker in its got arg"
    );
    patterns.extend(got_patterns);
    assert_eq!(
        patterns
            .iter()
            .filter(|found| { found.detail.contains(MARK) || found.text(&words).contains(MARK) })
            .count(),
        6,
        "expected 6 diagnostics carrying the marker before redaction"
    );
    assert!(
        patterns.iter().any(|found| {
            found.code == "error-config-layout-unknown"
                && found
                    .args
                    .iter()
                    .any(|(name, value)| *name == "layout" && value.contains(MARK))
        }),
        "expected the raw workspace layout diagnostic to carry the marker in its layout arg"
    );
    let not_a_list = load(&format!("floating: \"{MARK}\"\n"))
        .err()
        .expect("a text is no list");
    std::fs::remove_file(&file).expect("the file goes");
    let missing = tessera_config::load_config(&file)
        .err()
        .expect("the file is away");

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

    assert!(!log.contains(MARK), "the log leaked the private marker");
    for place in [
        "window-titles[0]",
        "window-titles[1]",
        "layouts",
        "tessera-workspace-layouts",
        "workspace-assignments",
        "error-config-layout-unknown",
        "error-config-layout-ratio",
    ] {
        assert!(
            log.contains(place),
            "the log omitted the expected marker {place}"
        );
    }
    let lines = patterns.len() + 2 * 3 + 3;
    assert_eq!(
        log.lines().count(),
        lines,
        "the log line count changed (got {}, expected {lines})",
        log.lines().count()
    );
}

#[test]
fn private_log_redacts_escaped_quoted_values_and_keeps_cause() {
    let inner_escaped = format!(r#"invalid type: string "{MARK} \"inner\"", expected a map"#);
    let even_escaped = format!(r#"invalid type: string "{MARK}\\", expected a map"#);
    let odd_escaped = format!(r#"invalid type: string "{MARK}\\\"tail", expected a map"#);
    let log = kept_log(|| {
        tracing::warn!(error = ?inner_escaped, "nested");
        tracing::warn!(
            r#"C:\Users\Ana\b.js: invalid type: string "{} \"inner\"", expected a map"#,
            MARK
        );
        tracing::warn!(r#"invalid type: string "{}\\", expected a map"#, MARK);
        tracing::warn!(r#"invalid type: string "{}\\\"tail", expected a map"#, MARK);
        tracing::warn!(error = ?even_escaped, "even");
        tracing::warn!(error = ?odd_escaped, "odd");
    });

    assert!(!log.contains(MARK), "private log leaked the marker");
    assert!(
        !log.contains("inner"),
        "private log leaked an escaped quoted word"
    );
    assert!(
        !log.contains("tail"),
        "private log closed early after odd backslashes"
    );
    assert!(
        !log.contains(r"Users\Ana"),
        "private log leaked a Windows path"
    );
    assert_eq!(
        log.lines()
            .filter(|line| line.contains("expected a map"))
            .count(),
        6,
        "private log dropped a diagnostic cause"
    );
    assert_eq!(
        log.lines().count(),
        6,
        "private log line count changed (got {}, expected 6)",
        log.lines().count()
    );
}
