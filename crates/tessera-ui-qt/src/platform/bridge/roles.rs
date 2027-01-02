// SPDX-License-Identifier: GPL-3.0-or-later
//! The roles of the sidebar and page models: the id Qt asks for and the name QML reads.

use super::*;

/// Declares a role enum of the page model: the id Qt asks for is the variant's position from
/// `Qt::UserRole`, and the name QML reads sits beside the variant, so a new role takes both
/// or does not compile and no two roles share an id.
macro_rules! roles {
    ($(#[$meta:meta])* $enum:ident { $($(#[$doc:meta])* $variant:ident => $name:literal,)+ }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Eq, PartialEq)]
        #[repr(i32)]
        pub(super) enum $enum {
            $($(#[$doc])* $variant,)+
        }

        impl $enum {
            pub(super) const ALL: [Self; [$(Self::$variant),+].len()] = [$(Self::$variant),+];

            pub(super) fn id(self) -> i32 {
                256 + self as i32
            }

            pub(super) fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => $name,)+
                }
            }

            pub(super) fn from_id(id: i32) -> Option<Self> {
                Self::ALL.into_iter().find(|role| role.id() == id)
            }
        }
    };
}

pub(super) fn roles(names: &[(i32, &str)]) -> QHash<QHashPair_i32_QByteArray> {
    let mut hash = QHash::<QHashPair_i32_QByteArray>::default();
    for (role, name) in names {
        hash.insert(*role, QByteArray::from(*name));
    }
    hash
}

roles! {
    /// A role of the sidebar model, from `Qt::UserRole` up (cxx-qt's `qenum` takes no explicit
    /// values, and the numbers of the roles are Qt's, not an enumeration of ours).
    SectionRole {
        /// The caption of the group the row opens; empty for every other row.
        Caption => "caption",
        /// Whether the line of the untitled last group stands over the row.
        Separator => "separator",
        Title => "title",
        /// The compact chooser label and the row's accessible name.
        Choice => "choice",
        Subtitle => "subtitle",
        Icon => "icon",
        Section => "section",
        Anchor => "anchor",
        Description => "description",
        Badge => "badge",
        BadgeLook => "badgeLook",
        SymbolArt => "symbolArt",
    }
}

roles! {
    /// A role of the page model; the names QML reads carry the prefix `row` (see
    /// `RowDelegate.qml`).
    RowRole {
        Kind => "rowKind",
        NodeId => "rowNodeId",
        Title => "rowTitle",
        Description => "rowDescription",
        Value => "rowValue",
        Swatch => "rowSwatch",
        Options => "rowOptions",
        Selected => "rowSelected",
        Enabled => "rowActive",
        /// Why the control is disabled, in the words of the window; empty while it is enabled.
        DisabledReason => "rowDisabledReason",
        Error => "rowError",
        From => "rowFrom",
        To => "rowTo",
        /// The shapes of the picture beside a switch, as JSON; empty when it has none.
        DiagramShapes => "rowDiagram",
        /// The sentence a screen reader speaks for the picture, translated; empty when none.
        DiagramName => "rowDiagramName",
        /// The localized unit written after a number or entry field (`px`); empty when none.
        Unit => "rowUnit",
        /// The widest the box of the row grows, as the measure name `Ui.measure` reads
        /// (`valuewidth`); empty while the box takes the width of its row.
        BoxWidth => "rowBoxWidth",
        /// Where the row sits in the card of its group: `only`, `first`, `middle` or `last`;
        /// empty for a heading, which no card holds.
        Card => "rowCard",
        /// The position of the row in the page: its name does not move while a filter or a closed
        /// group leaves rows out.
        Position => "rowPosition",
        /// The help under each option of a radio row, in the order of `Options`; empty when the
        /// options carry none.
        OptionHelp => "rowOptionHelp",
        /// The help line under the pop-up of a choice row: the help of the option it shows; empty
        /// when the row has none.
        PopupHelp => "rowPopupHelp",
        /// The tag at the end of a row that only says something, as JSON: its text and the
        /// measures of its pill; empty when it has none.
        Tag => "rowTag",
        /// Whether the row sits under a collapsible heading (a fold): the form draws it as a card
        /// row, indented.
        InFold => "rowInFold",
        /// The catalog id of the group the row sits in: the page's folds name theirs.
        Group => "rowGroup",
    }
}

#[cfg(test)]
mod row_role_tests {
    use super::super::{RowRole, SectionRole};
    use std::collections::HashSet;

    #[test]
    fn role_names_are_generated_from_the_role_enum() {
        let names: HashSet<&str> = RowRole::ALL.iter().map(|role| role.name()).collect();
        assert_eq!(
            names.len(),
            RowRole::ALL.len(),
            "two row roles share a name"
        );
        for role in RowRole::ALL {
            assert!(role.name().starts_with("row"));
            assert!(RowRole::from_id(role.id()) == Some(role));
        }
        assert!(RowRole::from_id(255).is_none());
    }
    #[test]
    fn section_role_names_are_generated_from_the_role_enum() {
        let names: HashSet<&str> = SectionRole::ALL.iter().map(|role| role.name()).collect();
        assert_eq!(
            names.len(),
            SectionRole::ALL.len(),
            "two section roles share a name"
        );
        for role in SectionRole::ALL {
            assert!(SectionRole::from_id(role.id()) == Some(role));
        }
        assert!(SectionRole::from_id(255).is_none());
    }
}
