// SPDX-License-Identifier: GPL-3.0-or-later
//! Native one-line measurements for the open NavigationView pane.

use super::*;
use tessera_ui::toolkit::component::Look;
use tessera_ui::toolkit::layout::{LayoutSpec, Weight, sidebar_width};
use tessera_ui_platform_windows::render::text::text_width;
use windows::UI::ViewManagement::UISettings;

pub(super) fn compact_padding() -> Thickness {
    let (inline, block) = DesignValues::COMPACT_NAV_PADDING;
    let (inline, block) = (f64::from(inline), f64::from(block));
    Thickness::new(inline, block, inline, block)
}

pub(super) fn caption(group: NavGroup, localizer: &Localizer, dark: bool) -> KeyedView {
    let title = group.title(localizer);
    let ink = crate::peers::tree::ink(
        ColorSpec::role(tessera_ui::toolkit::names::Color::SecondaryText),
        dark,
    );
    KeyedView::new(
        format!("group-{}", group.message_id().map_or("", |id| id.as_str())),
        TextBlock::new()
            .text(title.as_str())
            .automation_name(title.as_str())
            .text_trimming(TextTrimming::CharacterEllipsis)
            .font_size(f64::from(DesignValues::SIDEBAR_CAPTION_SIZE))
            .font_weight(crate::peers::tree::weight(
                DesignValues::WINDOWS_SIDEBAR_CAPTION_WEIGHT,
            ))
            .padding(Thickness::new(10.0, 4.0, 10.0, 4.0))
            .foreground(ink)
            .tooltip(title),
    )
}

pub(super) fn badge<'a>(tree: &'a Tree, entry: &pages::NavEntry) -> Option<&'a TreeNode> {
    let id = nav_item_id(SectionId::from_id(entry.slug)?).child("badge");
    tree.nodes().find(|node| node.id == id)
}

/// The name of a row: its label, then the core's words for its badge.
pub(super) fn spoken(tree: &Tree, entry: &pages::NavEntry, localizer: &Localizer) -> String {
    match badge(tree, entry).and_then(|badge| badge.accessible_name.as_ref()) {
        Some(words) => format!("{}, {}", entry.label, words.resolve(localizer)),
        None => entry.label.clone(),
    }
}

/// The box around a sidebar badge: on a selected row, the outline the core declares, outside
/// the pill so the row keeps its layout, in the colour of the row's text.
pub(super) fn outlined(badge: &TreeNode, selected: bool) -> Border {
    let drawn = DrawnValues::for_design(Design::Windows);
    let outline = match badge.look {
        Look::NavBadge(level) if selected => drawn.nav_badge.outline(level),
        _ => None,
    };
    let Some(width) = outline.map(f64::from) else {
        return Border::new();
    };
    let dark = WindowsEnvironmentAppearance::default().color_scheme() == ColorScheme::Dark;
    Border::new()
        .border_thickness(Thickness::uniform(width))
        .border_brush(crate::peers::tree::ink(
            ColorSpec::role(drawn.badge_outline_ink(false)),
            dark,
        ))
        .corner_radius(f64::from(drawn.nav_badge.pill.radius))
        .margin(Thickness::uniform(-width))
}

pub(super) fn width(entries: &[pages::NavEntry], localizer: &Localizer, tree: &Tree) -> u32 {
    let scale = UISettings::new()
        .and_then(|settings| settings.TextScaleFactor())
        .unwrap_or(1.0);
    measure(entries, localizer, scale, |entry| {
        badge(tree, entry)?
            .text
            .as_ref()
            .map(|text| text.resolve(localizer))
    })
}

fn measure(
    entries: &[pages::NavEntry],
    localizer: &Localizer,
    scale: f64,
    badge_text: impl Fn(&pages::NavEntry) -> Option<String>,
) -> u32 {
    // GDI measures logical pixels at 96 dpi. WinUI applies the user's text scale
    // independently of display DPI. Round fractional font sizes up for measurement.
    let line = |text: &str, size: f64, weight: Weight| {
        let pixels = (size * scale).ceil() as u32;
        let width = text_width(text, pixels, weight.css().into());
        #[cfg(test)]
        eprintln!(
            "{} {text:?} at {pixels}px measures {width}px",
            localizer.locale()
        );
        width
    };
    let body = f64::from(Win32Translation::FONT_PIXELS);
    let pill = DrawnValues::for_design(Design::Windows).nav_badge.pill;
    let mut page = 0;
    let mut header = 0;
    // The native list margins sit outside the icon and row padding counted by the core.
    let margins = 2 * Win32Translation.metric(Measure::SidebarInset);
    let mut previous_group = None;
    for entry in entries {
        let badge = badge_text(entry).map_or(0, |text| {
            let size = body * f64::from(pill.text_percent) / 100.0;
            line(&text, size, pill.text_weight)
                + 2 * pill.padding_inline
                + DesignValues::SIDEBAR_BADGE_GAP
        });
        // Leave room for the selected name without resizing on every selection.
        page = page.max(line(&entry.label, body, Weight::Semibold) + badge + margins);
        if previous_group != Some(entry.group) && entry.group.message_id().is_some() {
            previous_group = Some(entry.group);
            let title = entry.group.title(localizer);
            header = header.max(
                line(
                    &title,
                    f64::from(DesignValues::SIDEBAR_CAPTION_SIZE),
                    Weight::Semibold,
                ) + margins,
            );
        }
    }
    sidebar_width(
        &LayoutSpec::of(NodeKind::Window),
        &Win32Translation,
        page,
        header,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use tessera_ui_test_support::assert_eq;

    #[test]
    fn open_pane_tracks_the_catalogue_badges_and_text_scale() {
        let minimum = Win32Translation.metric(Measure::SidebarWidth);
        for locale in tessera_i18n::shipped_locales() {
            let localizer = Localizer::with_locale(locale);
            let entries = pages::navigation_entries(&localizer, &PreferencesModel::new(&localizer));
            let pane = measure(&entries, &localizer, 1.0, |_| None);
            for entry in &entries {
                let row = measure(std::slice::from_ref(entry), &localizer, 1.0, |_| None);
                eprintln!(
                    "{locale} {:?} / {:?}: required pane {row}, previous {minimum}, current {pane}",
                    entry.group.title(&localizer),
                    entry.label
                );
                assert!(row <= pane);
            }
            if locale == "en" {
                assert_eq!(pane, minimum);
                assert!(measure(&entries, &localizer, 1.5, |_| None) > pane);
                assert!(measure(&entries, &localizer, 1.0, |_| Some("999".into())) > pane);
            }
            if locale == "de" {
                assert!(pane > minimum);
            }
        }
    }
}
