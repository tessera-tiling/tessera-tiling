// SPDX-License-Identifier: GPL-3.0-or-later
//! Neutral-geometry translation for the opt-in iced provider.

use tessera_ui::toolkit::{
    component::Look,
    design_values::DesignValues,
    layout::{ShellFrame, TranslationTable},
    names::{ControlSize, Measure, Spacing, Text},
};

/// The Tessera translation for the opt-in iced preset.
#[derive(Clone, Copy, Debug, Default)]
pub struct IcedTable;

impl TranslationTable for IcedTable {
    fn spacing(&self, name: Spacing) -> u32 {
        DesignValues::spacing(name)
    }

    fn control_size(&self, name: ControlSize) -> u32 {
        DesignValues::control_size(name)
    }

    fn text(&self, name: Text) -> u32 {
        DesignValues::text(name)
    }

    fn metric(&self, name: Measure) -> u32 {
        match name {
            Measure::HeaderGap => 4,
            Measure::GroupTitleBand => 32,
            Measure::NavRowHeight | Measure::TitlebarHeight => 34,
            Measure::NavIconSize => 18,
            Measure::SearchHeight => 36,
            // iced has no colour picker: the control is a field that shows the whole code.
            Measure::SwatchWidth => 96,
            Measure::SearchResultRows => 8,
            Measure::RadioTitleInset => 25,
            _ => DesignValues::metric(name).expect("remaining measures are core-owned"),
        }
    }

    fn rule_row_step(&self) -> u32 {
        self.metric(Measure::RuleRowMinHeight) + self.metric(Measure::Hairline)
    }

    fn one_control(&self, _look: Look) -> bool {
        false
    }

    fn row_cards(&self) -> bool {
        false
    }

    fn page_head_in_list(&self) -> bool {
        true
    }

    fn shell_frame(&self, role: ShellFrame) -> u32 {
        match role {
            // The `.page` block padding of the prototype: the page space names the wider
            // side padding, so the block padding says its own value.
            ShellFrame::PageBlock => 22,
            ShellFrame::TreeGap => self.spacing(Spacing::Tight),
            ShellFrame::SelectorMargin | ShellFrame::SelectorHeight => 0,
        }
    }
}

/// [`IcedTable`] with the sidebar column of an open window, as wide as
/// [`sidebar_width`](tessera_ui::toolkit::layout::sidebar_width) gives it.
#[derive(Clone, Copy, Debug)]
pub struct IcedWindowTable {
    pub sidebar: u32,
}

impl TranslationTable for IcedWindowTable {
    fn spacing(&self, name: Spacing) -> u32 {
        IcedTable.spacing(name)
    }

    fn control_size(&self, name: ControlSize) -> u32 {
        IcedTable.control_size(name)
    }

    fn text(&self, name: Text) -> u32 {
        IcedTable.text(name)
    }

    fn metric(&self, name: Measure) -> u32 {
        match name {
            Measure::SidebarWidth => self.sidebar,
            _ => IcedTable.metric(name),
        }
    }

    fn rule_row_step(&self) -> u32 {
        IcedTable.rule_row_step()
    }

    fn one_control(&self, look: Look) -> bool {
        IcedTable.one_control(look)
    }

    fn row_cards(&self) -> bool {
        IcedTable.row_cards()
    }

    fn page_head_in_list(&self) -> bool {
        IcedTable.page_head_in_list()
    }

    fn shell_frame(&self, role: ShellFrame) -> u32 {
        IcedTable.shell_frame(role)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iced_geometry_follows_the_effective_prototype_and_shared_policy() {
        let table = IcedTable;
        assert_eq!(table.metric(Measure::HeaderGap), 4);
        assert_eq!(table.metric(Measure::SliderNarrowWidth), 150);
        assert_eq!(table.metric(Measure::GroupTitleBand), 32);
        assert_eq!(table.metric(Measure::NavRowHeight), 34);
        assert_eq!(table.metric(Measure::NavIconSize), 18);
        assert_eq!(table.metric(Measure::SearchHeight), 36);
        assert_eq!(table.metric(Measure::TitlebarHeight), 34);
        assert_eq!(table.metric(Measure::SearchResultRows), 8);
        assert_eq!(
            table.control_size(ControlSize::Regular),
            DesignValues::control_size(ControlSize::Regular)
        );
        assert_eq!(table.text(Text::Body), DesignValues::text(Text::Body));
    }
}
