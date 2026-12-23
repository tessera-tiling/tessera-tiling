// SPDX-License-Identifier: GPL-3.0-or-later
//! Bars: notices drawn from the core's values, and WinUI's informational bar.

use super::*;

impl Painter<'_, '_> {
    /// Notices and bands use the core's drawn values; other bars use WinUI's informational control.
    pub(super) fn bar(&self, node: &TreeNode) -> View {
        let drawn = DrawnValues::for_design(Design::Windows);
        let dark = WindowsEnvironmentAppearance::default().color_scheme() == ColorScheme::Dark;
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
                .automation_live_setting(AutomationLiveSetting::Polite)
                .content(
                    StackPanel::new()
                        .orientation(Orientation::Horizontal)
                        .spacing(f64::from(values.gap))
                        .keyed_children(children),
                )
                .into();
        }
        if node.kind == NodeKind::Banner {
            use tessera_ui::toolkit::names::{Color as Role, ColorSpec};
            let boxed = node.look == Look::StatusBanner;
            let ink = match node.level {
                Level::Failure => scheme.danger,
                Level::Warning => ColorSpec::role(Role::Warning),
                Level::Success => ColorSpec::role(Role::Success),
                Level::Info => scheme.accent_soft_ink,
            };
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
                    if let Some(family) = crate::peers::banner_font(line.look) {
                        text = text.font_family(family);
                    }
                    if line.heading.is_some() {
                        text = text.font_weight(FontWeight::SEMI_BOLD);
                    }
                    lines.push(KeyedView::new(
                        line.id.to_string(),
                        self.named(line, text.into()),
                    ));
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
                    .foreground(color(ink))
                    .vertical_alignment(VerticalAlignment::Center)
                    .into()
            };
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
            let mut row = Border::new();
            if boxed {
                let tint = tessera_ui_tables::windows::Win32Translation::color(ink, dark);
                let base = tessera_ui_tables::windows::Win32Translation::color(
                    if dark {
                        drawn.banner.fill.dark
                    } else {
                        drawn.banner.fill.light
                    },
                    dark,
                );
                let mix = |shift: u32| {
                    let strength = u32::from(drawn.notice_fill_percent);
                    ((((base >> shift) & 255) * (100 - strength)
                        + ((tint >> shift) & 255) * strength)
                        / 100) as u8
                };
                let width = f64::from(drawn.banner.border_width);
                row = row
                    .background(Color::rgb(mix(0), mix(8), mix(16)))
                    .border_brush(color(ColorSpec::role(Role::Outline)))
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
