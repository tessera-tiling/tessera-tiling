// SPDX-License-Identifier: GPL-3.0-or-later
//! A typed configuration failure renders in the session language, not as the
//! config crate's English sentence.

use std::path::PathBuf;

use tessera_app::AppError;
use tessera_config::{ConfigError, InvalidReason};
use tessera_i18n::Localizer;

fn user_visible_failures() -> Vec<ConfigError> {
    let io = || std::io::Error::other("disk gone");
    vec![
        ConfigError::Read {
            path: PathBuf::from("/tmp/tessera/config.yaml"),
            source: io(),
        },
        ConfigError::Parse {
            line: None,
            path: PathBuf::from("/tmp/tessera/config.yaml"),
            message: "line 3, column 5: expected a mapping".to_owned(),
        },
        ConfigError::NotFound {
            path: PathBuf::from("/tmp/tessera/config.yaml"),
        },
        ConfigError::Save {
            path: PathBuf::from("/tmp/tessera/config.yaml"),
            source: io(),
        },
        ConfigError::Serialize {
            message: "unsupported value".to_owned(),
        },
        ConfigError::NotEditableInPlace,
        ConfigError::SavedUnsynced {
            path: PathBuf::from("/tmp/tessera/config.yaml"),
            source: io(),
            text: String::new(),
        },
        ConfigError::ChangedDuringSave {
            path: PathBuf::from("/tmp/tessera/config.yaml"),
        },
        ConfigError::Invalid {
            path: PathBuf::from("/tmp/tessera/config.yaml"),
            field: "floating".to_owned(),
            reason: InvalidReason::ExpectedIdentity,
        },
    ]
}

#[test]
fn config_failures_render_in_pt_br_without_english_text() {
    let localizer = Localizer::with_locale("pt-BR");
    for failure in user_visible_failures() {
        let english = failure.to_string();
        let rendered = AppError::config_error(&failure).render(&localizer);

        assert!(
            rendered.contains(
                &localizer.text_with_pairs(failure.message_id(), &failure.message_args())
            ),
            "pt-BR phrase missing for {failure:?}: {rendered}"
        );
        assert!(
            !rendered.contains(&english),
            "English sentence leaked for {failure:?}: {rendered}"
        );
    }
}

#[test]
fn config_failures_keep_their_cause_and_path() {
    let localizer = Localizer::with_locale("pt-BR");
    for failure in user_visible_failures() {
        let rendered = AppError::config_error(&failure).render(&localizer);
        match &failure {
            ConfigError::Read { .. }
            | ConfigError::Save { .. }
            | ConfigError::SavedUnsynced { .. } => {
                assert!(rendered.contains("/tmp/tessera/config.yaml"), "{rendered}");
                assert!(rendered.contains("disk gone"), "{rendered}");
            }
            ConfigError::Parse { .. } => {
                assert!(rendered.contains("/tmp/tessera/config.yaml"), "{rendered}");
                assert!(rendered.contains("line 3, column 5"), "{rendered}");
            }
            ConfigError::Invalid { field, reason, .. } => {
                assert_eq!(*reason, InvalidReason::ExpectedIdentity);
                assert!(rendered.contains(field.as_str()), "{rendered}");
                assert!(rendered.contains("/tmp/tessera/config.yaml"), "{rendered}");
            }
            ConfigError::Serialize { .. } => {
                assert!(rendered.contains("unsupported value"), "{rendered}");
            }
            ConfigError::NotFound { .. } => {
                assert!(rendered.contains("/tmp/tessera/config.yaml"), "{rendered}");
            }
            ConfigError::NotEditableInPlace => {
                // The refusal names the file it left alone: the sentence says
                // so, without a path the error does not carry.
                assert!(
                    !rendered.contains("cannot save configuration file"),
                    "{rendered}"
                );
            }
            ConfigError::ChangedDuringSave { .. } => {
                assert!(rendered.contains("/tmp/tessera/config.yaml"), "{rendered}");
            }
        }
    }
}

#[test]
fn pathless_config_failures_carry_no_path_part() {
    let parse = ConfigError::Parse {
        line: None,
        path: PathBuf::new(),
        message: "line 3, column 5: expected a mapping".to_owned(),
    };
    let detail = AppError::config_error(&parse)
        .detail()
        .map(str::to_owned)
        .expect("parse failure keeps its message");
    assert_eq!(detail, "line 3, column 5: expected a mapping");
    assert!(!detail.starts_with(": "), "{detail}");

    let invalid = InvalidReason::ExpectedIdentity.at("floating");
    assert_eq!(AppError::config_error(&invalid).detail(), None);
}
