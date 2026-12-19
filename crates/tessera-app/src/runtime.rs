// SPDX-License-Identifier: GPL-3.0-or-later
//! Daemon lifecycle and loop: service-manager notifications, signal intents, the controller tick,
//! when it wakes, HUD and diagnostic reporting, and the panic hook.
//!
//! A panic leaves a line in the log.
//!
//! The default hook prints to standard error, which is `/dev/null` for an app launched from
//! Finder or at login, and the process then exits with status 101 without a word. The hook
//! installed here reports the panic through `tracing`, so it reaches whatever sink
//! [`crate::init_logging`] set up (standard error and, on macOS, the log file).

pub mod daemon;
pub mod hud_controller;
pub mod poller;
pub mod wakeup;

use tessera_i18n::Localizer;

use crate::ProcessLanguage;

/// Logs a panic at `location` with `message` and `backtrace`, in the language of
/// `localizer`.
fn log_panic(thread: &str, location: &str, panic: &str, backtrace: &str, localizer: &Localizer) {
    tracing::error!(
        thread,
        location,
        panic,
        backtrace,
        "{}",
        localizer.text("log-error-app-panic")
    );
}

/// Replaces the panic hook: the panic is logged through `tracing`, in the language
/// `language` holds when it happens. When no subscriber exists (the panic came before
/// [`crate::init_logging`]), the previous hook still prints it.
pub fn install_panic_hook(language: ProcessLanguage) {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let payload = info.payload();
        let message = payload
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
            .unwrap_or("-");
        let location = info.location().map_or_else(
            || "-".to_owned(),
            |at| format!("{}:{}", at.file(), at.line()),
        );
        log_panic(
            std::thread::current().name().unwrap_or("-"),
            &location,
            message,
            &std::backtrace::Backtrace::force_capture().to_string(),
            &language.localizer(),
        );
        if !tracing::dispatcher::has_been_set() {
            previous(info);
        }
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Default)]
    struct Captured(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

    impl std::io::Write for Captured {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    fn logged(log: impl FnOnce()) -> String {
        let buffer = Captured::default();
        let writer = buffer.clone();
        let subscriber = tracing_subscriber::fmt()
            .with_ansi(false)
            .with_writer(move || writer.clone())
            .finish();
        tracing::subscriber::with_default(subscriber, log);
        String::from_utf8(buffer.0.lock().unwrap().clone()).unwrap()
    }

    #[test]
    fn a_panic_is_logged_with_its_place_and_message() {
        let logged = logged(|| {
            log_panic(
                "main",
                "src/x.rs:7",
                "boom",
                "0: frame_zero",
                &Localizer::with_locale("en"),
            );
        });
        for part in [
            "ERROR",
            "src/x.rs:7",
            "boom",
            "internal error",
            "frame_zero",
        ] {
            assert!(logged.contains(part), "{part:?} missing in {logged}");
        }
    }

    #[test]
    fn a_panic_is_worded_in_the_language_it_is_given() {
        let portuguese = Localizer::with_locale("pt-BR");
        let logged = logged(|| log_panic("main", "src/x.rs:7", "boom", "", &portuguese));
        assert!(logged.contains(&portuguese.text("log-error-app-panic")));
        assert!(!logged.contains(&Localizer::with_locale("en").text("log-error-app-panic")));
    }
}
