// SPDX-License-Identifier: GPL-3.0-or-later
use crate::common::placed;
use crate::common::settle;

use std::rc::Rc;

use objc2::rc::Retained;
use objc2::{MainThreadMarker, Message};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSBox, NSScrollView, NSTextField, NSView,
    NSWindow,
};
use objc2_foundation::NSSize;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::{
    McpToolRow, OpenWindows, PreferencesChange, PreferencesModel, WorkspaceAssignmentRow,
    WorkspaceLayoutRow,
};
use tessera_ui::{ActionBus, PreferencesHost};
use tessera_ui_macos::AppKitRuntimeAdapter;

fn model() -> PreferencesModel {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.drawn = DrawnValues::for_design(tessera_ui::Design::MacOs);
    model.outputs = vec!["DP-1".to_owned(), "HDMI-1".to_owned()];
    model.workspace_layout_rows = (0..3)
        .map(|workspace| WorkspaceLayoutRow {
            workspace,
            name: format!("{}", workspace + 1),
            layout: LayoutId::Tall,
        })
        .collect();
    model.floating.applications = ["firefox".to_owned()]
        .into_iter()
        .map(|bundle_id| tessera_settings::FloatingBundle {
            bundle_id,
            window_titles: Vec::new(),
            enabled: true,
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        })
        .collect();
    model.workspace_assignment_rows = [("slack", 1), ("mail", 0)]
        .into_iter()
        .map(|(id, workspace)| WorkspaceAssignmentRow {
            enabled: true,
            id: id.to_owned(),
            window_titles: Vec::new(),
            destination: tessera_core::rules::RuleDestination::named(
                tessera_core::model::WorkspaceId::new(workspace),
            ),
        })
        .collect();
    model.general.mcp_enabled = true;
    model.general.mcp_mode = tessera_settings::McpMode::Control;
    model.general.mcp_tools = vec![McpToolRow {
        name: "list_windows".to_owned(),
        mutates: false,
    }];
    model
}

fn adapter() -> AppKitRuntimeAdapter {
    let adapter = AppKitRuntimeAdapter::new();
    crate::common::grant(&adapter);
    adapter.configure_preferences(
        model(),
        Rc::new(model),
        Rc::new(|| {
            OpenWindows::Listed(vec![
                placed("Firefox", 1, 0),
                placed("Mail", 2, 0),
                placed("Calc", 3, 1),
            ])
        }),
        None,
        Rc::new(|_: PreferencesChange| Ok(())),
    );
    adapter
}

use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::layout::TranslationTable;
use tessera_ui::toolkit::names::{Measure, Spacing, Text};
use tessera_ui_tables::macos::{AppKitTable, font_size};

/// A gap or padding of the page, as the table gives it.
fn space(name: Spacing) -> f64 {
    f64::from(AppKitTable.spacing(name))
}
fn row_min_height() -> f64 {
    f64::from(AppKitTable.metric(Measure::MinRowHeight))
}
/// The size of a heading, and of the help line under a title: the table's text roles.
fn heading_size() -> f64 {
    font_size(Text::Heading)
}
fn help_size() -> f64 {
    font_size(Text::Caption)
}

fn class_of(view: &NSView) -> String {
    view.class().name().to_string_lossy().into_owned()
}

/// What the walk keeps of a view: its alignment rectangle in the page's coordinates (the
/// frame of a label is wider than the text it aligns to).
#[derive(Clone, Debug)]
struct Item {
    class: String,
    rect: CGRect,
    text: String,
    size: f64,
    in_card: bool,
    /// Inside a wrapping board, whose cards keep their natural width: the board is what
    /// spans the column.
    in_board: bool,
}

impl Item {
    fn is_card(&self) -> bool {
        self.class == "TesseraPrefsCardView" || self.class == "TesseraPrefsBannerView"
    }
    fn is_board(&self) -> bool {
        self.class == "TesseraWrapBoard"
    }
    /// The edges of the room the item takes in the column: a card with the margin it keeps
    /// outside its frame, a board as it is.
    fn column_edges(&self) -> (f64, f64) {
        (self.rect.origin.x, self.right())
    }
    fn is_heading(&self) -> bool {
        self.class == "TesseraHeadingField"
    }
    fn right(&self) -> f64 {
        self.rect.origin.x + self.rect.size.width
    }
    fn bottom(&self) -> f64 {
        self.rect.origin.y + self.rect.size.height
    }
}

/// The rectangle a view is seen in, in the page's coordinates: a label draws its text 2 pt
/// in from its frame (the inset of its cell), and that is where its text starts.
fn aligned(view: &NSView, doc: &NSView) -> CGRect {
    let mut rect = view.frame();
    if let Some(field) = view.downcast_ref::<NSTextField>()
        && !field.isBezeled()
        && !field.isEditable()
    {
        rect = CGRect::new(
            CGPoint::new(rect.origin.x + AppKitTable.label_inset(), rect.origin.y),
            CGSize::new(
                rect.size.width - 2.0 * AppKitTable.label_inset(),
                rect.size.height,
            ),
        );
    }
    // SAFETY: a plain getter of a view of the window, on the main thread.
    match unsafe { view.superview() } {
        Some(parent) => parent.convertRect_toView(rect, Some(doc)),
        None => rect,
    }
}

fn collect(view: &NSView, doc: &NSView, in_card: bool, in_board: bool, out: &mut Vec<Item>) {
    if view.isHidden() {
        return;
    }
    let class = class_of(view);
    let (text, size) = view
        .downcast_ref::<NSTextField>()
        .map(|field| {
            (
                field.stringValue().to_string(),
                // A monospaced line is a command to copy, not a line of help.
                field.font().map_or(0.0, |font| {
                    if font.isFixedPitch() {
                        0.0
                    } else {
                        font.pointSize()
                    }
                }),
            )
        })
        .unwrap_or_default();
    let item = Item {
        class,
        rect: aligned(view, doc),
        text,
        size,
        in_card,
        in_board,
    };
    let inside = in_card || item.is_card();
    let in_board = in_board || item.is_board();
    out.push(item);
    for child in box_children(view) {
        collect(&child, doc, inside, in_board, out);
    }
}

/// The subviews of `view`, looking through the views an NSBox puts between itself and its
/// content (its private background view and its contentView): those wrappers are not rows.
fn box_children(view: &NSView) -> Vec<Retained<NSView>> {
    let content = view.downcast_ref::<NSBox>().and_then(|b| b.contentView());
    let mut children = Vec::new();
    for child in view.subviews() {
        let wrapper = class_of(&child).contains("NSBoxCustomView")
            || content.as_deref().is_some_and(|c| std::ptr::eq(c, &*child));
        if wrapper {
            // The private view holds the contentView, which holds the children.
            for grand in child.subviews() {
                if content.as_deref().is_some_and(|c| std::ptr::eq(c, &*grand)) {
                    children.extend(grand.subviews());
                } else {
                    children.push(grand);
                }
            }
        } else {
            children.push(child);
        }
    }
    children
}

fn near(what: &str, got: f64, want: f64, findings: &mut Vec<String>) {
    if (got - want).abs() > 0.51 {
        findings.push(format!("{what}: {got:.1} pt, want {want:.1} pt"));
    }
}
