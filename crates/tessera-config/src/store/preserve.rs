// SPDX-License-Identifier: GPL-3.0-or-later
//! A save edits the file on disk instead of replacing it, so the comments,
//! order and spelling the user wrote survive around the values that changed.
//!
//! The typed model decides what the document says: `encode_config` renders it
//! whole, with no comments. This module decides where that is written. It
//! parses the text on disk with `yaml-edit`, a lossless YAML syntax tree, and
//! changes only the entries whose value differs, so everything else stays
//! byte for byte what it was.
//!
//! Two limits follow from editing at the entry level. A sequence whose value
//! changed is replaced whole, with the comments written inside it, and the
//! comment above a removed entry stays behind. Neither loses a value.
//!
//! A save never falls back to the canonical rendering of the configuration:
//! that would drop the comments, the order and the line endings of the file.
//! What cannot be edited in place fails the save, and the file is left as it
//! is.
mod aliases;
mod carry;
mod edit;
mod find;
mod null_root;
mod rows;

use std::collections::BTreeMap;

use crate::RawValue;

pub(crate) use carry::{carry_over, with_floating_source};

type Entries = BTreeMap<String, RawValue>;
