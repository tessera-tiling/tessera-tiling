// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "macos")]

#[path = "macos/macos_about_facts_no_ax_reads.rs"]
mod macos_about_facts_no_ax_reads;
#[path = "macos/macos_monitor_hotplug.rs"]
mod macos_monitor_hotplug;
#[path = "macos/macos_rule_save_open_windows.rs"]
mod macos_rule_save_open_windows;
#[path = "macos/macos_unreadable_windows_warning.rs"]
mod macos_unreadable_windows_warning;
#[path = "macos/no_screen_recording.rs"]
mod no_screen_recording;
#[path = "macos/windows_changed_notifies_ui.rs"]
mod windows_changed_notifies_ui;
