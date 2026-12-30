// SPDX-License-Identifier: GPL-3.0-or-later
//! The YAML codec: decode a document into an [`AppConfig`] with its
//! diagnostics, and encode a configuration back into a document.
//!
//! The document is parsed once, into a generic [`RawValue`] map that preserves
//! scalar types and nested values (not comments or formatting). The typed
//! [`WireConfig`] that names the keys Tessera decodes is built from that map; the
//! text is parsed into it only when a value does not convert. Additional
//! preferences/bindings are validated through typed
//! views while retaining their values in the source-compatible extension map.
//! Unknown keys get an `error-config-unsupported-key` diagnostic and survive save;
//! retired keys ([`crate::RETIRED_KEYS`]) are dropped without one.
//! Retired layout and shortcut spellings (`retired.rs`) read as their
//! replacements without a diagnostic, and the next save writes the new spelling.

mod decode;
mod diagnostics;
mod encode;
mod retired;
mod visitors;
mod wire;

pub use decode::decode_config;
pub(crate) use decode::{apply_layouts, identity_pattern, rules_for_entry};
pub(crate) use encode::{encode_config, parse, parse_raw};
pub(crate) use retired::{holds_retired_spelling, stored_layout};
pub(crate) use visitors::{opt_small_window_size, opt_u32};
pub(crate) use wire::{FloatingWire, IDENTITY_FIELD_ORDER};
