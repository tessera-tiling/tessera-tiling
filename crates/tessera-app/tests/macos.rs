// SPDX-License-Identifier: GPL-3.0-or-later
#[cfg(target_os = "macos")]
#[path = "macos/macos_about_facts_no_ax_reads.rs"]
mod macos_about_facts_no_ax_reads;
#[cfg(target_os = "macos")]
#[path = "macos/macos_margins_and_mouse_applied.rs"]
mod macos_margins_and_mouse_applied;
#[cfg(target_os = "macos")]
#[path = "macos/macos_monitor_hotplug.rs"]
mod macos_monitor_hotplug;
#[cfg(target_os = "macos")]
#[path = "macos/macos_permission_grant_windows.rs"]
mod macos_permission_grant_windows;
#[cfg(target_os = "macos")]
#[path = "macos/macos_rule_save_open_windows.rs"]
mod macos_rule_save_open_windows;
#[cfg(target_os = "macos")]
#[path = "macos/macos_unreadable_windows_warning.rs"]
mod macos_unreadable_windows_warning;
#[cfg(target_os = "macos")]
#[path = "macos/windows_changed_notifies_ui.rs"]
mod windows_changed_notifies_ui;
