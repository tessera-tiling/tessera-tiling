// SPDX-License-Identifier: GPL-3.0-or-later
//! The cell of a sidebar row: decorative rows, the header font, width and caption height.

use super::*;
use objc2_app_kit::{
    NSAccessibility, NSTableRowView, NSUserInterfaceItemIdentification, NSWindowOrderingMode,
};
use tessera_ui::toolkit::names::Color;

/// Keeps a decorative image out of the accessibility tree. `NSImageView` serves its image
/// through its cell, so hiding the view alone leaves VoiceOver reading the symbol's English
/// description ("hide", "sparkle") whatever the interface language.
pub(crate) fn decorative(icon: &NSImageView) {
    icon.setAccessibilityElement(false);
    if let Some(cell) = icon.cell() {
        cell.setAccessibilityElement(false);
    }
}

/// The font of a group header of the source list, at the weight and the size the core declares
/// for the caption of a sidebar group on macOS.
pub(super) fn sidebar_header_font() -> Retained<NSFont> {
    let drawn = DrawnValues::for_design(Design::MacOs);
    super::super::weighted_font(
        tessera_ui_tables::macos::font_size_percent(drawn.sidebar_caption_percent),
        u32::from(drawn.sidebar_caption_weight.css()),
    )
}

/// The width of a group header's title on one line.
pub fn sidebar_header_width(mtm: MainThreadMarker, title: &str) -> f64 {
    let line = NSTextField::labelWithString(&NSString::from_str(title), mtm);
    line.setFont(Some(&sidebar_header_font()));
    line.fittingSize().width.ceil()
}

/// The height of the box of a group header: the padding of `.nav-caption` and
/// the line it holds, plus the gap the source list gives no space between its rows (the row
/// of a page carries it, as [`Measure::NavRowHeight`] does).
pub(super) fn caption_box_height() -> f64 {
    let drawn = DrawnValues::for_design(Design::MacOs);
    (f64::from(AppKitTable.spacing(Spacing::RowPadV))
        + tessera_ui_tables::macos::line_height_percent(drawn.sidebar_caption_percent)
        + f64::from(AppKitTable.spacing(Spacing::Tight))
        + f64::from(AppKitTable.metric(Measure::NavRowHeight))
        - f64::from(drawn.sidebar_item.min_height))
    .ceil()
}

fn separator_metrics(spacing: f64) -> (f64, f64, f64) {
    let sep = DrawnValues::for_design(Design::MacOs).sidebar_separator;
    let above = (f64::from(sep.gap_above) - spacing).max(0.0);
    let below = (f64::from(sep.gap_below) - spacing).max(0.0);
    let thickness = f64::from(sep.thickness);
    (above, thickness, below)
}

/// The identifier of the outline of a badge, which its row view shows while it is selected.
const BADGE_OUTLINE: &str = "TesseraBadgeOutline";

/// The hidden outline of a badge of `level` and its width, where the core declares one.
fn badge_outline(mtm: MainThreadMarker, level: Level) -> Option<(Retained<NSBox>, f64)> {
    let drawn = DrawnValues::for_design(Design::MacOs);
    let width = f64::from(drawn.nav_badge.outline(level)?);
    let outline = NSBox::new(mtm);
    crate::preferences::widgets::style_surface(
        &outline,
        None,
        Some((
            width,
            &*crate::peers::system_color(drawn.sidebar_selection.text),
        )),
        Some(f64::from(drawn.nav_badge.pill.radius)),
    );
    outline.setIdentifier(Some(&NSString::from_str(BADGE_OUTLINE)));
    outline.setHidden(true);
    outline.setAccessibilityElement(false);
    outline.setWantsLayer(true);
    if let Some(layer) = outline.layer() {
        layer.setZPosition(1.0);
    }
    outline.setTranslatesAutoresizingMaskIntoConstraints(false);
    Some((outline, width))
}

/// Shows the badge outline of the cells of `row` while it is selected, in the colour of its text:
/// the light one of the system over an emphasized selection.
pub(super) fn outline_selected(row: &NSTableRowView) {
    let drawn = DrawnValues::for_design(Design::MacOs);
    let role = if row.isEmphasized() {
        Color::OnSelection
    } else {
        drawn.sidebar_selection.text
    };
    for cell in row.subviews().iter() {
        for view in cell.subviews().iter() {
            let ours = view
                .identifier()
                .is_some_and(|id| id.to_string() == BADGE_OUTLINE);
            if !ours {
                continue;
            }
            view.setHidden(!row.isSelected());
            if let Ok(outline) = view.downcast::<NSBox>() {
                outline.setBorderColor(&crate::peers::system_color(role));
            }
        }
    }
}

define_class!(
    // SAFETY: NSTableCellView supports subclassing. This class adds no stored state.
    #[unsafe(super(NSTableCellView, NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "TesseraSidebarSeparatorCell"]
    struct SeparatorCell;

    impl SeparatorCell {
        #[unsafe(method(viewDidMoveToSuperview))]
        fn moved_to_row(&self) {
            // SAFETY: The superclass callback takes and returns nothing.
            let () = unsafe { msg_send![super(self), viewDidMoveToSuperview] };
            // SAFETY: AppKit owns the hierarchy throughout this main-thread callback.
            let Some(row) = (unsafe { self.superview() }) else {
                return;
            };
            let Some(line) = self.subviews().firstObject() else {
                return;
            };
            // A source list indents the cell. The divider spans the row instead.
            let inset = f64::from(DrawnValues::for_design(Design::MacOs).sidebar_separator.inset);
            activate(&[
                line.leadingAnchor().constraintEqualToAnchor_constant(&row.leadingAnchor(), inset),
                line.trailingAnchor().constraintEqualToAnchor_constant(&row.trailingAnchor(), -inset),
            ]);
        }
    }
);

/// The final group divider extends beyond the indented cell to the row's margins.
pub(crate) fn separator_cell(mtm: MainThreadMarker, spacing: f64) -> Retained<NSTableCellView> {
    let (above, thickness, below) = separator_metrics(spacing);
    // SAFETY: The subclass inherits NSTableCellView's designated initialization.
    let cell: Retained<SeparatorCell> = unsafe { msg_send![SeparatorCell::alloc(mtm), init] };
    let cell = Retained::into_super(cell);
    cell.setClipsToBounds(false);
    cell.setAccessibilityElement(false);
    let line = NSBox::new(mtm);
    line.setBoxType(NSBoxType::Separator);
    line.setAccessibilityElement(false);
    line.setTranslatesAutoresizingMaskIntoConstraints(false);
    cell.addSubview(&line);
    activate(&[
        line.topAnchor()
            .constraintEqualToAnchor_constant(&cell.topAnchor(), above),
        line.heightAnchor().constraintEqualToConstant(thickness),
        cell.heightAnchor()
            .constraintEqualToConstant(above + thickness + below),
    ]);
    cell
}

/// A cell of the source list: the SF Symbol (pages only), the name and the badge (pages only).
pub(crate) fn sidebar_cell(
    mtm: MainThreadMarker,
    title: &str,
    symbol: Option<&str>,
    badge: Option<(&str, Level)>,
    accessible: Option<&str>,
) -> Retained<NSTableCellView> {
    let cell = NSTableCellView::new(mtm);
    let row_height = f64::from(AppKitTable.metric(Measure::NavRowHeight));
    let icon_size = f64::from(AppKitTable.metric(Measure::NavIconSize));
    let tight = f64::from(AppKitTable.spacing(Spacing::Tight));
    // The core caps the sidebar width; longer names wrap inside the column.
    let name = NSTextField::labelWithString(&NSString::from_str(title), mtm);
    name.setMaximumNumberOfLines(0);
    name.setLineBreakMode(NSLineBreakMode::ByWordWrapping);
    name.setContentCompressionResistancePriority_forOrientation(
        AppKitTable.metric(Measure::RowTextCompressionResistance) as f32,
        NSLayoutConstraintOrientation::Horizontal,
    );
    // The tip names the page whole.
    cell.setToolTip(Some(&NSString::from_str(title)));
    // A badged row reads as the shared tree names it.
    if let Some(label) = accessible {
        super::super::set_accessibility_label(&*name, label);
    }
    name.setTranslatesAutoresizingMaskIntoConstraints(false);
    cell.addSubview(&name);
    // SAFETY: `name` is a subview of the cell, as `textField` requires.
    unsafe { cell.setTextField(Some(&name)) };
    let Some(symbol) = symbol else {
        // A group header: small and secondary, like the headings of System Settings.
        name.setFont(Some(&sidebar_header_font()));
        name.setTextColor(Some(&NSColor::secondaryLabelColor()));
        activate(&[
            name.leadingAnchor()
                .constraintEqualToAnchor_constant(&cell.leadingAnchor(), heading_indent()),
            name.trailingAnchor()
                .constraintLessThanOrEqualToAnchor(&cell.trailingAnchor()),
            // `.nav-caption { padding: 12px 10px 4px }`: the row's padding above, the tight space
            // below.
            name.topAnchor().constraintEqualToAnchor_constant(
                &cell.topAnchor(),
                f64::from(AppKitTable.spacing(Spacing::RowPadV)),
            ),
            name.bottomAnchor()
                .constraintLessThanOrEqualToAnchor_constant(&cell.bottomAnchor(), -tight),
            // The caption box of is as tall as the line it holds: a label of
            // AppKit is shorter, and the rows under it would rise.
            cell.heightAnchor()
                .constraintGreaterThanOrEqualToConstant(caption_box_height()),
        ]);
        return cell;
    };
    let icon = NSImageView::new(mtm);
    icon.setImage(crate::preferences::widgets::system_symbol(symbol).as_deref());
    icon.setTranslatesAutoresizingMaskIntoConstraints(false);
    // A decoration: the page name beside it says the same.
    decorative(&icon);
    cell.addSubview(&icon);
    // SAFETY: `icon` is a subview of the cell, as `imageView` requires.
    unsafe { cell.setImageView(Some(&icon)) };
    activate(&[
        icon.leadingAnchor()
            .constraintEqualToAnchor_constant(&cell.leadingAnchor(), heading_indent()),
        icon.centerYAnchor()
            .constraintEqualToAnchor(&cell.centerYAnchor()),
        icon.widthAnchor().constraintEqualToConstant(icon_size),
        icon.heightAnchor().constraintEqualToConstant(icon_size),
        // Nav item: `NavRowHeight` tall, the icon 10 pt from the name.
        cell.heightAnchor()
            .constraintGreaterThanOrEqualToConstant(row_height),
        name.leadingAnchor().constraintEqualToAnchor_constant(
            &icon.trailingAnchor(),
            f64::from(AppKitTable.metric(Measure::SidebarIconGap)),
        ),
        name.trailingAnchor()
            .constraintLessThanOrEqualToAnchor(&cell.trailingAnchor()),
        // Centred on the icon.
        name.centerYAnchor()
            .constraintEqualToAnchor(&cell.centerYAnchor()),
        name.topAnchor()
            .constraintGreaterThanOrEqualToAnchor_constant(&cell.topAnchor(), tight),
        name.bottomAnchor()
            .constraintLessThanOrEqualToAnchor_constant(&cell.bottomAnchor(), -tight),
    ]);
    if let Some((text, level)) = badge {
        // `.nav-badge { margin-left: auto }`: the pill ends the row, the name gives way to it.
        let pill =
            crate::peers::nav_badge(mtm, &DrawnValues::for_design(Design::MacOs), level, text);
        pill.setTranslatesAutoresizingMaskIntoConstraints(false);
        pill.setWantsLayer(true);
        if let Some(layer) = pill.layer() {
            layer.setZPosition(1.0);
        }
        cell.addSubview(&pill);
        if let Some(outline) = badge_outline(mtm, level) {
            let (view, width) = outline;
            cell.addSubview_positioned_relativeTo(&view, NSWindowOrderingMode::Below, Some(&pill));
            activate(&[
                view.topAnchor()
                    .constraintEqualToAnchor_constant(&pill.topAnchor(), -width),
                view.bottomAnchor()
                    .constraintEqualToAnchor_constant(&pill.bottomAnchor(), width),
                view.leadingAnchor()
                    .constraintEqualToAnchor_constant(&pill.leadingAnchor(), -width),
                view.trailingAnchor()
                    .constraintEqualToAnchor_constant(&pill.trailingAnchor(), width),
            ]);
        }
        activate(&[
            pill.trailingAnchor()
                .constraintEqualToAnchor_constant(&cell.trailingAnchor(), -heading_indent()),
            pill.centerYAnchor()
                .constraintEqualToAnchor(&cell.centerYAnchor()),
            name.trailingAnchor()
                .constraintLessThanOrEqualToAnchor_constant(&pill.leadingAnchor(), -tight),
        ]);
    }
    cell
}

#[test]
fn separator_spacing_is_counted_once() {
    let spacing = f64::from(AppKitTable.spacing(Spacing::Tight));
    for gap in [0.0, spacing] {
        let (above, thickness, below) = separator_metrics(gap);
        tessera_ui_test_support::assert_eq!(
            (gap + above, thickness, gap + below),
            (10.0, 1.0, 4.0)
        );
    }
}
