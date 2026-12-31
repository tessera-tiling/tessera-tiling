// SPDX-License-Identifier: GPL-3.0-or-later
//! The search box over the navigation, with the hint of its shortcut and what a search without
//! results says.

use super::*;
use crate::WinUiTranslation;
use tessera_ui::toolkit::layout::{Hang, LayoutSpec};

impl PreferencesWindow {
    /// The field, and under it the message and the button of a search without results: the list
    /// of the field opens only with results.
    pub(crate) fn search_box(
        &self,
        context: &mut ViewContext<Self>,
        announcer: &ElementRef<AutoSuggestBox>,
        compact: bool,
    ) -> View {
        let mut parts = vec![KeyedView::new(
            "search-field",
            self.search_field(context, announcer),
        )];
        if self.app.search_suggestions().is_empty() {
            let localizer = self.app.localizer();
            parts.extend(self.app.search_messages().iter().map(|node| {
                KeyedView::new(
                    node.id.to_string(),
                    crate::peers::tree::render(node, &localizer, context, compact),
                )
            }));
        }
        let gap = match LayoutSpec::of(NodeKind::SearchPopup).hang {
            Some(Hang::Below { gap, .. }) => WinUiTranslation::default().spacing(gap),
            _ => 0,
        };
        StackPanel::new()
            .spacing(f64::from(gap))
            .keyed_children(parts)
            .into()
    }

    fn search_field(
        &self,
        context: &mut ViewContext<Self>,
        announcer: &ElementRef<AutoSuggestBox>,
    ) -> View {
        let mut lines: Vec<String> = self
            .app
            .search_suggestions()
            .into_iter()
            .map(|hit| hit.label)
            .collect();
        lines.extend(self.app.search_note());
        let marked = self.marked.as_ref().filter(|line| lines.contains(line));
        let field = AutoSuggestBox::new()
            .element_ref(announcer)
            .placeholder_text(self.app.search_placeholder())
            .text(marked.cloned().unwrap_or_else(|| self.app.search_query()))
            .items_source(lines)
            .on_text_changed(context.callback(|text: Rc<str>| Message::Search(text.to_string())))
            .on_query_submitted(
                context.callback(|text: Rc<str>| Message::SearchSubmitted(text.to_string())),
            );
        let mut children = vec![KeyedView::new(
            "field",
            Border::new()
                .content(field)
                .on_got_focus(context.callback(|_| Message::FieldFocus(true)))
                .on_lost_focus(context.callback(|_| Message::FieldFocus(false))),
        )];
        let Some(shortcut) = self.app.search_shortcut_hint() else {
            return Grid::new().keyed_children(children).into();
        };
        let keycap = DrawnValues::for_design(Design::Windows).sidebar_keycap;
        let (right, font_size) =
            tessera_ui::preferences::navigation::SearchPresentation::capsule_geometry(
                keycap.gap,
                keycap.text_percent,
            );
        let dark = WindowsEnvironmentAppearance::default().color_scheme() == ColorScheme::Dark;
        let ink = crate::peers::tree::ink(
            ColorSpec::role(tessera_ui::toolkit::names::Color::SecondaryText),
            dark,
        );
        let capsule = Border::new()
            .horizontal_alignment(HorizontalAlignment::Right)
            .vertical_alignment(VerticalAlignment::Center)
            .margin(Thickness::new(0.0, 0.0, right, 0.0))
            .padding(Thickness::xy(
                f64::from(keycap.shape.padding_inline),
                f64::from(keycap.shape.padding_block),
            ))
            .corner_radius(f64::from(keycap.shape.radius))
            .border_thickness(Thickness::uniform(f64::from(keycap.shape.border_width)))
            .border_brush(crate::peers::tree::card_stroke())
            .background(crate::peers::tree::cap_face(keycap))
            .content(
                TextBlock::new()
                    .text(shortcut)
                    .font_size(font_size)
                    .font_weight(FontWeight::new(keycap.weight.css()).unwrap_or(FontWeight::NORMAL))
                    .foreground(ink),
            );
        children.push(KeyedView::new("shortcut", capsule));
        Grid::new().keyed_children(children).into()
    }
}
