// SPDX-License-Identifier: GPL-3.0-or-later
//! The rules page: the list of rules and the edits it takes, the verdict it gives for a
//! window, the areas it groups and the windows it offers to pick.

mod areas;
mod edit;
mod picker;
mod verdict;

#[path = "../common/mod.rs"]
mod common;
use common::rules;
