// SPDX-License-Identifier: GPL-3.0-or-later
//! The search box over the navigation, with the hint of its shortcut.

use super::*;

impl PreferencesWindow {
    pub(crate) fn search_box(
        &self,
        context: &mut ViewContext<Self>,
        announcer: &ElementRef<AutoSuggestBox>,
    ) -> View {
        let field = AutoSuggestBox::new()
            .element_ref(announcer)
            .placeholder_text(self.app.search_placeholder())
            .text(self.app.search_query())
            .items_source(
                self.app
                    .search_suggestions()
                    .into_iter()
                    .map(|hit| hit.label),
            )
            .on_text_changed(context.callback(|text: Rc<str>| Message::Search(text.to_string())));
        // shortcut: the capsule is only shown, the reactor has no accelerator for the K key,
        // upgrade when it has.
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
        let dark = WindowsEnvironmentAppearance::default().color_scheme() == ColorScheme::Dark;
        let ink = Win32Translation::color(
            ColorSpec::role(tessera_ui::toolkit::names::Color::SecondaryText),
            dark,
        );
        let capsule = Border::new()
            .horizontal_alignment(HorizontalAlignment::Right)
            .vertical_alignment(VerticalAlignment::Center)
            .margin(Thickness::new(0.0, 0.0, f64::from(keycap.gap) * 2.0, 0.0))
            .padding(Thickness::xy(
                f64::from(keycap.shape.padding_inline),
                f64::from(keycap.shape.padding_block),
            ))
            .corner_radius(f64::from(keycap.shape.radius))
            .border_thickness(Thickness::uniform(f64::from(keycap.shape.border_width)))
            .border_brush(ThemeBrush::CardStroke)
            .background(ThemeBrush::CardBackground)
            .content(
                TextBlock::new()
                    .text(shortcut)
                    .font_size(14.0 * f64::from(keycap.text_percent) / 100.0)
                    .font_weight(FontWeight::new(keycap.weight.css()).unwrap_or(FontWeight::NORMAL))
                    .foreground(Color::rgb(ink as u8, (ink >> 8) as u8, (ink >> 16) as u8)),
            );
        children.push(KeyedView::new("shortcut", capsule));
        Grid::new().keyed_children(children).into()
    }
}
