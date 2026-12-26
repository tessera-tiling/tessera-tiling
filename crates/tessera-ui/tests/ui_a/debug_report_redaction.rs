// SPDX-License-Identifier: GPL-3.0-or-later
//! Privacy contract of the copyable debug report.
//!
//! The report is pasted into public bug trackers, so window titles and
//! absolute paths must never leave the machine. The runtime facts are typed,
//! so there is no free-form line a producer could put them in.

use tessera_core::WorkspaceId;
use tessera_core::conciliation::{Divergence, DivergenceKind, SettleOutcome, SettleStatus};
use tessera_core::geometry::Rect;
use tessera_core::layout::{LayoutId, WindowId};
use tessera_i18n::Localizer;
use tessera_ui::preferences::{DebugRuntimeFacts, DiagnosticRow, DiagnosticSummary, DivergenceRow};
use tessera_ui::{ArrangementChoice, PreferencesModel, ScopeChoice, debug_summary};

const SECRETS: [&str; 3] = ["/home/alice/private", "Secret document", "alice"];

fn model(localizer: &Localizer) -> PreferencesModel {
    PreferencesModel::new(localizer)
}

#[test]
fn test_runtime_facts_drop_titles_and_absolute_paths() {
    let localizer = Localizer::with_locale("en");
    let facts = DebugRuntimeFacts::new(
        Some("/home/alice/private"),
        Some("Secret document"),
        Some("/home/alice/private/Secret document"),
    )
    .with_host_fact("gtk", "4.18.0");

    let report = debug_summary(&model(&localizer), &localizer, &facts);

    for secret in SECRETS {
        assert!(!report.contains(secret), "{secret:?} leaked in:\n{report}");
    }
    assert!(report.contains("- gtk: 4.18.0"), "{report}");
}

#[test]
fn test_host_facts_keep_tokens_and_drop_paths() {
    let localizer = Localizer::with_locale("en");
    let facts = DebugRuntimeFacts::default()
        .with_host_fact("macos", "15.1.0")
        .with_host_fact("signing", "adhoc")
        .with_host_fact("bundle", "/Users/alice/Applications/Tessera.app");

    let report = debug_summary(&model(&localizer), &localizer, &facts);

    assert!(report.contains("- macos: 15.1.0"), "{report}");
    assert!(report.contains("- signing: adhoc"), "{report}");
    assert!(
        !report.contains("alice") && !report.contains("bundle:"),
        "{report}"
    );
}

#[test]
fn test_diagnostic_snapshot_is_rendered_from_typed_fields() {
    let localizer = Localizer::with_locale("en");
    let mut model = model(&localizer);
    model.debug.diagnostic_summary = Some(DiagnosticSummary {
        layout: LayoutId::Wide,
        main_pane_count: 2,
        main_pane_ratio: 0.6,
        outputs: vec!["HDMI-1".into()],
        window_count: 3,
        managed_window_count: 3,
        ..tessera_ui_test_support::adapters::quiet_summary()
    });

    let report = debug_summary(&model, &localizer, &DebugRuntimeFacts::default());

    assert!(
        report.contains(
            "layout=wide; scope=all-outputs; arrangement=shared; main-pane-count=2; \
             main-pane-ratio=0.600; outputs=HDMI-1; windows=3; tiling-enabled=true"
        ),
        "{report}"
    );
}

#[test]
fn test_output_names_are_redacted_at_emission() {
    let localizer = Localizer::with_locale("en");
    let mut model = model(&localizer);
    model.debug.diagnostic_summary = Some(DiagnosticSummary {
        scope: ScopeChoice::Output("/home/alice/private/tessera.yaml".into()),
        arrangement: ArrangementChoice::IndependentPerOutput,
        outputs: vec!["/home/alice/private/eDP-1".into()],
        window_count: 3,
        managed_window_count: 3,
        tiling_enabled: false,
        ..tessera_ui_test_support::adapters::quiet_summary()
    });

    let report = debug_summary(&model, &localizer, &DebugRuntimeFacts::default());

    assert!(!report.contains("/home/alice"), "{report}");
    assert!(report.contains("windows=3"), "{report}");
    assert!(report.contains("tiling-enabled=false"), "{report}");
}

fn summary_with_outputs(outputs: Vec<String>) -> DiagnosticSummary {
    DiagnosticSummary {
        outputs,
        ..tessera_ui_test_support::adapters::quiet_summary()
    }
}

/// An output name is backend text: like every other free-text value it is
/// percent-encoded, so it cannot add a field or end one.
#[test]
fn output_names_are_percent_encoded_like_every_free_text_value() {
    let localizer = Localizer::with_locale("en");
    let mut model = model(&localizer);
    model.debug.diagnostic_summary = Some(summary_with_outputs(vec![
        "DP-1".into(),
        "evil; windows=999".into(),
    ]));

    let report = debug_summary(&model, &localizer, &DebugRuntimeFacts::default());

    assert!(
        report.contains("outputs=DP-1,evil%3B%20windows%3D999; windows=1;"),
        "{report}"
    );
}

/// Every spelling of a path or file URI a value can arrive in: the user name
/// (`alice-secret`) must never reach the report, wherever the value ends up.
const PATH_FORMS: [&str; 28] = [
    "~/alice-secret/eDP-1",
    "file:///home/alice-secret/eDP-2",
    "FILE:///home/alice-secret/eDP-3",
    "file:/home/alice-secret/eDP-4",
    "File:/home/alice-secret/eDP-5",
    "file://host/home/alice-secret/eDP-6",
    "cfg:/home/alice-secret/eDP-7",
    "cfg:~/alice-secret/eDP-8",
    "path=cfg:/home/alice-secret/eDP-9",
    "file%3A%2F%2F%2Fhome%2Falice-secret%2Fx",
    "FILE%3a%2f%2fhome%2falice-secret%2fx",
    "file%3A%2Fhome%2Falice-secret%2Fx",
    "%2Fhome%2Falice-secret%2Fx",
    "file%253A%252F%252F%252Fhome%252Falice-secret",
    "C:\\Users\\alice-secret\\x",
    "c:/Users/alice-secret/x",
    "cfg:C:\\Users\\alice-secret\\x",
    "\\\\server\\share\\alice-secret",
    "\\Users\\alice-secret\\x",
    "%USERPROFILE%\\alice-secret\\x",
    "%LOCALAPPDATA%/alice-secret/x",
    "output file:/home/alice-secret/x",
    "%DEVENVDIR%\\alice-secret\\x",
    "%CDROOT%/alice-secret/x",
    "%abcd%\\alice-secret\\x",
    "\\\\?\\C:\\Users\\alice-secret\\x",
    "\\\\.\\C:\\Users\\alice-secret\\x",
    "\\\\.\\DISPLAY1\\alice-secret",
];

/// Home-relative paths, `file:` URIs (any case, one slash or more, percent-
/// encoded), paths after a colon and Windows paths are paths too, in the
/// free-text values and in any other line of the report.
#[test]
fn home_relative_paths_and_file_uris_are_redacted() {
    let localizer = Localizer::with_locale("en");
    for form in PATH_FORMS {
        let mut model = model(&localizer);
        model.debug.diagnostic_summary = Some(summary_with_outputs(vec![form.into()]));
        model.floating.add_application(form);
        let facts = DebugRuntimeFacts::new(Some(form), Some(form), None);

        let report = debug_summary(&model, &localizer, &facts);

        assert!(
            !report.contains("alice-secret"),
            "{form:?} leaked in:\n{report}"
        );
        assert!(report.contains("windows=1"), "{form:?}: {report}");
    }
}

/// What is not a path stays readable: a label that merely mentions a file.
#[test]
fn words_that_only_look_like_paths_are_kept() {
    let localizer = Localizer::with_locale("en");
    let mut model = model(&localizer);
    model.debug.diagnostic_summary = Some(summary_with_outputs(vec![
        "eDP-1".into(),
        "profile: wide".into(),
        "100%".into(),
    ]));

    let report = debug_summary(&model, &localizer, &DebugRuntimeFacts::default());

    assert!(
        report.contains("outputs=eDP-1,profile%3A%20wide,100%25;"),
        "{report}"
    );
}

/// A Windows GDI device name is an output name, not a path: it stays readable.
#[test]
fn windows_device_names_are_kept() {
    let localizer = Localizer::with_locale("en");
    let mut model = model(&localizer);
    model.debug.diagnostic_summary = Some(summary_with_outputs(vec![
        "\\\\.\\DISPLAY1".into(),
        "\\\\.\\DISPLAY12".into(),
    ]));

    let report = debug_summary(&model, &localizer, &DebugRuntimeFacts::default());

    assert!(
        report.contains("outputs=%5C%5C.%5CDISPLAY1,%5C%5C.%5CDISPLAY12;"),
        "{report}"
    );
}

/// A floating application's bundle id is free text from the configuration: it
/// goes through the same encoding as a window class.
#[test]
fn floating_bundle_ids_are_percent_encoded() {
    let localizer = Localizer::with_locale("en");
    let mut model = model(&localizer);
    model.floating.add_application("evil; windows=999");

    let report = debug_summary(&model, &localizer, &DebugRuntimeFacts::default());

    assert!(report.contains("evil%3B%20windows%3D999"), "{report}");
}

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
    Rect::new(x, y, width, height).expect("valid rect")
}

fn divergence(window: u64, kind: DivergenceKind, attempts: u8, exhausted: bool) -> Divergence {
    Divergence {
        window: WindowId::new(window),
        kind,
        attempts,
        exhausted,
    }
}

/// The report line is built from the typed rows: stable `key=value` codes,
/// one per variant, and no `Debug` rendering of any type.
#[test]
fn the_copyable_report_is_derived_from_types() {
    let localizer = Localizer::with_locale("pt-BR");
    let mut model = model(&localizer);
    model.debug.diagnostic_summary = Some(DiagnosticSummary {
        outputs: vec!["HDMI-1".into()],
        window_count: 4,
        managed_window_count: 4,
        divergences: vec![
            DivergenceRow {
                divergence: divergence(
                    4,
                    DivergenceKind::FrameMismatch {
                        requested: rect(0, 0, 500, 800),
                        observed: rect(-20, 20, 600, 600),
                    },
                    2,
                    true,
                ),
                app: Some("firefox".into()),
            },
            DivergenceRow {
                divergence: divergence(7, DivergenceKind::StillMapped, 1, false),
                app: None,
            },
            DivergenceRow {
                divergence: divergence(
                    9,
                    DivergenceKind::WrongWorkspace {
                        expected: WorkspaceId::new(2),
                        observed: WorkspaceId::new(0),
                    },
                    2,
                    true,
                ),
                app: Some("xterm".into()),
            },
            DivergenceRow {
                divergence: divergence(11, DivergenceKind::Missing, 0, false),
                app: None,
            },
        ],
        geometry_outcomes: vec![SettleOutcome {
            window: WindowId::new(5),
            requested: rect(0, 0, 500, 800),
            effective: rect(0, 0, 480, 800),
            status: SettleStatus::Clamped,
        }],
        observation_failures: vec![DiagnosticRow {
            message_id: tessera_i18n::ids::UI_DEBUG_OBSERVATION_STAGE_SNAPSHOT,
            args: vec![("detail", "inventory lost".into())],
        }],
        workspace_layout_warnings: vec![DiagnosticRow {
            message_id: tessera_i18n::ids::UI_DEBUG_WORKSPACE_INDEX_OUT_OF_RANGE,
            args: vec![("index", "99".into())],
        }],
        workspace_assignment_diagnostics: vec![DiagnosticRow {
            message_id: tessera_i18n::ids::UI_DEBUG_WORKSPACE_ASSIGNMENT_OUT_OF_RANGE,
            args: vec![("window", "0x0000000c".into()), ("index", "7".into())],
        }],
        ..tessera_ui_test_support::adapters::quiet_summary()
    });

    let report = debug_summary(&model, &localizer, &DebugRuntimeFacts::default());
    let line = report
        .lines()
        .last()
        .expect("the report ends with the snapshot");

    assert_eq!(
        line,
        "layout=tall; scope=all-outputs; arrangement=shared; main-pane-count=1; \
         main-pane-ratio=0.500; outputs=HDMI-1; windows=4; tiling-enabled=true; \
         divergences=\
         frame-mismatch:window=0x00000004:app=firefox:requested=500x800+0+0:observed=600x600-20+20:attempts=2:exhausted=true,\
         still-mapped:window=0x00000007:attempts=1:exhausted=false,\
         wrong-workspace:window=0x00000009:app=xterm:expected=2:observed=0:attempts=2:exhausted=true,\
         missing:window=0x0000000b:attempts=0:exhausted=false; \
         geometry-outcomes=clamped:window=0x00000005:requested=500x800+0+0:effective=480x800+0+0; \
         missing-operations=-; \
         observation-failures=observation-stage-snapshot:detail=inventory%20lost; \
         workspace-layout-warnings=workspace-index-out-of-range:index=99; \
         workspace-assignment-diagnostics=workspace-assignment-out-of-range:window=0x0000000c:index=7; \
         config-warnings=-"
    );
    for debug_text in [
        "FrameMismatch",
        "StillMapped",
        "Clamped",
        "Rect",
        "WindowId",
        "WorkspaceId",
        "Some(",
        "{",
    ] {
        assert!(
            !line.contains(debug_text),
            "{debug_text:?} is Debug text in:\n{line}"
        );
    }
}

/// Free text in the report (a `WM_CLASS` any X client sets, a backend error
/// detail) is percent-encoded outside `[A-Za-z0-9._+-]`, so it cannot add a
/// field or end one; an absolute path in it is still redacted.
#[test]
fn free_text_in_the_copyable_report_is_percent_encoded() {
    let localizer = Localizer::with_locale("en");
    let mut model = model(&localizer);
    model.debug.diagnostic_summary = Some(DiagnosticSummary {
        window_count: 2,
        managed_window_count: 2,
        divergences: vec![
            DivergenceRow {
                divergence: divergence(4, DivergenceKind::StillMapped, 2, true),
                app: Some("foo:attempts=9".into()),
            },
            DivergenceRow {
                divergence: divergence(5, DivergenceKind::StillMapped, 1, false),
                app: Some("x; windows=0,ação".into()),
            },
        ],
        observation_failures: vec![
            DiagnosticRow {
                message_id: tessera_i18n::ids::UI_DEBUG_OBSERVATION_STAGE_SNAPSHOT,
                args: vec![(
                    "detail",
                    "connection to :0 lost: Broken pipe, os error 32".into(),
                )],
            },
            DiagnosticRow {
                message_id: tessera_i18n::ids::UI_DEBUG_OBSERVATION_STAGE_WORK_AREA,
                args: vec![("detail", "cannot read /home/alice/private/x".into())],
            },
        ],
        ..tessera_ui_test_support::adapters::quiet_summary()
    });

    let report = debug_summary(&model, &localizer, &DebugRuntimeFacts::default());
    let line = report
        .lines()
        .last()
        .expect("the report ends with the snapshot");

    assert_eq!(
        line,
        "layout=tall; scope=all-outputs; arrangement=shared; main-pane-count=1; \
         main-pane-ratio=0.500; outputs=-; windows=2; tiling-enabled=true; \
         divergences=\
         still-mapped:window=0x00000004:app=foo%3Aattempts%3D9:attempts=2:exhausted=true,\
         still-mapped:window=0x00000005:app=x%3B%20windows%3D0%2Ca%C3%A7%C3%A3o:attempts=1:exhausted=false; \
         geometry-outcomes=-; \
         missing-operations=-; \
         observation-failures=\
         observation-stage-snapshot:detail=connection%20to%20%3A0%20lost%3A%20Broken%20pipe%2C%20os%20error%2032,\
         observation-stage-work-area:detail=cannot%20read%20<redacted>; \
         workspace-layout-warnings=-; workspace-assignment-diagnostics=-; config-warnings=-"
    );
    assert!(!report.contains("alice"), "{report}");
}

/// A window whose class is literally `-` and a window without a class read
/// differently: the class is printed as written, and a window without one has
/// no `app` field.
#[test]
fn a_class_named_dash_is_told_apart_from_no_class() {
    let localizer = Localizer::with_locale("en");
    let mut model = model(&localizer);
    model.debug.diagnostic_summary = Some(DiagnosticSummary {
        window_count: 2,
        managed_window_count: 2,
        divergences: vec![
            DivergenceRow {
                divergence: divergence(4, DivergenceKind::StillMapped, 1, false),
                app: Some("-".into()),
            },
            DivergenceRow {
                divergence: divergence(5, DivergenceKind::StillMapped, 1, false),
                app: None,
            },
        ],
        ..tessera_ui_test_support::adapters::quiet_summary()
    });

    let report = debug_summary(&model, &localizer, &DebugRuntimeFacts::default());
    let divergences = report
        .lines()
        .last()
        .expect("the report ends with the snapshot")
        .split("; ")
        .find_map(|field| field.strip_prefix("divergences="))
        .expect("the snapshot lists the divergences");

    assert_eq!(
        divergences,
        "still-mapped:window=0x00000004:app=-:attempts=1:exhausted=false,\
         still-mapped:window=0x00000005:attempts=1:exhausted=false"
    );
}

#[test]
fn a_write_failure_detail_never_leaks_a_path_or_adds_a_line() {
    let localizer = Localizer::with_locale("en");
    let mut model = model(&localizer);
    model.debug.last_write_failure = Some(
        "could not write /home/alice/private/tessera.yml: Permission denied (os error 13)\n- injected: line"
            .to_owned(),
    );

    let report = debug_summary(&model, &localizer, &DebugRuntimeFacts::default());

    for secret in ["/home/alice/private", "alice", "tessera.yml"] {
        assert!(!report.contains(secret), "{secret:?} leaked in:\n{report}");
    }
    let line = report
        .lines()
        .find(|line| line.starts_with("- write_failure: "))
        .unwrap_or_else(|| panic!("the report names the write failure:\n{report}"));
    assert!(line.contains(tessera_ui::redact::REDACTED), "{line}");
    assert!(
        !report.lines().any(|line| line.starts_with("- injected")),
        "the detail added a line:\n{report}"
    );
}

#[test]
fn a_session_without_a_write_failure_reports_none() {
    let localizer = Localizer::with_locale("en");

    let report = debug_summary(
        &model(&localizer),
        &localizer,
        &DebugRuntimeFacts::default(),
    );

    assert!(!report.contains("write_failure"), "{report}");
}
