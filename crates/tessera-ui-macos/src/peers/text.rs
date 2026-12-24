// SPDX-License-Identifier: GPL-3.0-or-later
//! Labels, headings and informational text.

use std::cell::Cell;

use objc2::runtime::AnyObject;
use objc2::{
    AllocAnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
};
use objc2_app_kit::{
    NSAccessibility, NSBaselineOffsetAttributeName, NSFont, NSFontAttributeName,
    NSForegroundColorAttributeName, NSLayoutConstraintOrientation, NSLayoutPriorityRequired,
    NSMutableParagraphStyle, NSParagraphStyle, NSParagraphStyleAttributeName, NSTextAlignment,
    NSTextField, NSTextView,
};
use objc2_foundation::{
    NSAttributedString, NSDictionary, NSInteger, NSMutableAttributedString, NSNumber, NSRect,
    NSSize, NSString,
};
use tessera_ui::toolkit::component::{HeadingLevel, Level, Look, NodeKind, TagTone};
use tessera_ui::toolkit::drawn::TagValues;
use tessera_ui::toolkit::factory::ResolvedNode;
use tessera_ui::toolkit::layout::{Align, SizeRule, TranslationTable, Weight};
use tessera_ui::toolkit::names::{Color, Text, Tint};

use super::chip::{PillLook, pill, scheme_color};
use super::factory::AppKitFactory;
use super::helpers::{declared_color, tinted};
use super::native::{Built, Native};
use super::peer::AppKitPeer;
use crate::peers::helpers::{child, container};
use crate::preferences::widgets::{self};
use tessera_ui::toolkit::layout::child_form;
use tessera_ui_tables::macos::{AppKitTable, font_size, font_weight_scale};

define_class!(
    // SAFETY: the view and its height cache are used only on the AppKit main thread.
    #[unsafe(super(NSTextView))]
    #[thread_kind = MainThreadOnly]
    #[name = "TesseraReportTextView"]
    #[ivars = Cell<f64>]
    struct ReportTextView;

    impl ReportTextView {
        #[unsafe(method(intrinsicContentSize))]
        fn intrinsic_content_size(&self) -> NSSize {
            NSSize::new(-1.0, self.ivars().get())
        }

        #[unsafe(method(layout))]
        fn layout(&self) {
            // SAFETY: forwarding the layout request to NSTextView.
            unsafe { let _: () = msg_send![super(self), layout]; }
            // SAFETY: both objects belong to this live text view.
            if let (Some(manager), Some(container)) = unsafe { (self.layoutManager(), self.textContainer()) } {
                manager.ensureLayoutForTextContainer(&container);
                let height = (manager.usedRectForTextContainer(&container).size.height
                    + 2.0 * self.textContainerInset().height).ceil();
                if self.ivars().replace(height) != height {
                    self.invalidateIntrinsicContentSize();
                }
            }
        }
    }
);

impl ReportTextView {
    fn new(mtm: MainThreadMarker) -> objc2::rc::Retained<Self> {
        let view = Self::alloc(mtm).set_ivars(Cell::new(0.0));
        // SAFETY: this is a freshly allocated NSTextView subclass.
        let view: objc2::rc::Retained<Self> =
            unsafe { msg_send![super(view), initWithFrame: NSRect::ZERO] };
        view.setHorizontallyResizable(false);
        view.setVerticallyResizable(true);
        // SAFETY: the text container belongs to the live view.
        if let Some(container) = unsafe { view.textContainer() } {
            container.setWidthTracksTextView(true);
        }
        view
    }
}

/// Draws `text` in `field` on the line height the core declares for the role of the field's
/// font ([`Text::line_height_permille`], read through the table's `text`): every line of a
/// paragraph is that tall and its glyphs sit in the middle of it, as CSS leads a line. A font
/// that is no role's is a pill's share of one: it keeps the line the pill declared for it, and
/// a field that wears no line keeps its natural one.
pub(super) fn show_text(field: &NSTextField, text: &NSString) {
    let Some(font) = field.font() else {
        return field.setStringValue(text);
    };
    let line = match Text::ALL
        .iter()
        .copied()
        .find(|role| font_size(*role) == font.pointSize())
    {
        Some(role) => AppKitTable.text(role).ceil(),
        None => match declared_line(field) {
            Some(line) => line,
            None => return field.setStringValue(text),
        },
    };
    draw_line(field, text, line);
}

/// The line `field`'s own paragraph declares (`line-height`), `None` when what it shows
/// declares none: a pill's label wears one from the moment its peer makes it.
fn declared_line(field: &NSTextField) -> Option<f64> {
    let shown = field.attributedStringValue();
    if shown.length() == 0 {
        return None;
    }
    // SAFETY: the attribute name is an AppKit constant, the paragraph style it names is an
    // `NSParagraphStyle`, and the effective-range pointer may be null.
    let style = unsafe {
        shown.attribute_atIndex_effectiveRange(
            NSParagraphStyleAttributeName,
            0,
            std::ptr::null_mut(),
        )
    }?;
    let style = style.downcast_ref::<NSParagraphStyle>()?;
    let line = style.minimumLineHeight();
    ((line > 0.0) && line == style.maximumLineHeight()).then_some(line)
}

/// Draws `text` in `field` on the line `line` tall: every line of a paragraph is that tall and
/// its glyphs sit in the middle of it, as CSS leads a line.
fn draw_line(field: &NSTextField, text: &NSString, line: f64) {
    let Some(font) = field.font() else {
        return field.setStringValue(text);
    };
    let natural = (font.ascender() - font.descender() + font.leading()).ceil();
    let style = NSMutableParagraphStyle::new();
    style.setMinimumLineHeight(line);
    style.setMaximumLineHeight(line);
    style.setLineBreakMode(field.lineBreakMode());
    style.setAlignment(field.alignment());
    let lift = NSNumber::new_f64((line - natural) / 2.0);
    let color = field.textColor();
    let mut keys = vec![
        // SAFETY: constants of AppKit, read as the keys of an attribute dictionary.
        unsafe { NSFontAttributeName },
        // SAFETY: as above.
        unsafe { NSParagraphStyleAttributeName },
        // SAFETY: as above.
        unsafe { NSBaselineOffsetAttributeName },
    ];
    let mut values: Vec<&AnyObject> = vec![&font, &style, &lift];
    if let Some(color) = &color {
        // SAFETY: as above.
        keys.push(unsafe { NSForegroundColorAttributeName });
        values.push(color);
    }
    let attributes = NSDictionary::<NSString, AnyObject>::from_slices(&keys, &values);
    // SAFETY: every value is an object of the class its attribute name asks for.
    let shown = unsafe {
        NSAttributedString::initWithString_attributes(
            NSAttributedString::alloc(),
            text,
            Some(&attributes),
        )
    };
    field.setAttributedStringValue(&shown);
}

/// Sets the part `code` of the text `field` shows in the fixed-width system font at the size of
/// the rest (`<code>`). A text without that part is left as it is.
pub(super) fn show_code(field: &NSTextField, code: &str) {
    let shown = field.attributedStringValue();
    let range = shown.string().rangeOfString(&NSString::from_str(code));
    if range.length == 0 {
        return;
    }
    let size = field
        .font()
        .map_or_else(|| font_size(Text::Body), |font| font.pointSize());
    let mono = NSFont::monospacedSystemFontOfSize_weight(size, font_weight_scale(400));
    let marked = NSMutableAttributedString::initWithAttributedString(
        NSMutableAttributedString::alloc(),
        &shown,
    );
    // SAFETY: the font attribute takes an `NSFont`; the range was found in this string.
    unsafe { marked.addAttribute_value_range(NSFontAttributeName, &mono, range) };
    field.setAttributedStringValue(&marked);
}

/// The level at which the node's text heads what follows it, as the tree declares it.
pub(super) fn heading_level(node: &ResolvedNode) -> Option<NSInteger> {
    node.heading.map(|level| match level {
        HeadingLevel::One => 1,
        HeadingLevel::Two => 2,
        HeadingLevel::Three => 3,
    })
}

/// The system color of a semantic name, whole.
fn system(color: Color) -> objc2::rc::Retained<objc2_app_kit::NSColor> {
    tinted(Tint {
        color,
        percent: 100,
    })
}

pub(super) fn label_rgb(dark: bool, card: [u8; 3]) -> [u8; 3] {
    use tessera_ui::toolkit::names::ColorScheme;
    let scheme = if dark {
        ColorScheme::Dark
    } else {
        ColorScheme::Light
    };
    tessera_ui::accent::legible_text(super::controls::accent_rgb(dark), &[card], scheme)
}

fn accent_label() -> objc2::rc::Retained<objc2_app_kit::NSColor> {
    declared_color(|dark| label_rgb(dark, super::controls::card_rgb(dark)))
}

/// The ink of a muted tag and of the key of the search (`--muted`): at their size the secondary
/// label of the system reads too faint on a light card.
pub(crate) fn tag_ink() -> objc2::rc::Retained<objc2_app_kit::NSColor> {
    declared_color(AppKitTable::muted)
}

/// The pill a fact is drawn in, as its look declares: the effect of a rule, an expression
/// written as code, or a tag. `None` for a fact drawn as plain text.
fn pill_look(node: &ResolvedNode) -> Option<PillLook<'_>> {
    let drawn = &*node.drawn;
    // The size the pill's text is drawn at: the role the node declares, when it declares one
    // (the badge of a card title is a share of the title's size).
    let role = child(node).text.unwrap_or(Text::Body);
    // The theme's accent, never a fixed brand value.
    let accent = || system(Color::Accent);
    Some(match node.look {
        Look::Effect => PillLook {
            values: &drawn.rules.effect,
            fill: Some(scheme_color(drawn, |scheme| scheme.accent_soft)),
            outline: accent(),
            // The accent drawn to 4.5:1 on its own soft fill (`accent_soft_ink`).
            ink: scheme_color(drawn, |scheme| scheme.accent_soft_ink),
            role,
        },
        Look::Code => PillLook {
            values: &drawn.rules.code,
            // `--field`: the fill the core declares for a field the reader reads code in.
            fill: Some(scheme_color(drawn, |scheme| scheme.field)),
            outline: system(Color::Separator),
            ink: system(Color::Text),
            role: Text::Mono,
        },
        Look::Command => PillLook {
            values: &drawn.well.code,
            fill: Some(scheme_color(drawn, |scheme| scheme.field)),
            outline: system(Color::Separator),
            ink: system(Color::Text),
            role: Text::Mono,
        },
        Look::Tag(TagTone::Muted) => PillLook {
            values: &drawn.areas.tag,
            fill: None,
            outline: system(Color::Separator),
            // A tag whose node asks for the text ink (`.pro-status`) reads as text.
            ink: match child(node).ink {
                Some(Color::Text) => system(Color::Text),
                _ => tag_ink(),
            },
            role,
        },
        Look::Tag(TagTone::Brand) => PillLook {
            values: &drawn.areas.tag,
            fill: None,
            outline: accent(),
            ink: accent_label(),
            role,
        },
        // The mark of the card the user is on: the accent's outline and ink on the card.
        Look::Here => PillLook {
            values: &drawn.areas.here,
            fill: None,
            outline: accent(),
            ink: accent_label(),
            role,
        },
        // A key cap is drawn as the recorder draws its caps (`keycap_peer`), not as a pill.
        Look::Plain
        | Look::IconTile
        | Look::Checkbox
        | Look::CaptionedCheckbox
        | Look::AreaCard
        | Look::Keycap => {
            return None;
        }
        // The badge at the end of a sidebar row: filled in its level's colour, no outline.
        Look::NavBadge(level) => super::chip::nav_badge_look(drawn, level, role),
        Look::RowList
        | Look::WindowRow
        | Look::MonitorScope
        | Look::MonitorScopeHead
        | Look::ListFilter
        | Look::SearchField
        | Look::EmptyList
        | Look::SelectionBar
        | Look::AddRow
        | Look::Tester
        | Look::Verdict
        | Look::RuleRow
        | Look::Reach
        | Look::Segmented
        | Look::Levels
        | Look::Carded
        | Look::FormRow
        | Look::ShortcutRow
        | Look::Pad
        | Look::Identity
        | Look::Help
        | Look::BannerDetail
        | Look::BannerTitle
        | Look::StatusBanner
        | Look::StatusLine
        | Look::Boxed
        | Look::CycleRow
        | Look::MatrixRow
        | Look::MatrixHead
        | Look::CatalogCard
        | Look::Catalog
        | Look::ReachItem
        | Look::FormHeading
        | Look::Borderless
        | Look::Muted
        | Look::KnobLine
        | Look::Detail
        | Look::Knobs
        | Look::Actions
        | Look::Knob
        | Look::Headed
        | Look::Report
        | Look::CardEdge
        | Look::TesterTitle
        | Look::VerdictLines
        | Look::VerdictLine => return None,
    })
}

/// The values of a pill whose text is drawn on the line `least` tall, with its radius at most
/// half its height: AppKit draws pointed ends on a box rounded past that, and the text then
/// touches the outline. The line is the one the core lays the pill's text on (`line-height`),
/// so the box is that line, the declared padding and the outline around it. AppKit draws the
/// outline inside the box, so the padding carries it too.
fn fitted(values: &TagValues, least: f64) -> TagValues {
    // The cast saturates; the padding is a few points.
    let padding_block = values.padding_block + values.border_width;
    let half = ((least + 2.0 * f64::from(padding_block)) / 2.0).floor();
    TagValues {
        padding_block,
        // The cast saturates; `half` is a small positive number.
        radius: values.radius.min(half as u32),
        ..*values
    }
}

/// The weight the platform draws the heading at `level` in: the one the node asks for, or the
/// page's own, or a group's.
pub(super) fn heading_weight(node: &ResolvedNode, level: NSInteger) -> Weight {
    node.heading_weight(u8::try_from(level).unwrap_or(u8::MAX))
}

impl AppKitFactory {
    pub(super) fn label_of(&mut self, node: &ResolvedNode, kind: NodeKind) -> AppKitPeer {
        let label = match heading_level(node) {
            Some(level) => widgets::heading_with_level(
                self.mtm,
                "",
                // The size of the role the node declares (a small heading is a caption).
                child(node)
                    .text
                    .map_or(NSFont::smallSystemFontSize(), font_size),
                level,
                heading_weight(node, level),
            ),
            None => {
                let label = widgets::label(self.mtm, "", false);
                // The text is drawn in the size of the role the node declares, the line the
                // core lays it out on.
                if let Some(role) = child(node).text.filter(|role| *role != Text::Body) {
                    let size = font_size(role);
                    let font = match role {
                        Text::Mono => NSFont::userFixedPitchFontOfSize(size),
                        _ => None,
                    }
                    .unwrap_or_else(|| NSFont::systemFontOfSize(size));
                    label.setFont(Some(&font));
                }
                label
            }
        };
        // A text the core gives a width by name (the place number of a cycle row) is that wide,
        // centred in it when the core says so. The alignment is set before the text: `show_text`
        // keeps the one the field has.
        if let SizeRule::Metric(width) = child(node).size {
            label
                .widthAnchor()
                .constraintEqualToConstant(f64::from(self.table.metric(width)))
                .setActive(true);
            if child_form(&node.layout, false).text_align == Align::Center {
                label.setAlignment(NSTextAlignment::Center);
            }
        }
        // A text is as high as its lines: the room a taller row leaves stays under it, past the 751
        // at which a row holds its foot.
        label.setContentHuggingPriority_forOrientation(
            752.0,
            NSLayoutConstraintOrientation::Vertical,
        );
        // A unit after a number, or the words of a verdict line (`what`, before its cause), keep
        // their whole text: the text beside them gives way first.
        if self.row_part(node, kind) || (kind == NodeKind::Info && heading_level(node).is_none()) {
            label.setContentCompressionResistancePriority_forOrientation(
                NSLayoutPriorityRequired,
                NSLayoutConstraintOrientation::Horizontal,
            );
        }
        self.peer(node, kind, Built::view(label))
    }

    pub(super) fn pill_peer(&mut self, node: &ResolvedNode) -> Option<AppKitPeer> {
        let mut look = pill_look(node)?;
        // As tall as the line the core lays the pill's own text on, which the role sizes.
        let size = font_size(look.role) * f64::from(look.values.text_percent) / 100.0;
        let least = size * f64::from(look.role.line_height_permille()) / 1000.0;
        let values = fitted(look.values, least);
        look.values = &values;
        let (outer, label) = pill(self.mtm, &look);
        // The label draws the node's text on that line, and keeps the line when the text is
        // shown again (`show_text` reads it back from the paragraph).
        if let Some(text) = &node.text {
            draw_line(&label, &NSString::from_str(text), least);
        }
        let built = Built {
            native: Native::Titled {
                outer,
                label,
                text: true,
                card: None,
            },
            slot: None,
            owner: None,
        };
        Some(self.peer(node, node.kind, built))
    }

    /// A key the page names, drawn as the key caps of the recorder are: the label inside
    /// shows the node's text, so a new key reaches it without a new peer.
    fn keycap_peer(&mut self, node: &ResolvedNode) -> AppKitPeer {
        let outer = widgets::stack::stack(self.mtm, widgets::stack::Axis::Horizontal, 0.0);
        let (surface, label) = super::chip::cap(
            self.mtm,
            &node.drawn.keycap,
            node.text.as_deref().unwrap_or_default(),
        );
        outer.addArrangedSubview(&surface);
        // A cap is as wide and as tall as its key, as a pill is.
        for orientation in [
            NSLayoutConstraintOrientation::Vertical,
            NSLayoutConstraintOrientation::Horizontal,
        ] {
            outer.setHuggingPriority_forOrientation(NSLayoutPriorityRequired, orientation);
        }
        let built = Built {
            native: Native::Titled {
                outer,
                label,
                text: true,
                card: None,
            },
            slot: None,
            owner: None,
        };
        self.peer(node, NodeKind::Info, built)
    }

    pub(super) fn realize_info(&mut self, node: &ResolvedNode) -> AppKitPeer {
        if node.look == Look::Keycap {
            return self.keycap_peer(node);
        }
        if node.look == Look::Report {
            let view = ReportTextView::new(self.mtm);
            view.setEditable(false);
            view.setSelectable(node.selectable);
            view.setDrawsBackground(true);
            view.setBackgroundColor(&system(Color::Field));
            let role = child(node).text.unwrap_or(Text::Body);
            let font = NSFont::userFixedPitchFontOfSize(font_size(role))
                .unwrap_or_else(|| NSFont::systemFontOfSize(font_size(role)));
            view.setFont(Some(&font));
            let inset = container(node)
                .pad_name
                .map_or(0.0, |pad| f64::from(self.table.spacing(pad)));
            view.setTextContainerInset(NSSize::new(inset, inset));
            view.setWantsLayer(true);
            if let Some(layer) = view.layer() {
                layer.setCornerRadius(f64::from(node.drawn.control_radius));
                layer.setMasksToBounds(true);
            }
            return self.peer(
                node,
                NodeKind::Info,
                Built::view(objc2::rc::Retained::into_super(view)),
            );
        }
        if node.parent.as_ref() == Some(&tessera_ui::preferences::pages::nav::list_id()) {
            return self.realize_nav_group(node);
        }
        if self.hidden.contains(&node.id) {
            // The title that opens a page: the window title names the page and the window's
            // own level-1 heading is the one VoiceOver lists, so the page draws no second
            // one. A hidden label takes no room in the stack.
            let label = widgets::label(self.mtm, "", false);
            label.setHidden(true);
            return self.peer(node, NodeKind::Info, Built::view(label));
        }
        if let Some(peer) = self.pill_peer(node) {
            return peer;
        }
        let peer = self.label_of(node, NodeKind::Info);
        // A fact that is true now (where a layout is in use) is drawn in the accent's ink.
        if node.level == Level::Success
            && let Some(label) = peer
                .native
                .view()
                .and_then(|view| view.downcast_ref::<NSTextField>())
        {
            label.setTextColor(Some(&accent_label()));
            // The shown text carries the colour it was set in; set it again in the accent's.
            // Text and empty from the node the core delivered (no control readback).
            let text = node
                .text
                .as_deref()
                .map_or_else(NSString::new, NSString::from_str);
            show_text(label, &text);
        }
        // A text that only pictures what its row says (an arrow, the place of a rule beside
        // its handle) is no element of its own.
        if node.decorative
            && let Some(view) = peer.native.view()
        {
            view.setAccessibilityElement(false);
        }
        peer
    }
}

#[cfg(test)]
mod tests {
    use objc2_app_kit::NSFont;
    use tessera_ui_tables::macos::SYSTEM_FONT_SIZE;

    /// The neutral table holds AppKit's body size as a constant so every host computes macOS
    /// geometry; this host check keeps that constant equal to the size AppKit reports.
    #[test]
    fn table_body_size_is_the_appkit_system_font_size() {
        assert!((NSFont::systemFontSize() - SYSTEM_FONT_SIZE).abs() < f64::EPSILON);
    }
}
