// SPDX-License-Identifier: GPL-3.0-or-later
use std::collections::BTreeMap;
use tessera_ui::toolkit::{
    design_values::DesignValues,
    layout::TranslationTable,
    names::{ControlSize, Measure, Spacing, Text},
};
use tessera_ui_tables::{
    adwaita::Libadwaita,
    gtk::{GnomeHig, XfceGreybird},
    iced::IcedTable,
    macos::AppKitTable,
    windows::Win32Translation,
};

fn check(table: impl TranslationTable, reasons: &[(&str, &[&str])]) {
    let mut listed: BTreeMap<_, _> = reasons
        .iter()
        .flat_map(|&(why, names)| names.iter().map(move |&name| (name, why)))
        .collect();
    let mut errors = Vec::new();
    let mut compare = |key: String, actual: u32, core: u32| {
        if actual != core
            && listed
                .remove(key.as_str())
                .is_none_or(|reason| reason.trim().is_empty())
        {
            errors.push(format!("{key}={actual} (core {core})"));
        }
    };
    for &n in Spacing::ALL {
        compare(
            format!("Spacing::{n:?}"),
            table.spacing(n),
            DesignValues::spacing(n),
        );
    }
    for &n in ControlSize::ALL {
        compare(
            format!("ControlSize::{n:?}"),
            table.control_size(n),
            DesignValues::control_size(n),
        );
    }
    for &n in Text::ALL {
        compare(format!("Text::{n:?}"), table.text(n), DesignValues::text(n));
    }
    for &n in Measure::ALL {
        if let Some(core) = DesignValues::metric(n) {
            compare(format!("Measure::{n:?}"), table.metric(n), core);
        }
    }
    assert!(
        errors.is_empty() && listed.is_empty(),
        "unlisted differences\n{}\nstale {listed:?}",
        errors.join("\n")
    );
}
#[test]
fn gnome_overrides() {
    check(
        GnomeHig,
        &[
            (
                "GNOME HIG — Use the platform spacing scale for groups and controls",
                &[
                    "Spacing::Section",
                    "Spacing::Head",
                    "Spacing::Banner",
                    "Spacing::Group",
                    "Spacing::Heading",
                    "Spacing::RowPadV",
                    "Spacing::ListRowGap",
                    "Measure::CompactInset",
                ],
            ),
            (
                "GNOME HIG — Reserve room for the native control and its intrinsic size",
                &[
                    "ControlSize::Regular",
                    "Measure::SliderWidth",
                    "Measure::SliderPreferredWidth",
                    "Measure::ControlHeight",
                    "Measure::EntryMinWidth",
                    "Measure::NumberBoxWidth",
                ],
            ),
            (
                "GNOME HIG — Match the native font and line metrics",
                &["Text::Heading", "Text::Body", "Text::Mono"],
            ),
            (
                "GNOME HIG — Fit the platform row content and vertical padding",
                &[
                    "Measure::MinRowHeight",
                    "Measure::RuleRowMinHeight",
                    "Measure::RowHeight",
                    "Measure::DescribedRowHeight",
                ],
            ),
            (
                "GNOME HIG — Fit the platform navigation and content column",
                &["Measure::FooterHeight", "Measure::PageColumnMaxWidth"],
            ),
        ],
    );
}
#[test]
fn xfce_overrides() {
    check(
        XfceGreybird,
        &[
            (
                "Greybird — Use the platform spacing scale for groups and controls",
                &[
                    "Spacing::Section",
                    "Spacing::Head",
                    "Spacing::Banner",
                    "Spacing::Group",
                    "Spacing::Heading",
                    "Spacing::RowPadV",
                    "Spacing::ListRowGap",
                ],
            ),
            (
                "Greybird — Reserve room for the native control and its intrinsic size",
                &[
                    "ControlSize::Regular",
                    "Measure::ControlHeight",
                    "Measure::EntryMinWidth",
                ],
            ),
            (
                "Greybird — Match the native font and line metrics",
                &["Text::Heading", "Text::Body", "Text::Mono"],
            ),
            (
                "Greybird — Fit the platform row content and vertical padding",
                &[
                    "Measure::MinRowHeight",
                    "Measure::RowHeight",
                    "Measure::DescribedRowHeight",
                ],
            ),
            (
                "Greybird — Match the native card corners and icon sizes",
                &["Measure::CardRadius"],
            ),
            (
                "Greybird — Fit the platform navigation and content column",
                &["Measure::SidebarMaxPercent", "Measure::SidebarInset"],
            ),
            (
                "Greybird — 14 px radio plus margin and label gap",
                &["Measure::RadioTitleInset"],
            ),
        ],
    );
}
#[test]
fn appkit_overrides() {
    check(
        AppKitTable,
        &[
            (
                "AppKit — Use the platform spacing scale for groups and controls",
                &[
                    "Spacing::Related",
                    "Spacing::Tight",
                    "Spacing::Banner",
                    "Spacing::Heading",
                    "Spacing::Help",
                    "Spacing::HeadingIndent",
                    "Spacing::RuleRowPadH",
                    "Spacing::ListRowGap",
                    "Spacing::Stacked",
                    "Spacing::Sheet",
                    "Spacing::SheetHead",
                    "Spacing::Caption",
                ],
            ),
            (
                "AppKit — Align the second line past the checkbox and icon",
                &["Spacing::CompactIndent"],
            ),
            (
                "AppKit — Reserve room for the native control and its intrinsic size",
                &[
                    "ControlSize::Regular",
                    "ControlSize::Compact",
                    "Measure::MinTextWidth",
                    "Measure::ValueWidth",
                    "Measure::SliderPreferredWidth",
                    "Measure::PopupMaxWidth",
                    "Measure::MinTarget",
                    "Measure::ControlHeight",
                    "Measure::EntryMinWidth",
                    "Measure::NumberBoxWidth",
                ],
            ),
            (
                "AppKit — Match the native font and line metrics",
                &[
                    "Text::Brand",
                    "Text::Heading",
                    "Text::Body",
                    "Text::Caption",
                    "Text::Note",
                    "Text::Status",
                    "Text::Subhead",
                    "Text::Mono",
                    "Text::CardTitle",
                    "Text::SheetTitle",
                    "Measure::CharPx",
                ],
            ),
            (
                "AppKit — Fit the platform row content and vertical padding",
                &[
                    "Measure::MinRowHeight",
                    "Measure::RowHeight",
                    "Measure::DescribedRowHeight",
                ],
            ),
            (
                "AppKit — Preserve native text and button compression priorities",
                &[
                    "Measure::RowTextCompressionResistance",
                    "Measure::ButtonCompressionResistance",
                ],
            ),
            (
                "AppKit — Fit the platform navigation and content column",
                &[
                    "Measure::FooterHeight",
                    "Measure::FormDialogMinHeight",
                    "Measure::CardMinWidth",
                    "Measure::SidebarInset",
                ],
            ),
            (
                "AppKit — Match the native card corners and icon sizes",
                &["Measure::CardRadius", "Measure::StatusItemSide"],
            ),
        ],
    );
}
#[test]
fn windows_overrides() {
    check(
        Win32Translation,
        &[
            (
                "Fluent — Use the platform spacing scale for groups and controls",
                &[
                    "Spacing::Page",
                    "Spacing::Section",
                    "Spacing::Related",
                    "Spacing::Tight",
                    "Spacing::Head",
                    "Spacing::Banner",
                    "Spacing::Group",
                    "Spacing::Heading",
                    "Spacing::Help",
                    "Spacing::HeadingIndent",
                    "Spacing::RowPadH",
                    "Spacing::RowPadV",
                    "Spacing::RuleRowPadH",
                    "Spacing::ListRowGap",
                    "Spacing::Stacked",
                    "Spacing::Sheet",
                    "Spacing::SheetHead",
                ],
            ),
            (
                "Fluent — Align the second line past the checkbox and icon",
                &["Spacing::CompactIndent"],
            ),
            (
                "Fluent — Match the native font and line metrics",
                &[
                    "Text::Title",
                    "Text::Brand",
                    "Text::Heading",
                    "Text::Body",
                    "Text::Mono",
                    "Measure::CharPx",
                ],
            ),
            (
                "Fluent — Fit the platform row content and vertical padding",
                &[
                    "Measure::MinRowHeight",
                    "Measure::RuleRowMinHeight",
                    "Measure::RowHeight",
                    "Measure::SingleRowHeight",
                    "Measure::DescribedRowHeight",
                ],
            ),
            (
                "Fluent — Reserve room for the native control and its intrinsic size",
                &[
                    "Measure::MinTextWidth",
                    "Measure::ValueWidth",
                    "Measure::PopupMaxWidth",
                    "Measure::ControlHeight",
                    "Measure::EntryMinWidth",
                    "Measure::NumberBoxWidth",
                ],
            ),
            (
                "Fluent — Preserve native text and button compression priorities",
                &[
                    "Measure::RowTextCompressionResistance",
                    "Measure::ButtonCompressionResistance",
                ],
            ),
            (
                "Fluent — Fit the platform navigation and content column",
                &[
                    "Measure::FooterHeight",
                    "Measure::CardMinWidth",
                    "Measure::PageColumnMaxWidth",
                    "Measure::ParagraphMaxWidth",
                    "Measure::SidebarInset",
                ],
            ),
            (
                "Fluent — Fit the WinUI ContentDialog width limit",
                &["Measure::GalleryDialogWidth"],
            ),
            (
                "Fluent — Match the native card corners and icon sizes",
                &["Measure::CardRadius", "Measure::BrandMarkSize"],
            ),
        ],
    );
}
#[test]
fn adwaita_overrides() {
    check(
        Libadwaita,
        &[
            (
                "Libadwaita — Use the platform spacing scale for groups and controls",
                &["Spacing::RowPadV", "Measure::CompactInset"],
            ),
            (
                "Libadwaita — The spin button of an AdwSpinRow and a field wide enough for a name",
                &["Measure::NumberBoxWidth", "Measure::EntryMinWidth"],
            ),
        ],
    );
}
#[test]
fn iced_overrides() {
    check(
        IcedTable,
        &[(
            "iced — 16 px radio plus label gap",
            &["Measure::RadioTitleInset"],
        )],
    );
}

#[test]
fn overrides_follow_platform_geometry() {
    use tessera_ui::{provider::Design, toolkit::drawn::DrawnValues};
    let windows = DrawnValues::for_design(Design::Windows);
    assert_eq!(
        Win32Translation.metric(Measure::RuleRowMinHeight),
        windows.rules.row_min_height
    );
    assert_eq!(
        Win32Translation.metric(Measure::CompactInset),
        windows.page_padding_compact
    );
    assert_eq!(XfceGreybird.metric(Measure::RadioTitleInset), 27);
    assert_eq!(IcedTable.metric(Measure::RadioTitleInset), 25);
    let radius = DrawnValues::for_design(Design::Gnome).control_radius;
    assert_eq!(
        Libadwaita.fill_lengths("%CONTROL_RADIUS% %HEADER_HEIGHT%"),
        format!(
            "{radius}px {}px",
            Libadwaita.metric(Measure::TitlebarHeight)
        )
    );
}

#[test]
fn qt_overrides() {
    check(
        tessera_ui_tables::qt::QtTable::REFERENCE,
        &[
            (
                "Kirigami — Use the platform spacing scale for groups and controls",
                &[
                    "Spacing::Page",
                    "Spacing::Banner",
                    "Spacing::Heading",
                    "Spacing::Help",
                    "Spacing::HeadingIndent",
                    "Spacing::RowPadH",
                    "Spacing::RowPadV",
                    "Spacing::RuleRowPadH",
                    "Spacing::ListRowGap",
                    "Spacing::Stacked",
                    "Spacing::InlineOptionLine",
                    "Spacing::SheetHead",
                ],
            ),
            (
                "Kirigami — Align the second line past the checkbox and icon",
                &["Spacing::CompactIndent"],
            ),
            (
                "Kirigami — Reserve room for the native control and its intrinsic size",
                &[
                    "ControlSize::Regular",
                    "ControlSize::Compact",
                    "Measure::MinTextWidth",
                    "Measure::ValueWidth",
                    "Measure::SliderPreferredWidth",
                    "Measure::PopupMaxWidth",
                    "Measure::ControlHeight",
                    "Measure::EntryMinWidth",
                    "Measure::AgentCommandMinWidth",
                ],
            ),
            (
                "Kirigami — Match the native font and line metrics",
                &[
                    "Text::Title",
                    "Text::Brand",
                    "Text::Heading",
                    "Text::Body",
                    "Text::Caption",
                    "Text::Note",
                    "Text::Status",
                    "Text::Subhead",
                    "Text::Mono",
                    "Text::CardTitle",
                    "Text::SheetTitle",
                    "Measure::CharPx",
                ],
            ),
            (
                "Kirigami — Fit the platform row content and vertical padding",
                &["Measure::RuleRowMinHeight", "Measure::RowHeight"],
            ),
            (
                "Kirigami — Preserve native text and button compression priorities",
                &[
                    "Measure::RowTextCompressionResistance",
                    "Measure::ButtonCompressionResistance",
                ],
            ),
            (
                "Kirigami — Fit the platform navigation and content column",
                &[
                    "Measure::FooterHeight",
                    "Measure::ToastMaxWidth",
                    "Measure::SidebarInset",
                ],
            ),
            (
                "Kirigami — Match the native card corners and icon sizes",
                &["Measure::CardRadius"],
            ),
        ],
    );
}
