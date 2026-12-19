// SPDX-License-Identifier: GPL-3.0-or-later
//! The section and control key, anchor and kind of every searchable control.

use tessera_ui::preferences::navigation::SectionId;

/// One inventoried searchable control.
pub struct Control {
    pub section: SectionId,
    pub key: &'static str,
    pub anchor: &'static str,
    pub kind: Kind,
}

pub const fn control(
    section: SectionId,
    key: &'static str,
    anchor: &'static str,
    kind: Kind,
) -> Control {
    Control {
        section,
        key,
        anchor,
        kind,
    }
}

/// What a control is, whichever look draws it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Switch,
    Choice,
    Entry,
    Number,
    Button,
    /// A read-only, selectable fact.
    Label,
    /// A list of rows the reader edits in place.
    List,
    /// A box of rows the tab fills.
    Container,
}
