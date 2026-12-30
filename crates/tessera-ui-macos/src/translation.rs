// SPDX-License-Identifier: GPL-3.0-or-later
//! The SF Symbol of each part the system draws. The core paints every other symbol.

use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::toolkit::component::Symbol;

/// The name of a system image. Only this module makes one, so no peer names an SF Symbol.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct SfSymbol(&'static str);

impl SfSymbol {
    /// The chevron after the title of a button that opens a section.
    pub(crate) const LINK: Self = Self("chevron.right");
    /// The icon of a section whose extension registered none.
    pub(crate) const SECTION: Self = Self("gearshape");

    /// The system image of a symbol the core has no picture for: the mark of a regular
    /// expression, and the icon an extension registered for its section.
    pub(crate) fn of(symbol: Symbol) -> Option<Self> {
        match symbol {
            Symbol::Regex => Some(Self("chevron.left.forwardslash.chevron.right")),
            Symbol::Section(section @ SectionId::Contributed(_)) => {
                tessera_ui::extension::registered_icons()
                    .icon(section.icon_name())
                    .map(|icon| Self(icon.sf_symbol.unwrap_or(icon.name)))
            }
            _ => None,
        }
    }

    pub(crate) const fn name(self) -> &'static str {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preferences::widgets::system_symbol;
    use tessera_ui::toolkit::app_glyph::AppGlyph;

    /// Only a symbol the core has no picture for keeps a system image, and the system has it.
    #[test]
    fn only_native_owned_symbols_have_a_system_image() {
        assert_eq!(SfSymbol::of(Symbol::Section(SectionId::Layouts)), None);
        for glyph in [
            AppGlyph::Browser,
            AppGlyph::Terminal,
            AppGlyph::Editor,
            AppGlyph::Calculator,
            AppGlyph::Folder,
            AppGlyph::Music,
            AppGlyph::Window,
        ] {
            assert_eq!(SfSymbol::of(Symbol::Application(glyph)), None);
        }
        let regex = SfSymbol::of(Symbol::Regex).expect("the regex mark has a system image");
        for symbol in [regex, SfSymbol::LINK, SfSymbol::SECTION] {
            assert!(system_symbol(symbol).is_some(), "{symbol:?} missing");
        }
    }
}
