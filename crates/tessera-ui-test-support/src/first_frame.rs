// SPDX-License-Identifier: GPL-3.0-or-later
//! Reads the frame times that `tessera_ui`'s picture player logs.

use std::fmt::{Debug, Write};

use tracing::field::Field;
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Metadata, Subscriber};

struct FirstFrames<F>(F);

impl<F: Fn(&str) + 'static> Subscriber for FirstFrames<F> {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.target() == "tessera_ui::artwork_first_frame"
    }
    fn event(&self, event: &Event<'_>) {
        let mut line = String::from("first-frame");
        event.record(&mut |field: &Field, value: &dyn Debug| {
            let _ = write!(line, " {field}={value:?}");
        });
        (self.0)(&line);
    }
    fn new_span(&self, _: &Attributes<'_>) -> Id {
        Id::from_u64(1)
    }
    fn record(&self, _: &Id, _: &Record<'_>) {}
    fn record_follows_from(&self, _: &Id, _: &Id) {}
    fn enter(&self, _: &Id) {}
    fn exit(&self, _: &Id) {}
}

/// A subscriber that hands `line` one line per first frame, prepared frame and later resize.
pub fn subscriber(line: impl Fn(&str) + Send + Sync + 'static) -> impl Subscriber + Send + Sync {
    FirstFrames(line)
}

/// Prints those lines of this process on standard error. A preview calls it because a
/// UI plugin has its own copy of `tracing`, so the application's log never holds these lines.
pub fn print() {
    tracing::subscriber::set_global_default(subscriber(|line| eprintln!("{line}")))
        .expect("the preview installs the only subscriber");
}
