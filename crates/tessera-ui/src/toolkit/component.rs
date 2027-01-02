// SPDX-License-Identifier: GPL-3.0-or-later
//! The tree every surface builds: nodes with a kind, a catalog text reference and an
//! accessibility role. A node carries no text of its own.

use std::collections::{HashMap, HashSet};

use tessera_core::layout::{LayoutId, LayoutOptions};
use tessera_i18n::{FluentArgs, Localizer, Message};

use super::app_glyph::AppGlyph;
use super::id::{NodeId, Surface};
use super::layout::{Align, LayoutSpec, SizeRule, TranslationTable, body_shown, shown};
use super::names::{Color, ControlSize, DrawnText, Measure, Spacing};
use crate::preferences::Margins;
use crate::preferences::diagram::DiagramGeometry;
use crate::preferences::navigation::SectionId;
use crate::preview::{PreviewRect, SpacingStyle, main_pane_ratio_fraction};

mod focus;
mod kinds;
mod look;
mod node;
mod preview;
pub mod settings;
mod text;
mod tree;
pub use kinds::*;
pub use look::*;
pub use node::*;
pub use preview::*;
pub use text::*;
pub use tree::*;

/// The accepted colour for a swatch, or none while its text is invalid.
pub fn color_swatch(value: &str) -> Option<&str> {
    tessera_settings::parse_hex_rgb(value).map(|_| value)
}

#[cfg(test)]
mod tests {
    use super::CardPosition;
    use crate::toolkit::id::{NodeId, Surface};

    #[test]
    fn swatch_shows_only_complete_srgb_values() {
        use super::color_swatch;
        for (value, expected) in [
            ("#12aBcD", Some("#12aBcD")),
            ("#000000", Some("#000000")),
            ("", None),
            ("#fff", None),
            ("123456", None),
            ("#12345g", None),
            ("#12345678", None),
        ] {
            assert_eq!(color_swatch(value), expected, "{value}");
        }
    }

    #[test]
    fn qt_shows_a_command_or_a_disabled_text_field_as_read_only() {
        use super::{Look, NodeKind, qt_read_only_command};

        assert!(qt_read_only_command(NodeKind::Info, Look::Command, true));
        assert!(qt_read_only_command(
            NodeKind::TextField,
            Look::Plain,
            false
        ));
        assert!(qt_read_only_command(NodeKind::Entry, Look::Plain, false));
        assert!(!qt_read_only_command(NodeKind::Entry, Look::Plain, true));
        assert!(!qt_read_only_command(NodeKind::Switch, Look::Plain, false));
    }

    #[test]
    fn qt_enabled_text_controls_stay_editable_even_with_command_look() {
        use super::{Look, NodeKind, qt_read_only_command};

        for kind in [NodeKind::Entry, NodeKind::TextField] {
            assert!(!qt_read_only_command(kind, Look::Command, true), "{kind:?}");
            assert!(qt_read_only_command(kind, Look::Command, false), "{kind:?}");
        }
    }

    #[test]
    fn qt_row_metadata_disables_commands_and_disabled_controls() {
        use super::{Look, NodeKind, TreeNode, qt_row_control_enabled};

        let mut entry = TreeNode::new(NodeId::root(Surface::Preferences), NodeKind::Entry);
        for (look, enabled, expected) in [
            (Look::Plain, true, true),
            (Look::Plain, false, false),
            (Look::Command, true, false),
            (Look::Command, false, false),
        ] {
            entry.look = look;
            entry.enabled = enabled;
            assert_eq!(qt_row_control_enabled(&entry), expected, "{look:?}");
        }
    }

    #[test]
    fn gtk_heading_is_ellipsized_and_its_page_title_is_not_painted() {
        use super::{HeadingLevel, gtk_info_heading};
        use crate::toolkit::names::Text;

        let page = gtk_info_heading(Some(HeadingLevel::One), None, false, true).unwrap();
        assert!(!page.visible);
        assert!(page.ellipsize_end);
        let group = gtk_info_heading(None, Some(Text::Heading), false, false).unwrap();
        assert!(group.visible);
        assert!(group.ellipsize_end);
        assert!(gtk_info_heading(None, Some(Text::Heading), true, false).is_none());
    }

    /// A row is named by where it sits in the card that holds it, and by nothing else.
    #[test]
    fn a_row_is_only_first_middle_or_last_in_the_card_that_holds_it() {
        let card = NodeId::root(Surface::Secondary);
        let one = [card.child("a")];
        let three = [card.child("a"), card.child("b"), card.child("c")];
        assert_eq!(CardPosition::of(&one, &one[0]), Some(CardPosition::Only));
        assert_eq!(
            CardPosition::of(&three, &three[0]),
            Some(CardPosition::First)
        );
        assert_eq!(
            CardPosition::of(&three, &three[1]),
            Some(CardPosition::Middle)
        );
        assert_eq!(
            CardPosition::of(&three, &three[2]),
            Some(CardPosition::Last)
        );
        assert_eq!(CardPosition::of(&three, &card.child("elsewhere")), None);
        assert_eq!(CardPosition::Only.as_str(), "only");
        assert_eq!(CardPosition::Last.as_str(), "last");
    }
}
