// SPDX-License-Identifier: Elastic-2.0
//! The typed custom-layout failure and its localizable category.

use tessera_app::AppError;
use tessera_i18n::{Localizer, Message};
use tessera_worker::CustomLayoutError;

/// Protocol-neutral categories for failures while evaluating a custom layout.
///
/// The worker's diagnostic prose never becomes the user-facing text: each category
/// has its own catalog message.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CustomLayoutErrorCode {
    InvalidRequest,
    ProtocolVersion,
    JavaScript,
    InvalidGeometry,
    DeadlineExceeded,
    UnsupportedOperation,
    Internal,
    SandboxUnavailable,
}

impl CustomLayoutErrorCode {
    /// The catalog message of the category.
    pub const fn message(self) -> Message {
        use crate::i18n::ids;
        match self {
            Self::InvalidRequest => ids::ERROR_CUSTOM_LAYOUT_INVALID_REQUEST,
            Self::ProtocolVersion => ids::ERROR_CUSTOM_LAYOUT_PROTOCOL_VERSION,
            Self::JavaScript => ids::ERROR_CUSTOM_LAYOUT_JS_EXCEPTION,
            Self::InvalidGeometry => ids::ERROR_CUSTOM_LAYOUT_INVALID_GEOMETRY,
            Self::DeadlineExceeded => ids::ERROR_CUSTOM_LAYOUT_TIMEOUT,
            Self::UnsupportedOperation => ids::ERROR_CUSTOM_LAYOUT_UNSUPPORTED_OPERATION,
            Self::Internal => ids::ERROR_CUSTOM_LAYOUT_INTERNAL,
            Self::SandboxUnavailable => ids::ERROR_CUSTOM_LAYOUT_SANDBOX_UNAVAILABLE,
        }
    }
}

/// A diagnostic this crate words itself: a catalog id and its Fluent arguments, no prose.
/// Whoever shows the failure renders it with its own localizer, so the context speaks the
/// language in force then, not the one of the thread that built the failure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiagnosticMessage {
    pub id: &'static str,
    pub args: Vec<(&'static str, String)>,
}

impl DiagnosticMessage {
    pub(super) fn new(id: &'static str, args: Vec<(&'static str, String)>) -> Self {
        Self { id, args }
    }

    fn render(&self, localizer: &Localizer) -> String {
        localizer.text_with_pairs(self.id, &self.args)
    }
}

/// A typed custom-layout failure: a localizable category plus a diagnostic, which is
/// context only and never the user-facing explanation. The diagnostic is the raw text of
/// the worker or the system, or, when this crate words it, a [`DiagnosticMessage`] that
/// takes its place (and leaves `diagnostic` empty).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CustomLayoutFailure {
    pub code: CustomLayoutErrorCode,
    pub diagnostic: String,
    pub message: Option<DiagnosticMessage>,
}

impl CustomLayoutFailure {
    /// A failure whose context is `diagnostic`, the raw text of the worker or the system.
    pub fn raw(code: CustomLayoutErrorCode, diagnostic: impl Into<String>) -> Self {
        Self {
            code,
            diagnostic: diagnostic.into(),
            message: None,
        }
    }

    /// A failure whose context is the catalog message `id` with `args`.
    pub(super) fn worded(
        code: CustomLayoutErrorCode,
        id: &'static str,
        args: Vec<(&'static str, String)>,
    ) -> Self {
        Self {
            code,
            diagnostic: String::new(),
            message: Some(DiagnosticMessage::new(id, args)),
        }
    }

    pub fn render(&self, localizer: &Localizer) -> String {
        match &self.message {
            Some(message) => {
                custom_layout_error_message(localizer, self.code, &message.render(localizer))
            }
            None => custom_layout_error_message(localizer, self.code, &self.diagnostic),
        }
    }
}

impl From<CustomLayoutError> for CustomLayoutFailure {
    fn from(error: CustomLayoutError) -> Self {
        let code = match &error {
            CustomLayoutError::ProtocolVersion { .. } => CustomLayoutErrorCode::ProtocolVersion,
            CustomLayoutError::InvalidRequest(_) => CustomLayoutErrorCode::InvalidRequest,
            CustomLayoutError::DeadlineExceeded { deadline } if deadline.is_zero() => {
                CustomLayoutErrorCode::InvalidRequest
            }
            CustomLayoutError::DeadlineExceeded { .. } => CustomLayoutErrorCode::DeadlineExceeded,
            CustomLayoutError::Js { .. } => CustomLayoutErrorCode::JavaScript,
            CustomLayoutError::InvalidGeometry { .. } => CustomLayoutErrorCode::InvalidGeometry,
            CustomLayoutError::Unsupported(_) => CustomLayoutErrorCode::UnsupportedOperation,
            CustomLayoutError::SandboxUnavailable(_) => CustomLayoutErrorCode::SandboxUnavailable,
            CustomLayoutError::Transport(_) | CustomLayoutError::WorkerFailed(_) => {
                CustomLayoutErrorCode::Internal
            }
        };
        Self {
            code,
            diagnostic: error.to_string(),
            message: None,
        }
    }
}

/// Rendered when it is shown, so the category speaks the language in force then.
impl From<CustomLayoutFailure> for AppError {
    fn from(failure: CustomLayoutFailure) -> Self {
        let message = failure.code.message();
        match tessera_worker::sanitize_diagnostic(&failure.diagnostic) {
            diagnostic if diagnostic.is_empty() => Self::new(message),
            diagnostic => Self::with_detail(message, diagnostic),
        }
    }
}

/// Presents a custom-layout failure in localized prose while retaining its
/// detail only as diagnostic context (never as the user-facing explanation).
pub fn custom_layout_error_message(
    localizer: &Localizer,
    code: CustomLayoutErrorCode,
    diagnostic: &str,
) -> String {
    let message = localizer.text(code.message().as_str());
    let sanitized = tessera_worker::sanitize_diagnostic(diagnostic);
    if sanitized.is_empty() {
        message
    } else {
        format!("{message} ({sanitized})")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_layout_error_message_sanitizes_control_chars_and_truncates() {
        crate::i18n::register();
        let localizer = Localizer::with_locale("en");
        // Normal short error stays unmodified
        let normal = custom_layout_error_message(
            &localizer,
            CustomLayoutErrorCode::JavaScript,
            "syntax error at line 1",
        );
        assert!(normal.ends_with("(syntax error at line 1)"));

        // ESC, newline, BEL, control chars are dropped
        let with_ctrl = custom_layout_error_message(
            &localizer,
            CustomLayoutErrorCode::JavaScript,
            "\u{0007}\u{001b}[2JFAKE\nerror",
        );
        assert!(with_ctrl.ends_with("([2JFAKEerror)"));
        assert!(!with_ctrl.contains('\u{0007}'));
        assert!(!with_ctrl.contains('\u{001b}'));
        assert!(!with_ctrl.contains('\n'));

        // U+2028/2029 (Pango line breaks), BiDi overrides/isolates and zero-width
        // marks forge lines or reverse the text just like a newline does.
        let with_format = custom_layout_error_message(
            &localizer,
            CustomLayoutErrorCode::JavaScript,
            "a\u{2028}b\u{2029}c\u{202E}d\u{2066}e\u{200B}f\u{FEFF}g",
        );
        assert!(with_format.ends_with("(abcdefg)"));

        // 3 MiB string is truncated to 240 chars plus ellipsis
        let huge = "x".repeat(3 * 1024 * 1024);
        let with_huge =
            custom_layout_error_message(&localizer, CustomLayoutErrorCode::JavaScript, &huge);
        let expected_suffix = format!("({})", "x".repeat(240) + "…");
        assert!(with_huge.ends_with(&expected_suffix));
    }

    #[test]
    fn a_zero_deadline_maps_to_invalid_request_not_timeout() {
        crate::i18n::register();
        let localizer = Localizer::with_locale("en");
        let failure = CustomLayoutFailure::from(CustomLayoutError::DeadlineExceeded {
            deadline: std::time::Duration::ZERO,
        });
        assert_eq!(failure.code, CustomLayoutErrorCode::InvalidRequest);
        let rendered = failure.render(&localizer);
        assert!(rendered.contains("no execution time"), "{rendered}");
        assert!(!rendered.contains("exceeded"), "{rendered}");
    }
}
