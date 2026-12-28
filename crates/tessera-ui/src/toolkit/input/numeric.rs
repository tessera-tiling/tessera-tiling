// SPDX-License-Identifier: GPL-3.0-or-later
//! Decisions for number boxes, sliders, and activation-only entries.
use crate::preferences::edit::Edit;

pub const SLIDER_STEP: i32 = 1;
pub const SLIDER_SNAPS: bool = true;

pub fn entry_text(activated: bool, text: impl FnOnce() -> String) -> Option<Edit> {
    activated.then(|| Edit::Text(text()))
}

pub fn refused_draft(text: &str) -> bool {
    !text.is_empty() && text.parse::<u32>().is_err()
}

pub fn confirmed_number_text(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

pub fn scroll_over_slider(value: f64, lower: f64, upper: f64, page_size: f64, delta: f64) -> f64 {
    let target = value + delta * page_size.powf(2.0 / 3.0);
    target.clamp(lower, (upper - page_size).max(lower))
}

pub const fn main_count_width(detail_width: f64) -> f64 {
    detail_width / 2.0
}

pub const fn commits_slider(pressed: bool) -> bool {
    !pressed
}

pub const fn number_slider_visible(in_fold: bool) -> bool {
    !in_fold
}
