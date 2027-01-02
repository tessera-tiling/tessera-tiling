// SPDX-License-Identifier: GPL-3.0-or-later
//! Headless `tessera config doctor`, `tessera config diff`, and `tessera do <action>` handlers.

use std::io::Write;
use std::path::Path;

use tessera_config::{AppConfig, ConfigDiagnostic, ConfigError, load_config};
use tessera_control::Request;

use crate::{AppError, message_ids};

/// Runs `tessera config doctor [--json]`.
pub fn run_doctor(json: bool, out: &mut dyn Write) -> Result<(), AppError> {
    let path = crate::platform::dirs()?.config_file();
    run_doctor_at(&path, json, out)
}

/// Evaluates the configuration file at `path` and writes a diagnostic report.
pub fn run_doctor_at(path: &Path, json: bool, out: &mut dyn Write) -> Result<(), AppError> {
    let (_config, diagnostics) =
        load_config(path).map_err(|error| AppError::config_error(&error))?;
    let ok = diagnostics.is_empty();
    let io_result = if json {
        let items: Vec<serde_json::Value> = diagnostics.iter().map(diagnostic_json).collect();
        let report = serde_json::json!({
            "ok": ok,
            "path": path.display().to_string(),
            "diagnostics": items,
        });
        writeln!(out, "{report}")
    } else if ok {
        writeln!(out, "OK: {} (no diagnostics)", path.display())
    } else {
        writeln!(
            out,
            "{}: {} diagnostic(s)",
            path.display(),
            diagnostics.len()
        )
        .and_then(|()| {
            for diag in &diagnostics {
                writeln!(out, "  - [{}] {}", diag.code, diag.detail)?;
            }
            Ok(())
        })
    };
    io_result.map_err(|error| AppError::with_detail(message_ids::COMMAND, error.to_string()))
}

fn diagnostic_json(diag: &ConfigDiagnostic) -> serde_json::Value {
    serde_json::json!({
        "code": diag.code,
        "field": diag.field,
        "detail": diag.detail,
    })
}

/// Runs `tessera config diff [--json]`.
pub fn run_diff(json: bool, out: &mut dyn Write) -> Result<(), AppError> {
    let path = crate::platform::dirs()?.config_file();
    run_diff_at(&path, json, out)
}

/// Compares the configuration at `path` against built-in defaults.
pub fn run_diff_at(path: &Path, json: bool, out: &mut dyn Write) -> Result<(), AppError> {
    let (config, _diagnostics) =
        load_config(path).map_err(|error| AppError::config_error(&error))?;
    let diffs =
        config_differences(&config, path).map_err(|error| AppError::config_error(&error))?;
    let io_result = if json {
        let diff_json: Vec<serde_json::Value> = diffs
            .iter()
            .map(|diff| {
                serde_json::json!({
                    "key": diff.key,
                    "default": diff.default,
                    "current": diff.current,
                })
            })
            .collect();
        let report = serde_json::json!({
            "path": path.display().to_string(),
            "differences": diff_json,
        });
        writeln!(out, "{report}")
    } else if diffs.is_empty() {
        writeln!(out, "No differences from defaults.")
    } else {
        (|| {
            for diff in &diffs {
                writeln!(out, "{}: {} -> {}", diff.key, diff.default, diff.current)?;
            }
            Ok(())
        })()
    };
    io_result.map_err(|error| AppError::with_detail(message_ids::COMMAND, error.to_string()))
}

#[derive(Debug, Clone)]
pub struct ConfigDiffEntry {
    pub key: String,
    pub default: serde_json::Value,
    pub current: serde_json::Value,
}

/// The keys of the configuration read from `path` whose value differs from its default.
pub fn config_differences(
    current: &AppConfig,
    path: &Path,
) -> Result<Vec<ConfigDiffEntry>, ConfigError> {
    let defaults = AppConfig::default();
    let mut diffs = Vec::new();
    if current.layout_keys() != defaults.layout_keys() {
        diffs.push(ConfigDiffEntry {
            key: "layouts".to_owned(),
            default: serde_json::json!(defaults.layout_keys()),
            current: serde_json::json!(current.layout_keys()),
        });
    }
    if current.floating != defaults.floating {
        diffs.push(ConfigDiffEntry {
            key: "floating".to_owned(),
            default: serde_json::json!(defaults.floating.len()),
            current: serde_json::json!(current.floating.len()),
        });
    }
    let changed = current.stored_keys(path)?.into_iter().filter(|stored| {
        !matches!(stored.key, "layouts" | "floating")
            && stored.default.as_ref() != Some(&stored.value)
    });
    diffs.extend(changed.map(|stored| ConfigDiffEntry {
        key: stored.key.to_owned(),
        default: serde_json::json!(stored.default),
        current: serde_json::json!(stored.value),
    }));
    Ok(diffs)
}

/// Runs `tessera do <action> [--json]` by forwarding the action over the local daemon control port.
pub fn run_do(action: &str, json: bool, out: &mut dyn Write) -> Result<(), AppError> {
    let reply = crate::platform::send_control_request(Request::Local(
        tessera_control::LocalRequest::RunAction(action.to_owned()),
    ))?;
    if json {
        let report = serde_json::json!({
            "ok": reply.ok,
            "action": action,
            "error": reply.error,
        });
        writeln!(out, "{report}")
            .map_err(|error| AppError::with_detail(message_ids::COMMAND, error.to_string()))?;
    } else if reply.ok {
        writeln!(out, "OK: {action}")
            .map_err(|error| AppError::with_detail(message_ids::COMMAND, error.to_string()))?;
    }
    if reply.ok {
        Ok(())
    } else {
        Err(reply.into_error(action))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tessera_config::CONFIG_KEYS;

    #[test]
    fn doctor_and_diff_run_on_temp_config() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tessera.yml");
        std::fs::write(&path, "window-max-count: 4\n").unwrap();

        let mut doctor_out = Vec::new();
        run_doctor_at(&path, true, &mut doctor_out).unwrap();
        let doctor_json: serde_json::Value = serde_json::from_slice(&doctor_out).unwrap();
        assert_eq!(doctor_json["ok"], true);

        let mut diff_out = Vec::new();
        run_diff_at(&path, true, &mut diff_out).unwrap();
        let diff_json: serde_json::Value = serde_json::from_slice(&diff_out).unwrap();
        assert!(diff_json["differences"].is_array());
    }

    #[rstest::rstest]
    #[case::not_connected("another-machine-output", true)]
    #[case::blank_key(" ", false)]
    fn doctor_validates_monitor_rule_syntax_without_requiring_a_live_monitor(
        #[case] key: &str,
        #[case] valid: bool,
    ) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tessera.yml");
        std::fs::write(&path, format!("workspace-assignments:\n  - id: editor\n    monitor: {{key: '{key}', name: Studio}}\n")).unwrap();
        let mut output = Vec::new();
        run_doctor_at(&path, true, &mut output).unwrap();
        let report: serde_json::Value = serde_json::from_slice(&output).unwrap();
        assert_eq!(report["ok"], valid);
        if !valid {
            assert_eq!(report["diagnostics"][0]["field"], "workspace-assignments");
        }
    }

    /// The keys `tessera config diff` lists for a file that holds `text` alone.
    fn listed(text: &str) -> Vec<String> {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tessera.yml");
        std::fs::write(&path, text).unwrap();
        let mut out = Vec::new();
        run_diff_at(&path, true, &mut out).unwrap_or_else(|error| panic!("{text}: {error}"));
        let report: serde_json::Value = serde_json::from_slice(&out).unwrap();
        let differences = report["differences"].as_array().unwrap();
        differences
            .iter()
            .map(|difference| difference["key"].as_str().unwrap().to_owned())
            .collect()
    }

    /// YAML text of a value the setting `entry` accepts and that is not its default.
    fn another_value(entry: &tessera_config::ConfigKey) -> String {
        use tessera_config::ValueType;
        match entry.value {
            ValueType::Bool => (entry.default != Some("true")).to_string(),
            ValueType::UnsignedInt { .. } => {
                let default: u64 = entry.default.unwrap().parse().unwrap();
                (default + 1).to_string()
            }
            ValueType::Float { .. } => "6.5".to_owned(),
            ValueType::Enum(variants) => {
                let other = variants.iter().find(|name| Some(**name) != entry.default);
                format!("\"{}\"", other.unwrap())
            }
            ValueType::Str => "\"wide\"".to_owned(),
            ValueType::List => "[wide]".to_owned(),
            ValueType::Map => unreachable!("no user setting is a map"),
        }
    }

    #[test]
    fn setting_values_cover_the_key_registry() {
        use tessera_ui::preferences::PreferencesModel;
        let words = tessera_i18n::Localizer::with_locale("en");
        let base = PreferencesModel::from_config(tessera_settings::Settings::default(), &words);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tessera.yml");
        let mut missing = vec![];
        for entry in CONFIG_KEYS {
            use tessera_config::KeyKind;
            if entry.kind == KeyKind::Layout && entry.key != "layouts" {
                continue;
            }
            let value = match entry.key {
                // List insertion and removal belong to the Rules editor. The setting
                // here is the switch, which is matched by rule content.
                "floating" => continue,
                // File-only policy. No PreferencesChange edits monitor focus.
                "follow-monitor-thrown-windows" => continue,
                _ if entry.kind == KeyKind::Binding => match entry.value {
                    tessera_config::ValueType::List => "[control]".into(),
                    tessera_config::ValueType::Map
                        if entry.default.is_none() || entry.default == Some("false") =>
                    {
                        "{mod: mod1, key: x}".into()
                    }
                    tessera_config::ValueType::Map => "false".into(),
                    _ => panic!("unknown binding type for {}", entry.key),
                },
                "language" => "pt-BR".into(),
                "ui-style" => "gtk".into(),
                "accent-color" => "\"#128af0\"".into(),
                "layouts" => "[wide, tall]".into(),
                "mcp-allowed-tools" => "[list-windows]".into(),
                _ => another_value(entry),
            };
            std::fs::write(&path, format!("{}: {value}\n", entry.key)).unwrap();
            let (config, _) = tessera_config::load_config(&path).unwrap();
            let m = PreferencesModel::from_config(&config, &words);
            if !m.has_setting_inverse(&base) {
                missing.push(entry.key);
            }
        }
        assert!(missing.is_empty(), "{missing:?}");
    }

    #[test]
    fn config_diff_lists_every_changed_setting_and_no_other() {
        let settings = tessera_config::schema::user_settings()
            .chain(tessera_config::schema::config_key("layouts"));
        let wrong: Vec<_> = settings
            .map(|entry| format!("{}: {}\n", entry.key, another_value(entry)))
            .filter(|text| listed(text) != [text.split(':').next().unwrap()])
            .collect();
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn config_diff_lists_no_default_written_out() {
        let wrong: Vec<_> = CONFIG_KEYS
            .iter()
            .filter_map(|entry| Some(format!("{}: {}\n", entry.key, entry.default?)))
            .chain([
                "window-resize-step: 5\n".to_owned(),
                "smart-gaps: \"off\"\n".to_owned(),
            ])
            .filter(|text| !listed(text).is_empty())
            .collect();
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
}
