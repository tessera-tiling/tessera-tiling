// SPDX-License-Identifier: GPL-3.0-or-later
//! Behaviour of the preferences style rules, palette and picture through the toolkit's hidden
//! module paths, split out of `src/`. The paint tests need a display and are `#[ignore]`d.
#![cfg(target_os = "linux")]

mod named_colors;
mod palette;
mod palette_b;
mod palette_c;
mod picture;
mod rules;
mod scheme;
mod segmented_search;
mod support;
mod xfce_links;
