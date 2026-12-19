// SPDX-License-Identifier: GPL-3.0-or-later
//! A refused `NSPasteboard` write and a failed `CFFileDescriptorCreate` reach the caller as
//! catalog ids, never as translated or fixed English text: the id is the payload, and the
//! caller words it with its own localizer (two languages). The failures are forced through the
//! injected fault port (`with_faults`) on the real `AppKitRuntimeAdapter` paths.
//! `harness = false`: `register_wake` insists on the process main thread, which libtest never
//! gives a test. It opens no window and leaves the user's pasteboard untouched.

#[cfg(target_os = "macos")]
pub fn run() {
    use std::cell::RefCell;
    use std::rc::Rc;

    use tessera_i18n::Localizer;
    use tessera_ui::{Clipboard, Timers, UiRuntimeError, UiRuntimeFailure};
    use tessera_ui_macos::AppKitRuntimeAdapter;
    use tessera_ui_platform_macos::fault::NativeFault;

    let private = crate::common::TestPasteboard::new();
    let faults = Rc::new(crate::common::ScriptedFaults::default());
    let adapter =
        AppKitRuntimeAdapter::with_pasteboard(private.target.clone()).with_faults(faults.clone());
    let mut seen: Vec<String> = Vec::new();
    for requested in ["en", "pt"] {
        let localizer = Localizer::with_locale(requested);
        let locale = localizer.locale();

        faults.fail_next(NativeFault::PasteboardRefused);
        let slot: Rc<RefCell<Option<Result<(), UiRuntimeFailure>>>> = Rc::default();
        let sink = Rc::clone(&slot);
        adapter.copy_to_clipboard(
            "report",
            Box::new(move |result| *sink.borrow_mut() = Some(result)),
        );
        let failure = slot
            .take()
            .expect("the pasteboard answers synchronously")
            .expect_err("the forced refusal is reported, not swallowed");
        assert_eq!(
            failure.message_id,
            tessera_i18n::ids::ERROR_UI_CLIPBOARD_FAILED,
            "{locale}"
        );
        assert_eq!(
            failure.reason, "error-ui-macos-pasteboard-refused",
            "{locale}"
        );
        let shown = failure.text(&localizer);
        assert_ne!(
            shown,
            failure.message_id.as_str(),
            "{locale}: catalog text expected"
        );
        assert!(shown.contains(&failure.reason), "{locale}: {shown}");
        println!("test pasteboard_refusal_is_an_id[{locale}] ... ok");

        faults.fail_next(NativeFault::FileDescriptorCreate);
        let error = adapter
            .register_wake(Box::new(|| true))
            .map(|_| ())
            .expect_err("the forced descriptor failure is reported, not swallowed");
        let UiRuntimeError::Catalog { message_id, .. } = &error else {
            panic!("{locale}: {error:?}");
        };
        assert_eq!(
            message_id.as_str(),
            "error-ui-macos-run-loop-descriptor",
            "{locale}"
        );
        let runtime_shown = error.text(&localizer);
        assert_ne!(
            runtime_shown,
            message_id.as_str(),
            "{locale}: {runtime_shown}"
        );
        println!("test file_descriptor_failure_is_an_id[{locale}] ... ok");
        seen.push(shown);
    }
    // The carried id is the same in every language; only the caller's wording follows its locale.
    assert_ne!(seen[0], seen[1]);
}
