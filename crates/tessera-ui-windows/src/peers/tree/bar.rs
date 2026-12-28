// SPDX-License-Identifier: GPL-3.0-or-later
//! Bars: notices drawn from the core's values, and WinUI's informational bar.

use super::*;
use crate::platform::theme;
use tessera_ui::toolkit::names::ColorSpec;
use tessera_ui::toolkit::peers::{ToastScheme, toast_outline};

impl Painter<'_, '_> {
    /// Notices and bands use the core's drawn values; other bars use WinUI's informational control.
    pub(super) fn bar(&self, node: &TreeNode) -> View {
        let drawn = DrawnValues::for_design(Design::Windows);
        let dark = match ToastScheme::for_bar(node.kind) {
            ToastScheme::Window => is_dark(),
            ToastScheme::System => {
                WindowsEnvironmentAppearance::default().color_scheme() == ColorScheme::Dark
            }
        };
        let scheme = if dark { drawn.dark } else { drawn.light };
        if node.kind == NodeKind::Toast {
            let values = drawn.toast;
            let text_ink = ink(scheme.toast.text, dark);
            let mut children = vec![KeyedView::new(
                "text",
                TextBlock::new()
                    .text(self.text(node))
                    .text_wrapping(TextWrapping::Wrap)
                    .foreground(text_ink),
            )];
            // The action reads in the toast's ink on a pill of that ink (`.toast button`).
            let alpha = u8::try_from(u32::from(values.action_fill_alpha_percent) * 255 / 100)
                .unwrap_or(u8::MAX);
            for child in node
                .children
                .iter()
                .filter(|child| shown(child, self.compact))
            {
                let view = if child.kind == NodeKind::Button {
                    Button::new()
                        .background(Color::argb(alpha, text_ink.r, text_ink.g, text_ink.b))
                        .is_enabled(child.enabled)
                        .on_click(self.unit(&child.id, Edit::Press))
                        .automation_name(self.spoken(child))
                        .automation_help_text(self.help(child))
                        .min_height(f64::from(values.action_min_height))
                        .resource_overrides(ResourceOverrides::new().set(
                            "ButtonPadding",
                            Thickness::xy(f64::from(values.action_padding_inline), 0.0),
                        ))
                        .content(
                            TextBlock::new()
                                .text(self.text(child))
                                .font_weight(weight(values.action_weight))
                                .foreground(text_ink),
                        )
                        .into()
                } else {
                    self.node(child)
                };
                children.push(KeyedView::new(child.id.to_string(), view));
            }
            return Border::new()
                .background(fill(scheme.toast_fill(node.level), dark))
                // In a contrast theme the toast has the colour of the window: a line sets it off.
                .border_thickness(Thickness::uniform(f64::from(toast_outline(
                    theme::contrast().is_some(),
                ))))
                .border_brush(text_ink)
                .corner_radius(f64::from(values.pill_radius))
                .padding(Thickness::new(
                    f64::from(values.padding_start),
                    f64::from(values.padding_block),
                    f64::from(values.padding_end),
                    f64::from(values.padding_block),
                ))
                .automation_live_setting(if node.live.is_some() {
                    AutomationLiveSetting::Polite
                } else {
                    AutomationLiveSetting::Off
                })
                .content(
                    StackPanel::new()
                        .orientation(Orientation::Horizontal)
                        .spacing(f64::from(values.gap))
                        .keyed_children(children),
                )
                .into();
        }
        if node.kind == NodeKind::Banner {
            let boxed = node.look == Look::StatusBanner;
            let line_ink = ink(
                match node.level {
                    Level::Failure => scheme.danger,
                    Level::Warning => ColorSpec::role(Role::Warning),
                    Level::Success => ColorSpec::role(Role::Success),
                    Level::Info => scheme.accent_soft_ink,
                },
                dark,
            );
            let group = node
                .children
                .iter()
                .find(|child| child.kind == NodeKind::Group);
            let mut lines = Vec::new();
            if let Some(group) = group {
                for line in &group.children {
                    let mut text = TextBlock::new()
                        .text(self.text(line))
                        .text_wrapping(TextWrapping::Wrap);
                    if let Some(family) =
                        tessera_ui::toolkit::design_values::DesignValues::windows_banner_font(
                            line.look,
                        )
                    {
                        text = text.font_family(family);
                    }
                    if line.heading.is_some() {
                        text = text.font_weight(FontWeight::SEMI_BOLD);
                    }
                    let mut view: View = text.into();
                    if line.look == Look::Command {
                        view = self.card_frame(Border::new().content(view)).into();
                    }
                    lines.push(KeyedView::new(line.id.to_string(), self.named(line, view)));
                }
            }
            let leading: View = if let Some(preview) = node
                .children
                .iter()
                .find(|child| child.kind == NodeKind::Preview)
            {
                self.node(preview)
            } else {
                FontIcon::new()
                    .glyph(glyph(node.symbol).unwrap_or_default())
                    .font_size(f64::from(drawn.banner_icon_size))
                    .foreground(line_ink)
                    .vertical_alignment(VerticalAlignment::Center)
                    .into()
            };
            let stacked = container_hints(node, self.compact, &drawn).axis == Axis::Vertical;
            let mut cells = vec![
                KeyedView::new("icon", leading),
                KeyedView::new(
                    "text",
                    Border::new()
                        .grid_column(1)
                        .content(StackPanel::new().keyed_children(lines)),
                ),
            ];
            if node.children.len() > 1 {
                let actions = node
                    .children
                    .iter()
                    .filter(|child| child.kind == NodeKind::Button)
                    .map(|action| KeyedView::new(action.id.to_string(), self.node(action)));
                cells.push(KeyedView::new(
                    "action",
                    Border::new()
                        .grid_column(if stacked { 1 } else { 2 })
                        .grid_row(i32::from(stacked))
                        .vertical_alignment(VerticalAlignment::Center)
                        .content(
                            StackPanel::new()
                                .orientation(Orientation::Horizontal)
                                .spacing(self.gap(node))
                                .keyed_children(actions),
                        ),
                ));
            }
            let mut row = Border::new();
            if boxed {
                let width = f64::from(drawn.banner.border_width);
                row = row
                    .background(notice_fill(line_ink, dark))
                    .border_brush(ink(ColorSpec::role(Role::Outline), dark))
                    .border_thickness(Thickness::xy(width, width))
                    .corner_radius(f64::from(drawn.banner.radius))
                    .padding(Thickness::xy(
                        f64::from(drawn.banner.padding_inline),
                        f64::from(drawn.banner.padding_block),
                    ));
            }
            return row
                .automation_name(
                    group
                        .map(|group| {
                            group
                                .children
                                .iter()
                                .map(|line| self.text(line))
                                .collect::<Vec<_>>()
                                .join("\n")
                        })
                        .unwrap_or_default(),
                )
                .automation_live_setting(match node.live {
                    Some(Live::Polite) => AutomationLiveSetting::Polite,
                    Some(Live::Assertive) => AutomationLiveSetting::Assertive,
                    None => AutomationLiveSetting::Off,
                })
                .content(
                    Grid::new()
                        .columns([GridLength::Auto, GridLength::Star(1.0), GridLength::Auto])
                        .rows([GridLength::Auto, GridLength::Auto])
                        .row_spacing(if stacked { self.gap(node) } else { 0.0 })
                        .column_spacing(f64::from(drawn.banner_icon_gap))
                        .keyed_children(cells),
                )
                .into();
        }
        let severity = match node.level {
            Level::Info => InfoBarSeverity::Informational,
            Level::Success => InfoBarSeverity::Success,
            Level::Warning => InfoBarSeverity::Warning,
            Level::Failure => InfoBarSeverity::Error,
        };
        let lines = node
            .children
            .first()
            .filter(|group| node.text.is_none() && group.kind == NodeKind::Group);
        let (title, message) = lines.map_or_else(
            || (String::new(), self.text(node)),
            |group| {
                let mut texts = group.children.iter().map(|line| self.text(line));
                let title = if group.children.first().is_some_and(|l| l.heading.is_some()) {
                    texts.next().unwrap_or_default()
                } else {
                    String::new()
                };
                (title, texts.collect::<Vec<_>>().join("\n"))
            },
        );
        let mut views = vec![KeyedView::new(
            "bar",
            InfoBar::new()
                .title(title)
                .message(message)
                .severity(severity)
                .is_open(true)
                .is_closable(false),
        )];
        // The banner's button stands at the end the core names, not stretched under the bar.
        let end = action_alignment(self.container_hint(node).buttons);
        views.extend(
            node.children
                .iter()
                .skip(usize::from(lines.is_some()))
                .map(|child| {
                    KeyedView::new(
                        child.id.to_string(),
                        Border::new()
                            .horizontal_alignment(end)
                            .content(self.node(child)),
                    )
                }),
        );
        StackPanel::new()
            .spacing(self.gap(node))
            .keyed_children(views)
            .into()
    }
}
