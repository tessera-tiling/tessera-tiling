// SPDX-License-Identifier: GPL-3.0-or-later
//! Bars: notices drawn from the core's values, and WinUI's informational bar.

use super::*;

impl Painter<'_, '_> {
    /// Notices and bands use the core's drawn values; other bars use WinUI's informational control.
    pub(super) fn bar(&self, node: &TreeNode) -> View {
        let drawn = DrawnValues::for_design(Design::Windows);
        let dark = if node.kind == NodeKind::Banner {
            is_dark()
        } else {
            WindowsEnvironmentAppearance::default().color_scheme() == ColorScheme::Dark
        };
        let scheme = if dark { drawn.dark } else { drawn.light };
        let color = |spec| {
            let bgr = tessera_ui_tables::windows::Win32Translation::color(spec, dark);
            Color::rgb(bgr as u8, (bgr >> 8) as u8, (bgr >> 16) as u8)
        };
        if node.kind == NodeKind::Toast {
            let values = drawn.toast;
            let mut children = vec![KeyedView::new(
                "text",
                TextBlock::new()
                    .text(self.text(node))
                    .text_wrapping(TextWrapping::Wrap)
                    .foreground(color(scheme.toast.text)),
            )];
            // The action reads in the toast's ink on a pill of that ink (`.toast button`).
            let ink = tessera_ui_tables::windows::Win32Translation::color(scheme.toast.text, dark);
            let (red, green, blue) = (ink as u8, (ink >> 8) as u8, (ink >> 16) as u8);
            let alpha = u8::try_from(u32::from(values.action_fill_alpha_percent) * 255 / 100)
                .unwrap_or(u8::MAX);
            for child in node
                .children
                .iter()
                .filter(|child| shown(child, self.compact))
            {
                let view = if child.kind == NodeKind::Button {
                    Button::new()
                        .background(Color::argb(alpha, red, green, blue))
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
                                .foreground(Color::rgb(red, green, blue)),
                        )
                        .into()
                } else {
                    self.node(child)
                };
                children.push(KeyedView::new(child.id.to_string(), view));
            }
            return Border::new()
                .background(color(scheme.toast_fill(node.level)))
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
        // A failure or a banner the core tells the reader (a live region) draws its lines
        // itself, so each line keeps its id; a quiet banner stays a WinUI InfoBar.
        if node.kind == NodeKind::Banner && (node.level == Level::Failure || node.live.is_some()) {
            let ink = if node.level == Level::Failure {
                scheme.danger
            } else {
                scheme.accent_soft_ink
            };
            let mut lines = Vec::new();
            if let Some(group) = node.children.first() {
                for line in &group.children {
                    let mut text = TextBlock::new()
                        .text(self.text(line))
                        .text_wrapping(TextWrapping::Wrap);
                    if line.heading.is_some() {
                        text = text
                            .font_weight(FontWeight::SEMI_BOLD)
                            .foreground(color(ink));
                    }
                    lines.push(KeyedView::new(
                        line.id.to_string(),
                        self.named(line, text.into()),
                    ));
                }
            }
            let mut cells = vec![
                KeyedView::new(
                    "icon",
                    FontIcon::new()
                        .glyph(glyph(node.symbol).unwrap_or_default())
                        .font_size(f64::from(self.table.metric(Measure::IconSide)))
                        .foreground(color(ink))
                        .vertical_alignment(VerticalAlignment::Center),
                ),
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
                    .skip(1)
                    .map(|action| KeyedView::new(action.id.to_string(), self.node(action)));
                cells.push(KeyedView::new(
                    "action",
                    Border::new()
                        .grid_column(2)
                        .vertical_alignment(VerticalAlignment::Center)
                        .content(
                            StackPanel::new()
                                .orientation(Orientation::Horizontal)
                                .spacing(self.gap(node))
                                .keyed_children(actions),
                        ),
                ));
            }
            return Border::new()
                .background(color(if dark {
                    drawn.banner.fill.dark
                } else {
                    drawn.banner.fill.light
                }))
                .border_brush(color(ink))
                // `.banner.error`: a 1 px outline and a 4 px bar on the leading edge.
                .border_thickness(Thickness::new(
                    f64::from(drawn.banner.border_width + drawn.banner_bar_width),
                    f64::from(drawn.banner.border_width),
                    f64::from(drawn.banner.border_width),
                    f64::from(drawn.banner.border_width),
                ))
                .corner_radius(f64::from(drawn.banner.radius))
                .padding(Thickness::xy(
                    f64::from(drawn.banner.padding_inline),
                    f64::from(drawn.banner.padding_block),
                ))
                .automation_name(
                    node.children
                        .first()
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
                    _ => AutomationLiveSetting::Assertive,
                })
                .content(
                    Grid::new()
                        .columns([GridLength::Auto, GridLength::Star(1.0), GridLength::Auto])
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
