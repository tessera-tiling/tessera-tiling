// SPDX-License-Identifier: Elastic-2.0
//! `tessera layout new|check|watch`: scaffold and validate custom JavaScript layouts, as
//! the official build contributes them. `tessera layout suggest` stays the core's.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::access::ProFeature;
use crate::custom_layout::{CUSTOM_LAYOUT_DEADLINE, default_evaluator};
use tessera_app::cli::LayoutAction;
use tessera_app::{AppError, CliContribution, CliMode, LicensePort, message_ids};
use tessera_core::geometry::Rect;
use tessera_protocol::PROTOCOL_VERSION;
use tessera_protocol::request::{Frame, JsWindow, LayoutOperation, LayoutRequest};
use tessera_worker::LayoutEvaluator;

use crate::ProLicense;

/// `tessera layout`, as the official build contributes it.
pub struct LayoutSubcommand;

impl CliContribution for LayoutSubcommand {
    fn subcommand(&self) -> &'static str {
        "layout"
    }

    fn usage(&self, localizer: &tessera_i18n::Localizer) -> String {
        localizer.text(crate::i18n::ids::CLI_HELP_LAYOUT)
    }

    fn run(&self, arguments: &[String], out: &mut dyn Write) -> Result<(), AppError> {
        let cli = tessera_app::parse_args(
            std::iter::once("layout").chain(arguments.iter().map(String::as_str)),
        )?;
        let CliMode::Layout(action) = &cli.mode else {
            return Err(AppError::with_detail(message_ids::USAGE, "layout"));
        };
        run(
            action,
            tessera_app::platform::host_platform(),
            &ProLicense::installed(),
            cli.is_json(),
            out,
        )
    }
}

/// Runs `tessera layout <action>`: `suggest` is free, the others need custom layouts.
pub fn run(
    action: &LayoutAction,
    platform: Option<tessera_ui::Platform>,
    license: &dyn LicensePort,
    json: bool,
    out: &mut dyn Write,
) -> Result<(), AppError> {
    let gate = || {
        license.require(
            &license.access(platform)?,
            ProFeature::CustomLayouts.feature(),
        )
    };
    match action {
        LayoutAction::New { slug } => gate().and_then(|()| run_new(slug, json, out)),
        LayoutAction::Check { file } => gate().and_then(|()| run_check(file, json, out)),
        LayoutAction::Watch { file } => gate().and_then(|()| run_watch(file, json, out)),
        LayoutAction::Suggest { output, apply } => {
            tessera_app::cli::layout_cli::run_suggest(output.as_deref(), *apply, json, out)
        }
    }
}

/// Report produced by `tessera layout check <file>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutCheckReport {
    pub ok: bool,
    pub checked_counts: Vec<usize>,
    pub errors: Vec<String>,
}

/// Validates that `slug` is a safe ASCII identifier (`[a-z0-9_-]+`).
pub fn validate_layout_slug(slug: &str) -> Result<&str, String> {
    if slug.is_empty()
        || !slug.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-' || byte == b'_'
        })
    {
        return Err(format!(
            "invalid layout slug '{slug}': use lowercase ASCII letters, digits, '-' or '_'"
        ));
    }
    Ok(slug)
}

/// Generates a documented JavaScript custom layout template with JSDoc annotations.
#[must_use]
pub fn scaffold_layout_js(slug: &str) -> String {
    format!(
        r#"/**
 * Custom Tessera layout: {slug}
 *
 * @typedef {{Object}} Frame
 * @property {{number}} x
 * @property {{number}} y
 * @property {{number}} width
 * @property {{number}} height
 *
 * @typedef {{Object}} JsWindow
 * @property {{string}} id
 * @property {{Frame}} frame
 * @property {{boolean}} isFocused
 */
function layout() {{
    return {{
        getFrameAssignments: function (windows, screenFrame) {{
            const assignments = {{}};
            const count = windows.length;
            if (count === 0) {{
                return assignments;
            }}
            const width = Math.floor(screenFrame.width / count);
            for (let i = 0; i < count; i++) {{
                assignments[windows[i].id] = {{
                    x: screenFrame.x + i * width,
                    y: screenFrame.y,
                    width: i === count - 1 ? screenFrame.width - i * width : width,
                    height: screenFrame.height,
                }};
            }}
            return assignments;
        }},
    }};
}}
"#
    )
}

/// Writes `<slug>.js` inside `dir` without overwriting any existing file.
pub fn write_new_layout(dir: &Path, slug: &str) -> Result<PathBuf, std::io::Error> {
    let valid = validate_layout_slug(slug)
        .map_err(|msg| std::io::Error::new(std::io::ErrorKind::InvalidInput, msg))?;
    std::fs::create_dir_all(dir)?;
    let path = dir.join(format!("{valid}.js"));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)?;
    file.write_all(scaffold_layout_js(valid).as_bytes())?;
    Ok(path)
}

/// Validates a custom JavaScript layout file across 1..=8 synthetic windows.
pub fn check_layout_file(path: &Path, evaluator: &dyn LayoutEvaluator) -> LayoutCheckReport {
    let source = match std::fs::read_to_string(path) {
        Ok(source) => source,
        Err(error) => {
            return LayoutCheckReport {
                ok: false,
                checked_counts: Vec::new(),
                errors: vec![format!("failed to read {}: {error}", path.display())],
            };
        }
    };

    let screen = Rect::new(0, 0, 1920, 1080).expect("valid screen rect");
    let screen_frame = Frame::new(
        f64::from(screen.x()),
        f64::from(screen.y()),
        f64::from(screen.width()),
        f64::from(screen.height()),
    );

    let mut checked_counts = Vec::new();
    let mut errors = Vec::new();

    for count in 1..=8 {
        let windows: Vec<JsWindow> = (1..=count)
            .map(|id| JsWindow::new(id.to_string(), screen_frame, id == 1))
            .collect();
        let request = LayoutRequest {
            protocol_version: PROTOCOL_VERSION,
            operation: LayoutOperation::Evaluate,
            source: source.clone(),
            windows,
            screen_frame,
            state: None,
            extended_frames: None,
            timeout_ms: u64::try_from(CUSTOM_LAYOUT_DEADLINE.as_millis()).unwrap_or(250),
        };
        match evaluator.evaluate(request, CUSTOM_LAYOUT_DEADLINE) {
            Ok(response) => {
                if let Some(problem) = response.error {
                    errors.push(format!("window count {count}: {}", problem.message));
                    continue;
                }
                let Some(assignments) = response.assignments else {
                    errors.push(format!("window count {count}: missing assignments"));
                    continue;
                };
                if assignments.len() != count {
                    errors.push(format!(
                        "window count {count}: expected {count} assignments, got {}",
                        assignments.len()
                    ));
                } else if assignments.values().any(|f| {
                    !f.x.is_finite()
                        || !f.y.is_finite()
                        || !f.width.is_finite()
                        || !f.height.is_finite()
                        || f.width <= 0.0
                        || f.height <= 0.0
                        || f.x < screen_frame.x
                        || f.y < screen_frame.y
                        || f.x + f.width > screen_frame.x + screen_frame.width
                        || f.y + f.height > screen_frame.y + screen_frame.height
                }) {
                    errors.push(format!(
                        "window count {count}: one or more frames fall outside screen bounds"
                    ));
                } else {
                    checked_counts.push(count);
                }
            }
            Err(error) => {
                errors.push(format!("window count {count}: {error}"));
            }
        }
    }

    LayoutCheckReport {
        ok: errors.is_empty() && checked_counts.len() == 8,
        checked_counts,
        errors,
    }
}

/// Runs `tessera layout new <slug>` headlessly.
fn run_new(slug: &str, json: bool, out: &mut dyn Write) -> Result<(), AppError> {
    let dir = tessera_app::platform::dirs()?.config.join("layouts");
    let path = write_new_layout(&dir, slug)
        .map_err(|error| AppError::with_detail(message_ids::COMMAND, error.to_string()))?;
    if json {
        let line = serde_json::json!({
            "ok": true,
            "path": path.display().to_string(),
        });
        writeln!(out, "{line}")
    } else {
        writeln!(out, "{}", path.display())
    }
    .map_err(|error| AppError::with_detail(message_ids::COMMAND, error.to_string()))
}

/// Runs `tessera layout check <file>` headlessly.
fn run_check(file: &Path, json: bool, out: &mut dyn Write) -> Result<(), AppError> {
    let evaluator = default_evaluator();
    let report = check_layout_file(file, evaluator.as_ref());
    let line = if json {
        serde_json::json!({
            "ok": report.ok,
            "checked_counts": report.checked_counts,
            "errors": report.errors,
        })
        .to_string()
    } else if report.ok {
        format!(
            "OK: {} ({} window counts verified)",
            file.display(),
            report.checked_counts.len()
        )
    } else {
        format!("FAILED: {}", report.errors.join("; "))
    };
    writeln!(out, "{line}")
        .map_err(|error| AppError::with_detail(message_ids::COMMAND, error.to_string()))?;
    if report.ok {
        Ok(())
    } else {
        Err(AppError::with_detail(
            message_ids::COMMAND,
            report.errors.join("; "),
        ))
    }
}

/// Checks `file` when its modification timestamp changes; triggers `on_valid_reload` when valid.
pub fn watch_layout_once(
    file: &Path,
    evaluator: &dyn LayoutEvaluator,
    last_modified: &mut Option<std::time::SystemTime>,
    on_valid_reload: &mut dyn FnMut() -> Result<(), AppError>,
    json: bool,
    out: &mut dyn Write,
) -> Result<bool, AppError> {
    let modified = std::fs::metadata(file)
        .and_then(|meta| meta.modified())
        .map_err(|error| AppError::with_detail(message_ids::COMMAND, error.to_string()))?;
    if *last_modified == Some(modified) {
        return Ok(false);
    }
    *last_modified = Some(modified);

    let report = check_layout_file(file, evaluator);
    let line = if json {
        serde_json::json!({
            "ok": report.ok,
            "checked_counts": report.checked_counts,
            "errors": report.errors,
        })
        .to_string()
    } else if report.ok {
        format!(
            "OK: {} ({} window counts verified)",
            file.display(),
            report.checked_counts.len()
        )
    } else {
        format!("FAILED: {}", report.errors.join("; "))
    };
    writeln!(out, "{line}")
        .map_err(|error| AppError::with_detail(message_ids::COMMAND, error.to_string()))?;
    let _ = out.flush();
    if report.ok {
        on_valid_reload()?;
    }
    Ok(true)
}

/// Runs `tessera layout watch <file>` in a polling loop, reloading the daemon on valid edits.
fn run_watch(file: &Path, json: bool, out: &mut dyn Write) -> Result<(), AppError> {
    let evaluator = default_evaluator();
    let mut last_modified = None;
    loop {
        if let Err(error) = watch_layout_once(
            file,
            evaluator.as_ref(),
            &mut last_modified,
            &mut || {
                let reply = tessera_app::platform::send_control_request(
                    tessera_control::Request::Local(tessera_control::LocalRequest::Reload),
                )?;
                if reply.ok {
                    Ok(())
                } else {
                    Err(AppError::with_detail(
                        message_ids::COMMAND,
                        reply.error.unwrap_or_else(|| "reload failed".to_owned()),
                    ))
                }
            },
            json,
            out,
        ) {
            let _ = writeln!(out, "ERROR: {error}");
            let _ = out.flush();
        }
        const WATCH_POLL_INTERVAL: std::time::Duration = std::time::Duration::from_millis(500);
        std::thread::sleep(WATCH_POLL_INTERVAL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::time::Duration;
    use tessera_protocol::response::{JsFrame, LayoutErrorCode, LayoutProblem, LayoutResponse};
    use tessera_worker::CustomLayoutError;

    struct FakeEvaluator {
        fail_on: Option<usize>,
    }

    impl LayoutEvaluator for FakeEvaluator {
        fn evaluate(
            &self,
            request: LayoutRequest,
            _deadline: Duration,
        ) -> Result<LayoutResponse, CustomLayoutError> {
            if self.fail_on == Some(request.windows.len()) {
                return Ok(LayoutResponse {
                    protocol_version: PROTOCOL_VERSION,
                    assignments: None,
                    state: None,
                    commands: Vec::new(),
                    extends: None,
                    error: Some(LayoutProblem::new(LayoutErrorCode::JsException, "boom")),
                });
            }
            let assignments: BTreeMap<String, JsFrame> = request
                .windows
                .iter()
                .map(|w| {
                    (
                        w.id.clone(),
                        JsFrame {
                            x: request.screen_frame.x,
                            y: request.screen_frame.y,
                            width: request.screen_frame.width,
                            height: request.screen_frame.height,
                            is_main: Some(true),
                            unconstrained_dimension: None,
                        },
                    )
                })
                .collect();
            Ok(LayoutResponse {
                protocol_version: PROTOCOL_VERSION,
                assignments: Some(assignments),
                state: None,
                commands: Vec::new(),
                extends: None,
                error: None,
            })
        }
    }

    #[test]
    fn validates_slugs_and_scaffolds_without_clobbering() {
        assert!(validate_layout_slug("my-grid_2").is_ok());
        assert!(validate_layout_slug("../escape").is_err());
        assert!(validate_layout_slug("BadCase").is_err());

        let dir = tempfile::tempdir().unwrap();
        let created = write_new_layout(dir.path(), "my-grid").unwrap();
        assert!(created.ends_with("my-grid.js"));
        let contents = std::fs::read_to_string(&created).unwrap();
        assert!(contents.contains("getFrameAssignments"));
        assert!(write_new_layout(dir.path(), "my-grid").is_err());
    }

    #[test]
    fn check_layout_file_verifies_counts_one_through_eight() {
        let dir = tempfile::tempdir().unwrap();
        let path = write_new_layout(dir.path(), "sample").unwrap();

        let ok_report = check_layout_file(&path, &FakeEvaluator { fail_on: None });
        assert!(ok_report.ok);
        assert_eq!(ok_report.checked_counts, vec![1, 2, 3, 4, 5, 6, 7, 8]);

        let err_report = check_layout_file(&path, &FakeEvaluator { fail_on: Some(3) });
        assert!(!err_report.ok);
        assert!(
            err_report
                .errors
                .iter()
                .any(|e| e.contains("window count 3"))
        );
    }

    #[test]
    fn watch_layout_once_validates_and_reloads_only_when_valid() {
        let dir = tempfile::tempdir().unwrap();
        let path = write_new_layout(dir.path(), "watchable").unwrap();
        let mut last_modified = None;
        let mut reloads = 0usize;
        let mut out = Vec::new();

        let changed = watch_layout_once(
            &path,
            &FakeEvaluator { fail_on: None },
            &mut last_modified,
            &mut || {
                reloads += 1;
                Ok(())
            },
            false,
            &mut out,
        )
        .unwrap();
        assert!(changed);
        assert_eq!(reloads, 1);

        // Unchanged mtime skips re-evaluation and reload.
        let changed_again = watch_layout_once(
            &path,
            &FakeEvaluator { fail_on: None },
            &mut last_modified,
            &mut || {
                reloads += 1;
                Ok(())
            },
            false,
            &mut out,
        )
        .unwrap();
        assert!(!changed_again);
        assert_eq!(reloads, 1);

        // Invalid evaluation does not trigger reload.
        last_modified = None;
        watch_layout_once(
            &path,
            &FakeEvaluator { fail_on: Some(2) },
            &mut last_modified,
            &mut || {
                reloads += 1;
                Ok(())
            },
            false,
            &mut out,
        )
        .unwrap();
        assert_eq!(reloads, 1);
    }
}
