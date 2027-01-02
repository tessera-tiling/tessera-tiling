// SPDX-License-Identifier: GPL-3.0-or-later
//! Text nodes: styled text, headings, page and group titles, links, notes and tags.

use super::*;

/// The sign before the words of `node`, where the core keeps room for one: only the reason of a
/// refusal, a note with a level's symbol, carries its severity sign. A library draws no sign of
/// its own, or the row measures narrower than it draws.
pub(super) fn sign_of(node: &TreeNode, table: &impl TranslationTable) -> bool {
    tessera_ui::toolkit::layout::sign_room(node.kind, node.symbol, table) > 0
}

pub(super) fn row_text(text: String) -> TextBlock {
    TextBlock::new()
        .text(text)
        .text_wrapping(TextWrapping::Wrap)
        .text_trimming(TextTrimming::CharacterEllipsis)
}

impl Painter<'_, '_> {
    /// The node's text drawn as the core lays it out: the size, weight and ink of its role.
    pub(super) fn styled_text(&self, node: &TreeNode) -> TextBlock {
        let mut block = row_text(self.text(node))
            .font_size(text_size(node))
            .foreground(self.ink(self.child_hint(node).ink.unwrap_or(Role::Text)));
        if let Some(weight) = FontWeight::new(self.child_hint(node).weight.css()) {
            block = block.font_weight(weight);
        }
        with_heading_level(self.capped(block, node), node)
    }

    /// A text the core caps (a name) ends in an ellipsis instead of growing its row.
    fn capped(&self, block: TextBlock, node: &TreeNode) -> TextBlock {
        match self.child_hint(node).lines {
            Some(lines) => block
                .max_lines(i32::from(lines.get()))
                .text_trimming(TextTrimming::CharacterEllipsis),
            None => block,
        }
    }

    /// A line of heading text: wrapped, `size` pixels high, at `weight`, in the text role.
    pub(super) fn heading_text(&self, node: &TreeNode, size: u32, weight: Weight) -> TextBlock {
        let foreground = self.ink(Role::Text);
        if paint::is_page_title(node) {
            tracing::debug!(?foreground, "Preferences page title");
        }
        let mut block = TextBlock::new()
            .text(self.text(node))
            .text_wrapping(TextWrapping::Wrap)
            .font_size(f64::from(size))
            .foreground(foreground);
        if let Some(weight) = FontWeight::new(weight.css()) {
            block = block.font_weight(weight);
        }
        if let Some(level) = node.heading {
            block = block.automation_heading_level(automation_heading(level));
        }
        with_heading_level(self.capped(block, node), node)
    }

    /// The page title: the title size of `Win32Translation` at the page heading weight.
    pub(super) fn page_title(&self, node: &TreeNode) -> TextBlock {
        let drawn = DrawnValues::for_design(Design::Windows);
        self.heading_text(
            node,
            crate::PrefsMetrics::PAGE_TITLE_PX,
            drawn.page_heading_weight,
        )
    }

    /// The title of a group: a body-size line at the group heading weight.
    pub(super) fn group_heading(&self, node: &TreeNode) -> TextBlock {
        let drawn = DrawnValues::for_design(Design::Windows);
        self.heading_text(
            node,
            Win32Translation::FONT_PIXELS,
            drawn.group_heading_weight,
        )
    }

    /// A link: its text, and its symbol's glyph after it (the chevron of a link to a page).
    pub(super) fn link(&self, node: &TreeNode) -> View {
        let mut text = TextBlock::new().text(self.text(node));
        let contrast = crate::platform::theme::contrast().is_some();
        if DrawnValues::windows_link_takes_accent_text(node.enabled, contrast) {
            text = text.foreground(accent_text());
        }
        let mut parts = vec![KeyedView::new("text", text)];
        if let Some(image) = self.symbol(node) {
            parts.push(KeyedView::new("glyph", image));
        }
        let link = HyperlinkButton::new()
            .is_enabled(node.enabled)
            .on_click(self.unit(&node.id, Edit::Press))
            .automation_name(self.spoken(node))
            .automation_help_text(self.help(node))
            .content(
                StackPanel::new()
                    .orientation(Orientation::Horizontal)
                    .spacing(f64::from(DesignValues::LINK_GLYPH_GAP))
                    .keyed_children(parts),
            );
        match &self.focus_button {
            Some((target, reference)) if *target == node.id => link.element_ref(*reference).into(),
            _ => link.into(),
        }
    }

    /// The width of `limit` characters in the font `note` draws `node` in: the core counts in
    /// `ch`, the advance of the digit zero.
    fn line_length(&self, node: &TreeNode, limit: Measure) -> f64 {
        let size = if node.heading.is_some() {
            text_size(node).round() as u32
        } else {
            Win32Translation::FONT_PIXELS
        };
        let zeros = "0".repeat(self.table.metric(limit) as usize);
        let weight = self.child_hint(node).weight.css().into();
        f64::from(text::text_width(&zeros, size, weight))
    }

    pub(super) fn note(&self, node: &TreeNode) -> View {
        if paint::is_page_title(node) {
            return self.page_title(node).into();
        }
        let mut text = TextBlock::new()
            .text(self.text(node))
            .automation_raw(node.decorative)
            .text_wrapping(TextWrapping::Wrap)
            .font_weight(weight(self.child_hint(node).weight))
            .foreground(self.ink(self.child_hint(node).ink.unwrap_or_else(|| note_ink(node))));
        // A heading reads at its role's share of the body font (`.detail h3` at 1.15 em):
        // plain notes keep the default body size.
        if node.heading.is_some() {
            text = text.font_size(text_size(node));
        }
        match self.child_hint(node).size.along(Axis::Horizontal) {
            SizeRule::Metric(measure) => {
                text = text.width(f64::from(self.table.metric(measure)));
            }
            SizeRule::AtLeast(measure) => {
                text = text.min_width(f64::from(self.table.metric(measure)));
            }
            _ => {}
        }
        let centered = matches!(
            child_hints(
                node,
                false,
                &self.table,
                &DrawnValues::for_design(Design::Windows)
            )
            .text_align,
            Align::Center
        );
        if centered {
            text = text.text_alignment(TextAlignment::Center);
        }
        if let Some(limit) = self.child_hint(node).wrap_at {
            text = text.max_width(self.line_length(node, limit));
            // A stretched text under its limit stands in the middle of the room it leaves.
            if !centered {
                text = text.horizontal_alignment(HorizontalAlignment::Left);
            }
        }
        if let Some(level) = node.heading {
            text = text.automation_heading_level(automation_heading(level));
        }
        let text = with_heading_level(self.capped(text, node), node);
        let text: View = match &self.focus_button {
            Some((target, reference)) if *target == node.id => text
                .is_text_selection_enabled(true)
                .element_ref(*reference)
                .into(),
            _ => text.is_text_selection_enabled(node.selectable).into(),
        };
        // The severity sign the core gives a reason stands before its first word, in its ink, in
        // the room the core keeps for it.
        let text: View = match (node.kind == NodeKind::Info || sign_of(node, &self.table))
            .then(|| self.row_symbol(node))
            .flatten()
        {
            Some(sign) => Grid::new()
                .columns([GridLength::Auto, GridLength::Star(1.0)])
                .column_spacing(spacing(&self.table, Some(Spacing::Tight)))
                .keyed_children([
                    KeyedView::new(
                        "sign",
                        sign.vertical_alignment(VerticalAlignment::Top)
                            .grid_column(0),
                    ),
                    KeyedView::new("words", Border::new().grid_column(1).content(text)),
                ])
                .into(),
            None => text,
        };
        // A help line under a radio stands in line with the radio's label.
        let text: View = match self.child_hint(node).note_inset {
            Some(inset) => Border::new()
                .margin(Thickness::new(f64::from(inset), 0.0, 0.0, 0.0))
                .content(text)
                .into(),
            None => text,
        };
        // A status the core tells the reader (a retry answer, a refused write) rides a
        // live region: a TextBlock carries no automation peers of its own, so the spoken
        // name and the live setting sit on the wrapping Border instead.
        if node.live.is_none() {
            return text;
        }
        self.told(node, Border::new()).content(text).into()
    }

    /// `frame` as the live region that the core declares for `node`, if it declares one.
    pub(super) fn told(&self, node: &TreeNode, frame: Border) -> Border {
        let setting = match node.live {
            None => return frame,
            Some(Live::Polite) => AutomationLiveSetting::Polite,
            Some(Live::Assertive) => AutomationLiveSetting::Assertive,
        };
        frame
            .automation_name(self.spoken(node))
            .automation_live_setting(setting)
    }

    /// A tag, the mark of the current card or the pill that names what a rule does: an
    /// outlined pill, or for `.fx` the tinted pill the prototype fills.
    pub(super) fn tag(&self, node: &TreeNode) -> View {
        let paint = tag_paint(node.look, is_dark());
        let values = &paint.values;
        let frame = Border::new()
            .border_thickness(Thickness::uniform(f64::from(paint.border_width)))
            .border_brush(paint.outline)
            .corner_radius(f64::from(values.radius))
            .padding(Thickness::new(
                f64::from(values.padding_inline),
                f64::from(values.padding_block),
                f64::from(values.padding_inline),
                f64::from(values.padding_block),
            ))
            .horizontal_alignment(HorizontalAlignment::Left);
        let frame = frame.vertical_alignment(VerticalAlignment::Center);
        let frame = match paint.fill {
            Some(fill) => frame.background(fill),
            None => frame,
        };
        // A badge of the sidebar speaks the core's words, not its "!".
        let text = match (&node.accessible_name, node.look) {
            (Some(name), Look::NavBadge(_)) => {
                row_text(self.text(node)).automation_name(self.resolve(name))
            }
            _ => row_text(self.text(node)),
        };
        frame
            .content(
                text.font_size(DesignValues::tag_font_size(
                    Win32Translation::FONT_PIXELS,
                    values.text_percent,
                ))
                .font_weight(weight(values.text_weight))
                // A tag whose node asks for the text ink (`.pro-status`) reads as text.
                .foreground(match self.child_hint(node).ink {
                    Some(Role::Text) if matches!(node.look, Look::Tag(_)) => role(Role::Text),
                    _ => paint.ink,
                }),
            )
            .into()
    }

    /// A key the core names, drawn as the shortcut recorder draws its key caps.
    pub(super) fn keycap(&self, node: &TreeNode) -> View {
        let cap = DrawnValues::for_design(Design::Windows).keycap;
        let (padding, radius, border) = keycap_frame(cap);
        let label = key_label(self.text(node)).automation_raw(node.decorative);
        let label = if self.expose_ids {
            label.automation_id(format!("{}#keycap", node.id))
        } else {
            label
        };
        Border::new()
            .padding(padding)
            .corner_radius(radius)
            .border_thickness(border)
            .border_brush(card_stroke())
            .background(cap_face(cap))
            .horizontal_alignment(HorizontalAlignment::Left)
            .vertical_alignment(VerticalAlignment::Center)
            .content(label)
            .into()
    }
}

use tessera_ui::toolkit::component::note_ink;
use tessera_ui::toolkit::names::ColorSpec;

/// The name of a key in its cap, in the ink of the core and not in the default of the theme, which
/// is darker in the light scheme.
pub(super) fn key_label(key: String) -> TextBlock {
    let cap = DrawnValues::for_design(Design::Windows).keycap;
    TextBlock::new().text(key).foreground(role(cap.ink))
}

/// The face the core gives a key cap.
pub(crate) fn cap_face(cap: KeycapValues) -> Color {
    fill(ColorSpec::role(cap.fill), is_dark())
}

/// The padding, corner radius and border of a key cap: the border is thicker at the bottom.
pub(super) fn keycap_frame(keycap: KeycapValues) -> (Thickness, f64, Thickness) {
    let border = f64::from(keycap.shape.border_width);
    (
        Thickness::xy(
            f64::from(keycap.shape.padding_inline),
            f64::from(keycap.shape.padding_block),
        ),
        f64::from(keycap.shape.radius),
        Thickness::new(
            border,
            border,
            border,
            f64::from(keycap.bottom_border_width),
        ),
    )
}
