// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::wiring::session_helpers::settle_tracing;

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

/// What `run` logs at debug level, one entry per line.
fn logged(run: impl FnOnce(&Localizer)) -> Vec<String> {
    settle_tracing();
    let buffer = Captured::default();
    let writer = buffer.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_max_level(tracing::Level::DEBUG)
        .with_writer(move || writer.clone())
        .finish();
    let localizer = Localizer::with_locale("en");
    tracing::subscriber::with_default(subscriber, || run(&localizer));
    String::from_utf8(buffer.0.lock().unwrap().clone())
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect()
}

fn rect(x: i32) -> Rect {
    Rect::new(x, 0, 800, 600).unwrap()
}

#[test]
fn relayout_causes_are_summarised_once_per_second() {
    let start = Instant::now();
    let lines = logged(|localizer| {
        let mut probe = FeedbackProbe::default();
        let (one, two) = (OutputId::new(1), OutputId::new(2));
        for ms in [0, 100, 200] {
            probe.relayout(
                localizer,
                one,
                RelayoutCause::WindowTopology,
                start + Duration::from_millis(ms),
            );
        }
        probe.relayout(
            localizer,
            one,
            RelayoutCause::Snapshot,
            start + Duration::from_millis(300),
        );
        probe.relayout(
            localizer,
            two,
            RelayoutCause::WindowTopology,
            start + Duration::from_millis(400),
        );
        probe.flush_due(localizer, start + Duration::from_millis(999));
        probe.flush_due(localizer, start + RELAYOUT_SECOND);
        probe.flush_due(localizer, start + RELAYOUT_SECOND * 3);
    });
    assert_eq!(lines.len(), 2, "{lines:#?}");
    assert!(lines[0].contains("output=1"), "{lines:#?}");
    assert!(
        lines[0].contains("causes=snapshot=1 window-topology=3"),
        "{lines:#?}"
    );
    assert!(lines[1].contains("output=2"), "{lines:#?}");
    assert!(lines[1].contains("causes=window-topology=1"), "{lines:#?}");
    assert!(
        lines[0].contains("relayout causes in the last second"),
        "{lines:#?}"
    );
}

#[test]
fn output_change_under_unsatisfied_frame_order_is_logged() {
    let window = WindowId::new(7);
    let outputs = (OutputId::new(1), OutputId::new(2));
    let lines = logged(|localizer| {
        FeedbackProbe::output_changed(localizer, window, outputs, Some(rect(0)), Some(rect(0)));
        FeedbackProbe::output_changed(localizer, window, outputs, Some(rect(5)), None);
        FeedbackProbe::output_changed(localizer, window, outputs, Some(rect(5)), Some(rect(0)));
    });
    assert_eq!(lines.len(), 1, "only the unsatisfied order: {lines:#?}");
    for field in [
        "window=7",
        "old_output=1",
        "new_output=2",
        "target=800x600+0+0",
    ] {
        assert!(lines[0].contains(field), "{field}: {lines:#?}");
    }
}

#[test]
fn short_lived_tiled_window_is_logged() {
    let start = Instant::now();
    let lines = logged(|localizer| {
        let mut probe = FeedbackProbe::default();
        probe.admit(WindowId::new(1), start);
        probe.admit(WindowId::new(2), start);
        probe.gone(
            localizer,
            WindowId::new(1),
            start + Duration::from_millis(1500),
        );
        probe.gone(localizer, WindowId::new(2), start + SHORT_LIVED);
        probe.gone(localizer, WindowId::new(3), start);
    });
    assert_eq!(lines.len(), 1, "{lines:#?}");
    assert!(lines[0].contains("window=1"), "{lines:#?}");
    assert!(lines[0].contains("lived_ms=1500"), "{lines:#?}");
}

/// The window ids are the only window facts in the lines: no title, even
/// when a window is named like one of the ids.
#[test]
fn feedback_diagnostics_carry_no_window_title() {
    let start = Instant::now();
    let lines = logged(|localizer| {
        let mut probe = FeedbackProbe::default();
        let window = WindowId::new(9);
        probe.relayout(
            localizer,
            OutputId::new(1),
            RelayoutCause::WindowTopology,
            start,
        );
        probe.flush_due(localizer, start + RELAYOUT_SECOND);
        FeedbackProbe::output_changed(
            localizer,
            window,
            (OutputId::new(1), OutputId::new(2)),
            None,
            Some(rect(0)),
        );
        probe.admit(window, start);
        probe.gone(localizer, window, start);
    });
    assert_eq!(lines.len(), 3, "{lines:#?}");
    for line in &lines {
        assert!(!line.contains("title"), "{line}");
        assert!(line.contains("DEBUG"), "{line}");
    }
}
