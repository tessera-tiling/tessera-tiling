// SPDX-License-Identifier: GPL-3.0-or-later
//! AppKit, Qt and iced need their event loop on the process main thread.
use tessera_app::{StartupMode, platform};

mod scenario;

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("notice_card_focus_live") => scenario::run(true),
        Some("notice_buttons_live") => scenario::run(false),
        _ => panic!("choose notice_card_focus_live or notice_buttons_live in an isolated desktop"),
    }
}
