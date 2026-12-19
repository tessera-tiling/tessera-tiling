// SPDX-License-Identifier: GPL-3.0-or-later
//! Localized shortcut collision diagnostics for `tessera-app`.

use crate::commands_and_focus::common::capture_logs;

use tessera_app::runtime::hud_controller::{
    render_shortcut_collision, report_diagnostic, report_shortcut_collisions,
};
use tessera_backend::{
    BindingCollision, BindingOwner, KeyBinding, KeyChord, Modifiers, ShortcutAction,
    UnresolvedReason,
};
use tessera_config::ConfigDiagnostic;
use tessera_i18n::Localizer;

fn test_binding() -> KeyBinding {
    KeyBinding {
        chord: KeyChord {
            modifiers: Modifiers {
                alt: true,
                ..Modifiers::NONE
            },
            key: "Return".to_owned(),
        },
        action: ShortcutAction::CycleLayoutForward,
    }
}

#[test]
fn shortcut_collision_renders_in_every_shipped_locale_and_names_the_chord() {
    let owners = [
        BindingOwner::Occupied {
            owner: Some("xfce4-terminal".to_owned()),
        },
        BindingOwner::Duplicate,
        BindingOwner::Grabbed,
        BindingOwner::Unresolved {
            reason: UnresolvedReason::KeyNotInLayout,
        },
        BindingOwner::Unresolved {
            reason: UnresolvedReason::KeysymUnmapped,
        },
        BindingOwner::Unresolved {
            reason: UnresolvedReason::UnmodifiedTextKey,
        },
    ];
    let render = |locale: &str, owner: &BindingOwner| {
        let collision = BindingCollision {
            binding: test_binding(),
            owner: owner.clone(),
        };
        render_shortcut_collision(&Localizer::with_locale(locale), &collision)
    };

    for owner in &owners {
        let en = render("en", owner);
        assert!(en.contains("alt+Return"), "en: chord in {en:?}");
        for locale in tessera_i18n::shipped_locales() {
            let line = render(locale, owner);
            assert!(
                !line.contains("log-warning"),
                "{locale}: missing id in {line:?}"
            );
            assert!(line.contains("alt+Return"), "{locale}: chord in {line:?}");
            if locale != "en" {
                assert_ne!(line, en, "{locale}: not localized for {owner:?}");
            }
        }
    }
    for (i, a) in owners.iter().enumerate() {
        for b in &owners[i + 1..] {
            assert_ne!(render("pt-BR", a), render("pt-BR", b), "{a:?} vs {b:?}");
        }
    }
}

#[test]
fn shortcut_collision_with_an_unknown_owner_names_nobody() {
    let collision = BindingCollision {
        binding: test_binding(),
        owner: BindingOwner::Occupied { owner: None },
    };

    let localizer = Localizer::with_locale("en");
    assert_eq!(
        render_shortcut_collision(&localizer, &collision),
        localizer.text_with_pairs(
            "log-warning-shortcut-collision-occupied",
            &[
                ("chord", "alt+Return".to_owned()),
                ("command", String::new())
            ],
        )
    );
}

/// Runs `emit` under the same `fmt` subscriber shape `init_logging` installs
/// without `--log` (level `info`), and returns the printed text.
fn capture(emit: impl FnOnce()) -> String {
    capture_logs(tessera_app::default_log_filter(false), emit).1
}

fn collisions() -> Vec<BindingCollision> {
    let binding = test_binding();
    vec![
        BindingCollision {
            binding: binding.clone(),
            owner: BindingOwner::Occupied {
                owner: Some("xfce4-terminal".to_owned()),
            },
        },
        BindingCollision {
            binding,
            owner: BindingOwner::Duplicate,
        },
    ]
}

#[test]
fn report_shortcut_collisions_emits_localized_warnings_through_tracing() {
    assert_eq!(
        capture(|| report_shortcut_collisions(&Localizer::with_locale("en"), &[])),
        ""
    );

    let en = capture(|| report_shortcut_collisions(&Localizer::with_locale("en"), &collisions()));
    let en_lines: Vec<&str> = en.lines().collect();
    assert_eq!(en_lines.len(), 2, "{en}");
    assert!(en_lines[0].contains(" WARN "), "{en}");
    let en_localizer = Localizer::with_locale("en");
    let occupied = en_localizer.text_with_pairs(
        "log-warning-shortcut-collision-occupied",
        &[
            ("chord", "alt+Return".to_owned()),
            ("command", "xfce4-terminal".to_owned()),
        ],
    );
    let duplicate = en_localizer.text_with_pairs(
        "log-warning-shortcut-collision-duplicate",
        &[("chord", "alt+Return".to_owned())],
    );
    assert!(en_lines[0].contains(&occupied), "{en}");
    assert!(en_lines[1].contains(&duplicate), "{en}");

    let pt =
        capture(|| report_shortcut_collisions(&Localizer::with_locale("pt-BR"), &collisions()));
    let pt_localizer = Localizer::with_locale("pt-BR");
    let occupied = pt_localizer.text_with_pairs(
        "log-warning-shortcut-collision-occupied",
        &[
            ("chord", "alt+Return".to_owned()),
            ("command", "xfce4-terminal".to_owned()),
        ],
    );
    let duplicate = pt_localizer.text_with_pairs(
        "log-warning-shortcut-collision-duplicate",
        &[("chord", "alt+Return".to_owned())],
    );
    assert!(pt.contains(&occupied), "{pt}");
    assert!(pt.contains(&duplicate), "{pt}");
}

#[test]
fn report_shortcut_collisions_names_the_command_of_each_binding() {
    let output =
        capture(|| report_shortcut_collisions(&Localizer::with_locale("en"), &collisions()));
    let command = format!("command={}", ShortcutAction::CycleLayoutForward.as_str());
    assert_eq!(output.matches(&command).count(), 2, "{output}");
}

#[test]
fn report_diagnostic_emits_localized_warning_with_field_through_tracing() {
    let diagnostic = ConfigDiagnostic {
        code: "error-config-unsupported-key".to_owned(),
        field: Some("mystery-key".to_owned()),
        detail: "mystery-key".to_owned(),
        args: Vec::new(),
    };

    let en = capture(|| report_diagnostic(&Localizer::with_locale("en"), &diagnostic));
    assert!(en.contains(" WARN "), "{en}");
    assert!(
        en.contains(&Localizer::with_locale("en").text("error-config-unsupported-key")),
        "{en}"
    );
    assert!(en.contains("field=\"mystery-key\""), "{en}");

    let pt = capture(|| report_diagnostic(&Localizer::with_locale("pt-BR"), &diagnostic));
    assert!(
        pt.contains(&Localizer::with_locale("pt-BR").text("error-config-unsupported-key")),
        "{pt}"
    );
    assert!(pt.contains("detail=mystery-key"), "{pt}");
}
