// SPDX-License-Identifier: GPL-3.0-or-later
//! The monitor selector and its monitor nodes, application tiles and the brand mark.

use super::*;

pub(super) fn icon_tile(symbol: Option<Symbol>) -> View {
    let values = DrawnValues::for_design(Design::Windows).icon_tile();
    let dark = is_dark();
    let side = f64::from(values.side);
    let foreground = ink(values.ink, dark);
    let mut tile = Border::new()
        .width(side)
        .height(side)
        .corner_radius(f64::from(values.radius))
        .background(fill(values.fill, dark));
    if crate::platform::theme::contrast().is_some() {
        tile = tile
            .border_brush(foreground)
            .border_thickness(Thickness::uniform(f64::from(values.edge)));
    }
    tile.content(
        FontIcon::new()
            .glyph(glyph(symbol).unwrap_or_default())
            .foreground(foreground)
            .horizontal_alignment(HorizontalAlignment::Center)
            .vertical_alignment(VerticalAlignment::Center),
    )
    .into()
}

impl Painter<'_, '_> {
    /// The map of monitors: one node per monitor at its drawn size, in centred lines that wrap
    /// at the page column (`.mon-topology`). No tab row.
    pub(super) fn monitor_selector(&self, node: &TreeNode, selector: &MonitorPaint) -> View {
        let gap = self.gap(node);
        let pad = self
            .table
            .spacing(self.container_hint(node).pad_name.unwrap_or(Spacing::Tight));
        let room = (selector.column_width as u32).saturating_sub(2 * pad);
        let widths: Vec<u32> = selector
            .nodes
            .iter()
            .map(|placed| placed.width as u32)
            .collect();
        let lines = flow_lines(&widths, room, |_| gap as u32, |_| false);
        let rows: Vec<KeyedView> = lines
            .into_iter()
            .enumerate()
            .map(|(line, run)| {
                let cells = selector.nodes[run].iter().map(|placed| {
                    KeyedView::new(placed.id.to_string(), self.monitor_node(node, placed))
                });
                KeyedView::new(
                    format!("line-{line}"),
                    StackPanel::new()
                        .orientation(Orientation::Horizontal)
                        .horizontal_alignment(HorizontalAlignment::Center)
                        .spacing(gap)
                        .keyed_children(cells),
                )
            })
            .collect();
        StackPanel::new().spacing(gap).keyed_children(rows).into()
    }

    /// One monitor node: its name over its connector, the chosen one outlined and tinted in the
    /// brand colour (`.mon-node`, `.is-sel`).
    pub(super) fn monitor_node(&self, selector: &TreeNode, placed: &PlacedMonitor) -> View {
        use crate::platform::theme;
        use tessera_ui_tables::windows::Win32Translation as Win32;
        let chip = selector.children.iter().find(|child| child.id == placed.id);
        let chosen = chip.is_some_and(|child| matches!(child.state, NodeState::Checked(true)));
        let dark = is_dark();
        let brand = accent();
        let (outline, fill) = if chosen {
            (
                brand_color(brand),
                rgb(Win32::blend(
                    Win32::role(Role::Card, dark),
                    u32::from(brand.0) | u32::from(brand.1) << 8 | u32::from(brand.2) << 16,
                    14,
                )),
            )
        } else {
            (
                role(Role::Separator),
                rgb(Win32::blend(
                    Win32::role(Role::Card, dark),
                    Win32::role(Role::Separator, dark),
                    22,
                )),
            )
        };
        let fill = theme::contrast().map_or(fill, |contrast| rgb(contrast.window));
        let name = TextBlock::new()
            .text(chip.map(|child| self.text(child)).unwrap_or_default())
            .font_size(tessera_ui::toolkit::design_values::DesignValues::WINDOWS_MONITOR_TITLE_PX)
            .font_weight(weight(
                tessera_ui::toolkit::design_values::DesignValues::WINDOWS_MONITOR_TITLE_WEIGHT,
            ))
            .text_alignment(TextAlignment::Center);
        let mut lines = vec![KeyedView::new("title", name)];
        if let Some(summary) = chip.and_then(|child| child.summary.as_ref()) {
            lines.push(KeyedView::new(
                "summary",
                TextBlock::new()
                    .text(summary.resolve(self.localizer))
                    .font_size(tessera_ui::toolkit::design_values::DesignValues::WINDOWS_MONITOR_SUMMARY_PX)
                    .foreground(role(Role::SecondaryText))
                    .text_alignment(TextAlignment::Center),
            ));
        }
        let button = Button::new()
            .style(ButtonStyle::Subtle)
            .is_enabled(chip.is_none_or(|child| child.enabled))
            .on_click(self.unit(&placed.id, Edit::Press))
            .automation_id(placed.id.to_string())
            .automation_name(chip.map(|child| self.text(child)).unwrap_or_default())
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .vertical_alignment(VerticalAlignment::Stretch)
            .horizontal_content_alignment(HorizontalAlignment::Center)
            .vertical_content_alignment(VerticalAlignment::Center)
            .content(
                StackPanel::new()
                    .horizontal_alignment(HorizontalAlignment::Center)
                    .spacing(
                        tessera_ui::toolkit::design_values::DesignValues::WINDOWS_MONITOR_LINE_GAP,
                    )
                    .keyed_children(lines),
            );
        let button = match &self.focus_button {
            Some((target, reference)) if *target == placed.id => button.element_ref(*reference),
            _ => button,
        };
        Border::new()
            .width(placed.width)
            .height(placed.height)
            .corner_radius(tessera_ui::toolkit::design_values::DesignValues::WINDOWS_MONITOR_RADIUS)
            .border_thickness(Thickness::uniform(
                tessera_ui::toolkit::design_values::DesignValues::WINDOWS_MONITOR_BORDER,
            ))
            .border_brush(outline)
            .background(fill)
            .content(button)
            .into()
    }

    /// The icon of an application: the glyph of its kind in a tile of the size the other peers draw.
    pub(super) fn application_tile(&self, node: &TreeNode) -> View {
        let drawn = DrawnValues::for_design(Design::Windows);
        let side = f64::from(self.table.metric(Measure::AppTileSize));
        Border::new()
            .width(side)
            .height(side)
            .corner_radius(f64::from(drawn.areas.tile_radius))
            .border_thickness(Thickness::uniform(
                tessera_ui::toolkit::design_values::DesignValues::WINDOWS_APPLICATION_TILE_OUTLINE,
            ))
            .border_brush(ThemeBrush::CardStroke)
            .background(ThemeBrush::CardBackground)
            .content(
                FontIcon::new()
                    .glyph(glyph(node.symbol).unwrap_or_default())
                    .horizontal_alignment(HorizontalAlignment::Center)
                    .vertical_alignment(VerticalAlignment::Center),
            )
            .into()
    }

    /// The About mark: the real icon frame nearest the core's mark size, never a drawn stand-in.
    pub(super) fn brand_mark(&self, node: &TreeNode) -> View {
        let side = f64::from(self.table.metric(Measure::BrandMarkSize));
        let image = Image::new()
            .width(side)
            .height(side)
            .stretch(Stretch::Uniform);
        match tessera_ui_platform_windows::app_icon::frame_for(side as u32) {
            Some(frame) => image
                .source_data(EncodedImage::from_static(frame))
                .automation_name(self.spoken(node))
                .into(),
            None => image.into(),
        }
    }
}
