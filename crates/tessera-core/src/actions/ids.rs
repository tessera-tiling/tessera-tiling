// SPDX-License-Identifier: GPL-3.0-or-later
//! Canonical action ids, one constant per fixed action.
//!
//! This module is the single home of the action vocabulary. The table below
//! is written with these constants, and the crates that spell an action id
//! (the backend shortcut table, the preferences rows) use them too, so an id
//! cannot drift between the crate that defines the command and the crate that
//! binds it to a key.
//!
//! The numbered families (`focus-screen-N`, `throw-screen-N`,
//! `swap-screen-N`, `throw-space-N`) are not listed here: they are built from
//! a prefix and an index, and `parse_indexed` is their canonical form.
/// `scope-all-outputs`.
pub const SCOPE_ALL_OUTPUTS: &str = "scope-all-outputs";
/// `scope-focused-output`.
pub const SCOPE_FOCUSED_OUTPUT: &str = "scope-focused-output";
/// `scope-focused-screen`, the historical spelling of
/// [`SCOPE_FOCUSED_OUTPUT`].
pub const SCOPE_FOCUSED_SCREEN: &str = "scope-focused-screen";
/// `arrangement-shared`.
pub const ARRANGEMENT_SHARED: &str = "arrangement-shared";
/// `arrangement-independent-per-output`.
pub const ARRANGEMENT_INDEPENDENT_PER_OUTPUT: &str = "arrangement-independent-per-output";

/// `select-tall-layout`, the shortcut that selects the tall layout.
pub const SELECT_TALL_LAYOUT: &str = "select-tall-layout";
/// `select-wide-layout`, the shortcut that selects the wide layout.
pub const SELECT_WIDE_LAYOUT: &str = "select-wide-layout";
/// `select-maximized-layout`, the shortcut that selects the maximized
/// layout.
pub const SELECT_MAXIMIZED_LAYOUT: &str = "select-maximized-layout";
/// `select-column-layout`, the shortcut that selects the column layout.
pub const SELECT_COLUMN_LAYOUT: &str = "select-column-layout";

/// Prefix of the layout selection family: `select-<layout-key>-layout`.
pub const SELECT_LAYOUT_PREFIX: &str = "select-";
/// Suffix of the layout selection family: `select-<layout-key>-layout`.
pub const SELECT_LAYOUT_SUFFIX: &str = "-layout";

with_fixed_actions!(emit_ids);
