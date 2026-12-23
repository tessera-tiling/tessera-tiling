// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(
    clippy::duplicate_mod,
    reason = "each area suite owns its copy of the shared support fixtures"
)]

mod first_frame;
#[path = "geometry.rs"]
mod geometry;
#[path = "geometry_policy.rs"]
mod geometry_policy;
#[path = "layout.rs"]
mod layout;
#[path = "layouts.rs"]
mod layouts;
#[path = "native_layout.rs"]
mod native_layout;
#[path = "overflow.rs"]
mod overflow;
#[path = "resize.rs"]
mod resize;
#[path = "work_area.rs"]
mod work_area;
