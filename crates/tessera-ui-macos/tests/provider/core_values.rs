// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "macos")]
//! 1.5 (AppKit): the provider repeats no value the core decides. The reference trees and the
//! control/rule-editor tree are realized through the AppKit factory; what its live views show
//! is compared by the shared harness with the core's own decision functions.

use crate::{common, mac_hud};

use std::sync::Arc;

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{
    NSAccessibility, NSAppearanceCustomization, NSApplication, NSApplicationActivationPolicy,
    NSButton, NSCellImagePosition, NSColorSpace, NSColorWell, NSMenuItem, NSPopUpButton,
    NSTableCellView, NSTableView, NSTextField, NSView, NSWindow,
};
use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType};
use objc2_foundation::NSString;
use tessera_i18n::Localizer;
use tessera_ui::UnsupportedOpener;
use tessera_ui::preferences::chord::NamedKey;
use tessera_ui::preferences::chord::{ChordKey, ChordMods};
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::window_controller::WindowInput;
use tessera_ui::toolkit::component::NodeKind;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui::toolkit::reference::reference_trees;
use tessera_ui_macos::AxRole;
use tessera_ui_macos::peers::{AppKitFactory, PeerRecord};
use tessera_ui_macos::preferences::widgets::DialogContent;
use tessera_ui_macos::profile::AppKitRole;
use tessera_ui_test_support::adapters::FakeSystemAppearance;
use tessera_ui_test_support::conformance::{
    AccessibleFacts, NativeKeyboard, NativeRecorder, RecorderOutcome, assert_hud_conforms,
    assert_hud_plays_timeline, assert_keyboard_conforms, assert_recorder_follows_core,
};
use tessera_ui_test_support::conformance::{
    CONFORMANCE_COLOR, ProvidedNode, RealizedAccent, RealizedCycleRow,
    assert_accent_refresh_conforms, assert_cycle_rows_conform,
    assert_provider_repeats_no_core_value, contributed_page_tree, control_and_rule_form_tree,
    layout_suggestion_page_tree,
};

/// The button Return presses in `window`: its default button cell, the button whose key is
/// Return, or the one its dialog content answers Return with.
fn return_button(window: &NSWindow) -> Option<Retained<NSButton>> {
    window
        .defaultButtonCell()
        // SAFETY: the default cell of a live window, on the main thread.
        .and_then(|cell| unsafe { cell.controlView() })
        .and_then(|view| view.downcast::<NSButton>().ok())
        .or_else(|| window.contentView().and_then(|view| enter_in(&view)))
}

/// The button Return presses at or under `view`: one keyed to Return, or the one a dialog
/// content (opening a dialog may wrap it) answers Return with.
fn enter_in(view: &NSView) -> Option<Retained<NSButton>> {
    if let Some(button) = view.downcast_ref::<NSButton>()
        && button.keyEquivalent().to_string() == "\r"
    {
        return Some(objc2::Message::retain(button));
    }
    view.downcast_ref::<DialogContent>()
        .and_then(DialogContent::enter)
        .or_else(|| view.subviews().iter().find_map(|sub| enter_in(&sub)))
}
/// What the live object shows: a window's or button's title, a label's string, else its
/// accessibility label.
fn text_of(object: &AnyObject) -> String {
    if let Some(window) = object.downcast_ref::<NSWindow>() {
        return window.title().to_string();
    }
    if let Some(item) = object.downcast_ref::<NSMenuItem>() {
        return item.title().to_string();
    }
    // A select shows its chosen option; its own text is the name VoiceOver reads.
    if let Some(popup) = object.downcast_ref::<NSPopUpButton>() {
        return popup
            .accessibilityLabel()
            .map_or_else(String::new, |label| label.to_string());
    }
    if let Some(button) = object.downcast_ref::<NSButton>() {
        // The row recorder is display-only: its capture starts as the sheet starts it, then it draws its prompt.
        if object.class().name().to_str() == Ok("TesseraShortcutRecorder") {
            tessera_ui_macos::peers::begin_capture(button);
            return label_in(button).unwrap_or_default();
        }
        let title = button.title();
        // A button without a title (a chip, the add row) draws its text in a label inside it;
        // one that draws none (the recorder) has only the name VoiceOver reads.
        return if title.length() == 0 {
            label_in(button)
                .or_else(|| button.accessibilityLabel().map(|label| label.to_string()))
                .unwrap_or_default()
        } else {
            title.to_string()
        };
    }
    if let Some(field) = object.downcast_ref::<NSTextField>() {
        let value = field.stringValue();
        // An empty field shows its placeholder.
        return match field.placeholderString() {
            Some(placeholder) if value.length() == 0 => placeholder.to_string(),
            _ => value.to_string(),
        };
    }
    object
        .downcast_ref::<NSView>()
        .and_then(|view| view.accessibilityLabel())
        .map_or_else(String::new, |label| label.to_string())
}

/// The string of the first label inside `view`, depth first.
fn label_in(view: &NSView) -> Option<String> {
    view.subviews()
        .iter()
        .find_map(|sub| match sub.downcast_ref::<NSTextField>() {
            Some(field) => Some(field.stringValue().to_string()),
            None => label_in(&sub),
        })
}

/// The row body the live view draws: a row whose stack sits in a card (its box,
/// in the content view of that NSBox), a borderless button with a trailing chevron, else plain.
fn body_of(object: &AnyObject, is_row: bool) -> &'static str {
    if is_row
        && object
            .downcast_ref::<NSView>()
            // SAFETY: read on the main thread, where the view lives.
            .and_then(|view| unsafe { view.superview() })
            // SAFETY: as above. The card is an NSBox: the row sits in its content view.
            .and_then(|content| unsafe { content.superview() })
            .is_some_and(|parent| parent.class().name().to_str() == Ok("TesseraPrefsCardView"))
    {
        return "boxed";
    }
    if object.downcast_ref::<NSButton>().is_some_and(|button| {
        !button.isBordered() && button.imagePosition() == NSCellImagePosition::ImageTrailing
    }) {
        return "link";
    }
    "plain"
}

/// The text the cell of `row` in the sidebar table shows; the list itself (`row` -1) shows none.
fn row_text(table: &NSTableView, row: isize) -> String {
    if row < 0 {
        return String::new();
    }
    table
        .viewAtColumn_row_makeIfNecessary(0, row, true)
        .and_then(|view| view.downcast::<NSTableCellView>().ok())
        // SAFETY: the text field of a live cell, on the main thread.
        .and_then(|cell| unsafe { cell.textField() })
        .map_or_else(String::new, |field| field.stringValue().to_string())
}

pub fn page_notice_looks_and_values(mtm: MainThreadMarker) {
    use objc2_app_kit::NSImageView;
    let drawn = DrawnValues::for_design(tessera_ui::provider::Design::MacOs);
    let localizer = Localizer::with_locale("en");
    let mut realizer = Realizer::new(AppKitFactory::new(
        mtm,
        Arc::new(UnsupportedOpener),
        std::rc::Rc::new(|_| {}),
    ));
    tessera_ui_test_support::conformance::assert_page_notices(&drawn, 0, 0, |tree, level| {
        realizer
            .realize(tree, &drawn, &localizer, Placement::Containers)
            .expect("notice");
        let band = realizer
            .factory()
            .view_of(&tree.root().id)
            .expect("notice view");
        let children = band.subviews();
        let mut icons = children
            .iter()
            .filter_map(|view| view.downcast::<NSImageView>().ok());
        let icon = icons.next().expect("notice icon");
        assert!(icons.next().is_none());
        // The picture itself is pinned by `every_symbol_node_draws_the_neutral_picture`.
        assert!(
            !icon.image().expect("glyph").isTemplate(),
            "the icon keeps its colours at {level:?}"
        );
        let label = children
            .iter()
            .find_map(|view| view.downcast::<NSTextField>().ok())
            .expect("notice caption");
        let spoken = label
            .accessibilityLabel()
            .expect("spoken notice")
            .to_string();
        ((band, icon), spoken)
    });
}

pub fn run() {
    common::keep_the_focus();
    tessera_ui_test_support::conformance::assert_undo_conforms::<tessera_ui_macos::AppKitProfile>();
    let mtm = MainThreadMarker::new().expect("runner must own the main thread");
    NSApplication::sharedApplication(mtm)
        .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    tessera_ui_macos::set_shown_window_policy(NSApplicationActivationPolicy::Accessory);
    page_notice_looks_and_values(mtm);
    check_reported_permission_accent();
    a_custom_accent_fills_the_slider_but_leaves_the_sidebar_native(mtm);
    assert!(common::run_case(
        mtm,
        "the_provider_repeats_no_value_the_core_decides",
        || {
            let localizer = Localizer::with_locale("en");
            welcome_window_returns_the_core_button_and_checkbox_events();
            let mut trees = reference_trees();
            trees.extend(tessera_ui_test_support::conformance::problem_trees());
            // The panel of the HUD and the notification of the system are no views of the factory.
            trees
                .retain(|tree| !matches!(tree.root().kind, NodeKind::Hud | NodeKind::Notification));
            trees.push(tessera_ui_test_support::conformance::welcome_window_tree());
            trees.push(control_and_rule_form_tree());
            trees.push(contributed_page_tree());
            trees.push(tessera_ui_test_support::conformance::broken_configuration_tree());
            trees.push(layout_suggestion_page_tree::<tessera_ui_macos::AppKitProfile>());
            trees.push(tessera_ui_test_support::conformance::swap_bands_tree());
            trees.extend([true, false].map(granted_page_tree));
            let mut provided = Vec::new();
            for tree in &trees {
                let mut realizer = Realizer::new(AppKitFactory::new(
                    mtm,
                    Arc::new(UnsupportedOpener),
                    std::rc::Rc::new(|_| {}),
                ));
                realizer
                    .realize(
                        tree,
                        &DrawnValues::DEFAULT,
                        &localizer,
                        Placement::Containers,
                    )
                    .expect("the tree realizes with container placement");
                let records = realizer.factory().peers();
                assert_permission_segment_colors(tree, &records);
                let peer_of = |button: &NSButton| {
                    records.iter().find(|record: &&PeerRecord| {
                        record.object.as_deref().is_some_and(|object| {
                            std::ptr::eq(object, AsRef::<AnyObject>::as_ref(button))
                        })
                    })
                };
                // The sidebar table stands for its list first, then for each of its rows in order.
                let mut table_rows: isize = -1;
                for record in &records {
                    let Some(object) = record.object.as_deref() else {
                        continue;
                    };
                    let id = record.id.to_string();
                    let key = id
                        .rsplit('/')
                        .next()
                        .and_then(|last| last.split_once(':'))
                        .map(|(_, key)| key.to_owned());
                    let default_button = object
                        .downcast_ref::<NSWindow>()
                        .and_then(return_button)
                        .and_then(|button| peer_of(&button))
                        .map(|peer| peer.id.to_string());
                    let kind = format!("{:?}", record.kind);
                    // A pull-down menu button always has its title item selected: only a choice has one.
                    let selected = (kind == "Choice")
                        .then(|| {
                            object
                                .downcast_ref::<NSPopUpButton>()
                                .and_then(|popup| usize::try_from(popup.indexOfSelectedItem()).ok())
                        })
                        .flatten();
                    provided.push(ProvidedNode {
                        id,
                        row_body: body_of(object, kind == "ListRow").to_owned(),
                        kind,
                        default_button,
                        key,
                        selected,
                        text: match object.downcast_ref::<NSTableView>() {
                            Some(table) => {
                                table_rows += 1;
                                row_text(table, table_rows - 1)
                            }
                            None if tree
                                .nodes()
                                .any(|n| n.id == record.id && n.shortcut_action) =>
                            {
                                label_in(object.downcast_ref::<NSButton>().unwrap())
                                    .unwrap_or_default()
                            }
                            None => text_of(object),
                        },
                    });
                }
            }
            // The menu of the tray is no view, and its text is the one of the icon in the menu bar.
            assert_provider_repeats_no_core_value(&trees, &localizer, &provided, &|node| {
                node.kind == NodeKind::TrayMenu
            });
        }
    ));
    assert!(common::run_case(
        mtm,
        "a_colour_node_is_the_native_colour_well_and_the_user_accent_paints",
        || {
            let localizer = Localizer::with_locale("en");
            let tree = control_and_rule_form_tree();
            let mut realizer = Realizer::new(AppKitFactory::new(
                mtm,
                Arc::new(UnsupportedOpener),
                std::rc::Rc::new(|_| {}),
            ));
            realizer
                .realize(
                    &tree,
                    &DrawnValues::DEFAULT,
                    &localizer,
                    Placement::Containers,
                )
                .expect("the tree realizes with container placement");
            let records = realizer.factory().peers();
            let well = records
                .iter()
                .filter(|record| format!("{:?}", record.kind) == "Color")
                .find_map(|record| {
                    record
                        .object
                        .as_deref()?
                        .downcast_ref::<NSColorWell>()
                        .map(objc2::Message::retain)
                })
                .expect("a Color node is an NSColorWell");
            let srgb = well
                .color()
                .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
                .expect("sRGB form");
            let shown = [
                srgb.redComponent(),
                srgb.greenComponent(),
                srgb.blueComponent(),
            ]
            .map(|c| (c * 255.0).round() as u8);
            assert_eq!(
                Some(shown),
                tessera_ui::accent::parse_hex_rgb(CONFORMANCE_COLOR),
                "the well shows the colour the core states"
            );
            // A mid-tone does not hold 3:1 on the selected sidebar row, so it is painted as the
            // core moves it for the scheme the application shows.
            tessera_ui::plugin::notify_accent(Some([0x80, 0x80, 0x80]));
            let painted = tessera_ui_macos::peers::accent_color()
                .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
                .expect("sRGB form");
            let shown = (painted.redComponent() * 255.0).round() as u8;
            let moved =
                [false, true].map(|dark| tessera_ui::accent::painted_accent([0x80; 3], dark)[0]);
            assert!(moved.contains(&shown), "{shown} is none of {moved:?}");
            tessera_ui::plugin::notify_accent(None);
        }
    ));
    assert!(common::run_case(
        mtm,
        "the_cycle_rows_draw_the_core_picture_box_and_no_number",
        || the_cycle_rows_draw_the_core_picture_box_and_no_number(mtm)
    ));
    assert!(common::run_case(
        mtm,
        "a_system_accent_change_repaints_the_open_previews",
        || a_system_accent_change_repaints_the_open_previews(mtm)
    ));
    assert!(common::run_case(
        mtm,
        "the_keyboard_reaches_the_core_and_the_focus_comes_back",
        the_keyboard_reaches_the_core_and_the_focus_comes_back
    ));
    assert!(common::run_case(
        mtm,
        "the_hud_shows_and_speaks_what_the_core_built",
        || the_hud_shows_and_speaks_what_the_core_built(mtm)
    ));
    assert!(common::run_case(
        mtm,
        "swap_offer_provider_shows_the_whole_offer_in_every_language",
        || swap_offer_provider_shows_the_whole_offer_in_every_language(mtm)
    ));
    assert!(common::run_case(
        mtm,
        "the_hud_panel_plays_the_core_timeline",
        || the_hud_panel_plays_the_core_timeline(mtm)
    ));
    assert!(common::run_case(
        mtm,
        "the_recorder_records_what_the_core_grammar_says",
        || the_recorder_records_what_the_core_grammar_says(mtm)
    ));
    assert!(common::run_case(
        mtm,
        "a_key_cap_takes_the_drawn_key_cap_values",
        || a_key_cap_takes_the_drawn_key_cap_values(mtm)
    ));
    assert!(common::run_case(
        mtm,
        "the_reorder_hint_draws_the_core_keycaps",
        || the_reorder_hint_draws_the_core_keycaps(mtm)
    ));
    assert!(common::run_case(
        mtm,
        "the_title_bar_and_the_granted_page_follow_the_permission",
        || the_title_bar_and_the_granted_page_follow_the_permission(mtm)
    ));
    assert!(common::run_case(
        mtm,
        "a_control_that_is_off_says_why",
        || a_control_that_is_off_says_why(mtm)
    ));
    assert!(common::the_person_kept_the_mac());
}

fn assert_permission_segment_colors(
    tree: &tessera_ui::toolkit::component::Tree,
    records: &[PeerRecord],
) -> usize {
    use tessera_ui::toolkit::names::ColorSpec;
    use tessera_ui_macos::peers::{segment_colors, spec_color};
    let mut checked = 0;
    for node in tree
        .nodes()
        .filter(|node| node.look == tessera_ui::toolkit::component::Look::Levels)
    {
        let peer = records
            .iter()
            .find(|r| r.id == node.id)
            .expect("levels peer");
        let actual = segment_colors(peer).expect("painted permission segments");
        let track = spec_color(ColorSpec::role(DrawnValues::DEFAULT.levels().0));
        let app = NSApplication::sharedApplication(
            MainThreadMarker::new().expect("AppKit's main thread"),
        );
        let dark = app
            .effectiveAppearance()
            .name()
            .to_string()
            .contains("Dark");
        let accent = tessera_ui::accent::raw_accent_in_force(dark)
            .or_else(tessera_ui_macos::peers::system_accent_rgb)
            .expect("the reported or native system accent");
        let (fill, ink) = tessera_ui::accent::accent_fill(accent);
        // The colours follow the appearance the control draws in, not that of this thread.
        let seen = std::cell::Cell::new(([[0; 3]; 4], [0; 3]));
        app.effectiveAppearance()
            .performAsCurrentDrawingAppearance(&block2::StackBlock::new(|| {
                seen.set((actual.each_ref().map(|c| srgb_of(c)), srgb_of(&track)));
            }));
        let ([painted_track, painted_fill, painted_ink, outline], track) = seen.get();
        assert_eq!(
            [painted_track, painted_fill, painted_ink],
            [track, fill, ink]
        );
        let ratio = tessera_ui::wcag::contrast_ratio(outline.map(f64::from), track.map(f64::from));
        assert!(ratio >= 3.0, "outline {outline:?} on {track:?}: {ratio}");
        let control = peer
            .object
            .as_deref()
            .and_then(|object| object.downcast_ref::<NSView>());
        let control = control.expect("the segmented control");
        control.setFrameSize(control.intrinsicContentSize());
        let [r, g, b] = outline;
        assert!(
            common::shows(control, tessera_ui::preview::PreviewColor(r, g, b)),
            "the chosen level paints no outline {outline:?}, dark: {dark}"
        );
        checked += 1;
    }
    checked
}

pub fn check_reported_permission_accent() {
    let mtm = MainThreadMarker::new().expect("runner owns the main thread");
    let tree = contributed_page_tree();
    let localizer = Localizer::with_locale("en");
    common::with_system_accents(mtm, |_| {
        let mut realizer = Realizer::new(AppKitFactory::new(
            mtm,
            Arc::new(UnsupportedOpener),
            std::rc::Rc::new(|_| {}),
        ));
        realizer
            .realize(
                &tree,
                &DrawnValues::DEFAULT,
                &localizer,
                Placement::Containers,
            )
            .expect("the contributed page realizes");
        assert!(
            assert_permission_segment_colors(&tree, &realizer.factory().peers()) > 0,
            "the contributed page has permission levels"
        );
    });
}

/// The permissions page once the grant stands, with windows organized or not.
fn granted_page_tree(tiling: bool) -> tessera_ui::toolkit::component::Tree {
    use tessera_ui::toolkit::component::{NodeKind, Tree, TreeNode};
    use tessera_ui_macos::preferences::permission::{content_id, window_id};
    let mut page =
        tessera_ui::preferences::pages::permission::PermissionPageState::new(&content_id());
    page.observe(true);
    page.set_tiling(tiling);
    Tree::new(
        TreeNode::new(window_id(), NodeKind::Group)
            .with_child(TreeNode::new(content_id(), NodeKind::Group).with_child(page.tree())),
    )
    .expect("the page ids are unique and nested")
}

/// While the permission is missing the title bar says that organization is paused and its switch
/// is off with the reason. When it arrives, the page on the screen says the result and the title
/// bar goes back to the state of the session, and both follow the switch from then on.
fn the_title_bar_and_the_granted_page_follow_the_permission(mtm: MainThreadMarker) {
    use std::cell::Cell;
    use std::rc::Rc;
    use tessera_ui::{ActionBus, PreferencesHost};
    let words = Localizer::with_locale("en");
    let tiling = Rc::new(Cell::new(true));
    let model = {
        let tiling = Rc::clone(&tiling);
        move || {
            let mut model = common::mac_model(&Localizer::with_locale("en"));
            model.tiling_enabled = tiling.get();
            model
        }
    };
    let grant = Rc::new(common::Given(Cell::new(false)));
    let adapter = tessera_ui_macos::AppKitRuntimeAdapter::new();
    adapter.set_accessibility_probe_for_test(grant.clone());
    adapter.configure_preferences(
        model(),
        Rc::new(model),
        Rc::new(|| tessera_ui::preferences::OpenWindows::Listed(Vec::new())),
        None,
        Rc::new(|_| Ok(())),
    );
    let window = common::present_invisibly(&adapter, mtm, tessera_ui::SectionId::Application);
    adapter.activate_action(tessera_ui::PERMISSIONS_ACTION);

    // Every text shown in the title bar and the page, and the switch as VoiceOver meets it.
    let read = || {
        let mut fields: Vec<Retained<NSTextField>> = Vec::new();
        common::collect(&window.contentView().expect("content"), &mut fields);
        let bar = window
            .titlebarAccessoryViewControllers()
            .iter()
            .find_map(|accessory| {
                let view = accessory.view();
                common::collect(&view, &mut fields);
                common::first_of::<objc2_app_kit::NSSwitch>(&view)
            })
            .expect("the title bar has the switch");
        let texts: Vec<String> = fields
            .iter()
            .map(|field| field.stringValue().to_string())
            .collect();
        let switch = (
            bar.state() == objc2_app_kit::NSControlStateValueOn,
            bar.isEnabled(),
            bar.accessibilityLabel().map(|name| name.to_string()),
            bar.toolTip().map(|reason| reason.to_string()),
        );
        (texts, switch)
    };
    let shows = |texts: &[String], id: &str| texts.contains(&words.text(id));
    let name = Some(words.text("ui-header-tiling-switch"));

    let (texts, switch) = read();
    let reason = Some(words.text("ui-header-tiling-switch-permission"));
    assert!(shows(&texts, "ui-header-tiling-paused"), "{texts:?}");
    assert_eq!(switch, (false, false, reason.clone(), reason));

    grant.0.set(true);
    common::spin_for(common::TWO_READS);
    let (texts, switch) = read();
    assert!(shows(&texts, "ui-permission-granted"), "{texts:?}");
    assert!(
        shows(&texts, "ui-permission-granted-tiling-on"),
        "{texts:?}"
    );
    assert!(shows(&texts, "ui-header-tiling-on"), "{texts:?}");
    assert_eq!(switch, (true, true, name.clone(), None));

    tiling.set(false);
    common::spin_for(common::TWO_READS);
    let (texts, switch) = read();
    assert!(
        shows(&texts, "ui-permission-granted-tiling-off"),
        "{texts:?}"
    );
    assert!(shows(&texts, "ui-header-tiling-off"), "{texts:?}");
    assert_eq!(switch, (false, true, name, None));
    window.close();
    common::spin();
}

/// Each drag-modifier key of the Mouse page is a box with the drawn key cap radius, border,
/// inline padding and thicker bottom border.
fn a_key_cap_takes_the_drawn_key_cap_values(mtm: MainThreadMarker) {
    use objc2_app_kit::NSBox;
    use tessera_ui::toolkit::component::Look;
    use tessera_ui_test_support::conformance::sweep;
    // Values no system default has, with a bottom border thicker than the others.
    let mut drawn = DrawnValues::DEFAULT;
    drawn.keycap.shape.radius = 9;
    drawn.keycap.shape.padding_inline = 13;
    drawn.keycap.shape.border_width = 2;
    drawn.keycap.bottom_border_width = 7;
    let cap = drawn.keycap;
    let tree = sweep::<tessera_ui_macos::AppKitProfile>(tessera_ui::Platform::MacOs)
        .find(|page| page.section == tessera_ui::SectionId::Mouse)
        .expect("the sweep has the Mouse page")
        .tree;
    let mut realizer = Realizer::new(AppKitFactory::new(
        mtm,
        Arc::new(UnsupportedOpener),
        std::rc::Rc::new(|_| {}),
    ));
    realizer
        .realize(
            &tree,
            &drawn,
            &Localizer::with_locale("en"),
            Placement::Containers,
        )
        .expect("the tree realizes with container placement");
    let peers = realizer.factory().peers();
    let keys: Vec<_> = tree
        .nodes()
        .filter(|node| node.look == Look::Keycap)
        .collect();
    assert!(!keys.is_empty(), "the Mouse page has key caps");
    for node in keys {
        // The peer of a key cap is the label it shows; the cap is the box around it.
        let label = peers
            .iter()
            .find(|record| record.id == node.id)
            .and_then(|record| record.object.as_deref()?.downcast_ref::<NSTextField>())
            .map(objc2::Message::retain)
            .unwrap_or_else(|| panic!("{} shows its key", node.id));
        // SAFETY: this case runs on AppKit's main thread; `label` is a live view.
        let mut ancestor = unsafe { label.superview() };
        let surface = loop {
            let view = ancestor.unwrap_or_else(|| panic!("{} draws a box", node.id));
            if let Some(found) = view.downcast_ref::<NSBox>() {
                break objc2::Message::retain(found);
            }
            // SAFETY: as above, `view` is a live view on the main thread.
            ancestor = unsafe { view.superview() };
        };
        surface.layoutSubtreeIfNeeded();
        assert_eq!(
            surface.cornerRadius(),
            f64::from(cap.shape.radius),
            "{}",
            node.id
        );
        assert_eq!(
            surface.borderWidth(),
            f64::from(cap.shape.border_width),
            "{}",
            node.id
        );
        let extra = cap
            .bottom_border_width
            .saturating_sub(cap.shape.border_width);
        // NSBox puts the views added to it into its content view.
        let mut boxes = Vec::new();
        common::collect::<NSBox>(&surface, &mut boxes);
        let bottom = boxes
            .iter()
            .filter(|line| !std::ptr::eq(&***line, &*surface))
            .map(|line| line.frame().size.height)
            .collect::<Vec<_>>();
        assert_eq!(
            bottom,
            [f64::from(extra)],
            "{}: the bottom border line",
            node.id
        );
        // Auto Layout places the label's alignment rect, which sits inside its frame.
        let inset = label
            .convertRect_toView(label.bounds(), Some(&surface))
            .origin
            .x
            + label.alignmentRectInsets().left;
        assert!(
            inset >= f64::from(cap.shape.padding_inline),
            "{}: the key stands {inset} from the cap edge",
            node.id
        );
    }
}

fn picture_matches(view: &NSView, frame: &tessera_ui::preview::artwork::Frame) -> bool {
    let Some(image) = view
        .downcast_ref::<objc2_app_kit::NSImageView>()
        .and_then(|v| v.image())
    else {
        return false;
    };
    let image_view = objc2_app_kit::NSImageView::new(MainThreadMarker::new().unwrap());
    image_view.setFrame(view.bounds());
    image_view.setAppearance(Some(&view.effectiveAppearance()));
    image_view.setImage(Some(&image));
    let Some(bitmap) = image_view.bitmapImageRepForCachingDisplayInRect(image_view.bounds()) else {
        return false;
    };
    image_view.cacheDisplayInRect_toBitmapImageRep(image_view.bounds(), &bitmap);
    let (width, height) = (bitmap.pixelsWide() as usize, bitmap.pixelsHigh() as usize);
    let Some(expected) = frame.raster(width as u32, height as u32) else {
        return false;
    };
    [(0.2, 0.3), (0.2, 0.5), (0.3, 0.3), (0.3, 0.5)]
        .into_iter()
        .filter(|&(x, y)| {
            let (x, y) = ((width as f64 * x) as usize, (height as f64 * y) as usize);
            let offset = (y * width + x) * 4;
            let Some(pixel) = bitmap.colorAtX_y(x as isize, y as isize) else {
                return false;
            };
            let Some(pixel) = pixel.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace()) else {
                return false;
            };
            let actual = [
                pixel.redComponent(),
                pixel.greenComponent(),
                pixel.blueComponent(),
            ]
            .map(|v| (v * 255.0).round() as u8);
            expected.rgba[offset + 3] > 240
                && pixel.alphaComponent() > 0.94
                && actual
                    .iter()
                    .zip(&expected.rgba[offset..offset + 3])
                    .all(|(a, b)| a.abs_diff(*b) <= 15)
        })
        .count()
        >= 2
}

fn hud_picture(raw: [u8; 3]) -> tessera_ui::preview::artwork::Frame {
    use tessera_ui::preview::{
        PreviewColor,
        artwork::{Artwork, Playback},
    };
    let mut drawn = DrawnValues::DEFAULT
        .for_notice(&tessera_ui_macos::AppKitEnvironmentAppearance)
        .with_accent(PreviewColor(raw[0], raw[1], raw[2]));
    let fill = tessera_ui::accent::layout_card_fill(raw);
    let ink = tessera_ui::accent::on_accent(fill);
    drawn.dark.preview.accent.fill = PreviewColor(fill[0], fill[1], fill[2]);
    drawn.dark.preview.accent.dots = PreviewColor(ink[0], ink[1], ink[2]);
    Artwork::Layout(
        tessera_core::layout::LayoutId::Tall,
        drawn.hud.thumbnail_width,
    )
    .frame(true, Some(&drawn.dark.preview), None, Playback::Still)
    .expect("HUD artwork")
}

/// The open Layouts page of a configured adapter: its previews read back as pixels.
struct LayoutsWindow<'a> {
    adapter: &'a tessera_ui_macos::AppKitRuntimeAdapter,
    mtm: MainThreadMarker,
    window: Option<Retained<NSWindow>>,
    accents: std::cell::RefCell<Vec<([u8; 3], [u8; 3])>>,
    previous_hud: std::cell::Cell<Option<[u8; 3]>>,
}

impl LayoutsWindow<'_> {
    fn assert_next_panel_and_card(&self) {
        use tessera_ui::HudSurface;
        use tessera_ui::hud::{Hud, HudNotice};
        use tessera_ui::panel::PanelSurface;
        use tessera_ui_test_support::conformance::guide::fixture;

        let area = tessera_core::geometry::Rect::new(0, 0, 1120, 677).expect("work area");
        let dark = self.dark();
        let raw = tessera_ui::accent::raw_accent_in_force(true).expect("an accent is reported");
        let (mut guide, panel, _) = tessera_ui_macos::panel_for_test(None);
        let mut model = fixture(if dark { "dark" } else { "light" });
        assert_eq!(guide.accent(), Some(raw));
        model.paint_with(raw);
        guide.place_within(area);
        guide.show(&model);
        crate::guide_picture::pictures_show_their_main_window(&panel, &model.scene(&[]));
        guide.close();

        let en = Arc::new(Localizer::with_locale("en"));
        let notice = Hud::tree(&HudNotice::layout_card(
            tessera_core::layout::LayoutId::Tall,
            None,
            None,
            &en,
        ));
        let hud = tessera_ui_macos::AppKitHudSurface::new(
            std::time::Duration::from_secs(8),
            en,
            DrawnValues::DEFAULT,
        );
        hud.place_within(area);
        hud.show(&notice);
        let card = common::shown_cards(self.mtm)
            .into_iter()
            .find(|window| window.downcast_ref::<objc2_app_kit::NSPanel>().is_some())
            .expect("the next layout card");
        common::make_invisible(&card);
        common::settle(&card);
        let content = card.contentView().expect("card content");
        let expected = hud_picture(raw);
        let mut pictures = Vec::new();
        common::wait_until("the next layout card paints the current accent", || {
            pictures.clear();
            common::pictures(&content, &mut pictures);
            pictures.iter().any(|view| picture_matches(view, &expected))
        });
        if let Some(previous) = self
            .previous_hud
            .replace(Some(raw))
            .filter(|previous| *previous != raw)
        {
            let old = hud_picture(previous);
            assert!(
                !pictures.iter().any(|view| picture_matches(view, &old)),
                "the next layout card still paints the old accent"
            );
        }
        hud.destroy();
    }
}

impl RealizedAccent for LayoutsWindow<'_> {
    fn system_part_is_native(&self, part: tessera_ui::accent::AccentPart) -> bool {
        part == tessera_ui::accent::AccentPart::Number
    }
    fn open(&mut self) {
        self.window = Some(common::present_invisibly(
            self.adapter,
            self.mtm,
            tessera_ui::SectionId::Layouts,
        ));
    }
    fn settle(&mut self) {
        common::spin();
        if let Some(window) = &self.window {
            common::settle(window);
            common::wait_for_pictures(&window.contentView().expect("window content"));
        }
        self.assert_next_panel_and_card();
    }
    fn dark(&self) -> bool {
        let window = self.window.as_ref().expect("open");
        let name = window.effectiveAppearance().name().to_string();
        name.contains("Dark")
    }
    fn expected_part_accent(&self, part: tessera_ui::accent::AccentPart, mark: [u8; 3]) -> [u8; 3] {
        use tessera_ui::accent::{AccentPaint, AccentPart, accent_fill, raw_accent_in_force};
        let dark = self.dark();
        let raw = raw_accent_in_force(dark).expect("reported accent");
        match part {
            AccentPart::PrimaryButton => accent_fill(raw).0,
            AccentPart::Number => {
                let state = std::cell::Cell::new([0; 3]);
                self.window
                    .as_ref()
                    .expect("open")
                    .effectiveAppearance()
                    .performAsCurrentDrawingAppearance(&block2::StackBlock::new(|| {
                        state.set(srgb_of(&objc2_app_kit::NSColor::controlBackgroundColor()))
                    }));
                AccentPaint::new(raw, dark, state.get()).mark()
            }
            _ => mark,
        }
    }

    /// Realizes the reference trees, then the swept pages, that show `part` and reads the colour
    /// the first control of it that takes one was handed: the track fill of a slider, the face
    /// of a prominent button.
    fn part_accent(&self, part: tessera_ui::accent::AccentPart) -> Option<[u8; 3]> {
        use objc2::Message as _;
        use tessera_ui::accent::AccentPart;
        use tessera_ui_test_support::conformance::sweep;
        let shows = |node: &tessera_ui::toolkit::component::TreeNode| {
            AccentPart::of(node.kind, node.look, node.prominent) == Some(part)
        };
        let trees = reference_trees().into_iter().chain(
            sweep::<tessera_ui_macos::AppKitProfile>(tessera_ui::Platform::MacOs)
                .map(|page| page.tree),
        );
        trees
            .filter(|tree| tree.nodes().any(shows))
            .find_map(|tree| {
                let mut realizer = Realizer::new(AppKitFactory::new(
                    self.mtm,
                    Arc::new(UnsupportedOpener),
                    std::rc::Rc::new(|_| {}),
                ));
                realizer
                    .realize(
                        &tree,
                        &DrawnValues::DEFAULT,
                        &Localizer::with_locale("en"),
                        Placement::Containers,
                    )
                    .expect("the tree realizes with container placement");
                let peers = realizer.factory().peers();
                let color = tree.nodes().filter(|node| shows(node)).find_map(|node| {
                    let view = peers
                        .iter()
                        .find(|record| record.id == node.id)?
                        .object
                        .as_deref()?
                        .downcast_ref::<NSView>()?
                        .retain();
                    match part {
                        AccentPart::Number => view
                            .downcast_ref::<objc2_app_kit::NSSlider>()
                            .map(objc2::Message::retain)
                            .or_else(|| common::first_of::<objc2_app_kit::NSSlider>(&view))?
                            .trackFillColor(),
                        AccentPart::PrimaryButton => {
                            let fill = view.layer()?.backgroundColor()?;
                            objc2_app_kit::NSColor::colorWithCGColor(&fill)
                        }
                        _ => None,
                    }
                });
                for window in peers
                    .iter()
                    .filter_map(|record| record.object.as_deref()?.downcast_ref::<NSWindow>())
                {
                    window.close();
                }
                color.map(|color| srgb_of(&color))
            })
    }

    fn preview_paints(&self, rgb: [u8; 3]) -> bool {
        use tessera_ui::preview::{PreviewColor, artwork::Playback};
        use tessera_ui::toolkit::id::{NodeId, Surface};
        let current =
            tessera_ui::accent::raw_accent_in_force(self.dark()).expect("accent in force");
        let mut accents = self.accents.borrow_mut();
        if tessera_ui::accent::accent_fill(current).0 == rgb
            && !accents.iter().any(|(key, _)| *key == rgb)
        {
            accents.push((rgb, current));
        }
        let Some(raw) = accents
            .iter()
            .find_map(|(key, value)| (*key == rgb).then_some(*value))
        else {
            return false;
        };
        drop(accents);
        let drawn = DrawnValues::DEFAULT.with_accent(PreviewColor(raw[0], raw[1], raw[2]));
        let node = tessera_ui::preferences::pages::previews::thumbnail_preview(
            &NodeId::root(Surface::Preferences),
            "tall",
            tessera_core::layout::LayoutId::Tall,
            &drawn,
            f64::from(drawn.layouts.row_thumbnail_width),
        );
        let preview = node.preview.expect("thumbnail preview");
        let (width, height) = tessera_ui::preview::extent(&preview, &drawn);
        let Some(expected) =
            preview.artwork(&drawn, self.dark(), false, width, height, Playback::Still)
        else {
            return false;
        };
        let content = self
            .window
            .as_ref()
            .and_then(|window| window.contentView())
            .expect("window content");
        let mut found = Vec::new();
        common::pictures(&content, &mut found);
        found.iter().any(|view| picture_matches(view, &expected))
    }
    fn close(&mut self) {
        if let Some(window) = self.window.take() {
            window.close();
        }
    }
}

pub fn a_system_accent_change_repaints_the_open_previews(mtm: MainThreadMarker) {
    tessera_ui_macos::set_reduce_motion_for_test(Some(true));
    use tessera_ui::PreferencesHost;
    let adapter = tessera_ui_macos::AppKitRuntimeAdapter::new();
    common::grant(&adapter);
    let model = || common::mac_model(&Localizer::with_locale("en"));
    adapter.configure_preferences(
        model(),
        std::rc::Rc::new(model),
        std::rc::Rc::new(|| tessera_ui::preferences::OpenWindows::Listed(Vec::new())),
        None,
        std::rc::Rc::new(|_| Ok(())),
    );
    let source = FakeSystemAppearance::watching(Some([0x35, 0x84, 0xe4]));
    assert_accent_refresh_conforms::<tessera_ui_macos::AppKitProfile>(
        &mut LayoutsWindow {
            adapter: &adapter,
            mtm,
            window: None,
            accents: std::cell::RefCell::new(Vec::new()),
            previous_hud: std::cell::Cell::new(None),
        },
        source,
    );
    tessera_ui_macos::set_reduce_motion_for_test(None);
}

/// The sRGB bytes of `color`.
fn srgb_of(color: &objc2_app_kit::NSColor) -> [u8; 3] {
    let srgb = color
        .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
        .expect("sRGB form");
    [
        srgb.redComponent(),
        srgb.greenComponent(),
        srgb.blueComponent(),
    ]
    .map(|c| (c * 255.0).round() as u8)
}

pub(super) fn a_custom_accent_fills_the_slider_but_leaves_the_sidebar_native(
    mtm: MainThreadMarker,
) {
    use tessera_ui::PreferencesHost;
    use tessera_ui_test_support::assert_eq;
    const GREEN: [u8; 3] = [0x28, 0xa7, 0x45];
    let localizer = Localizer::with_locale("en");
    let mut realizer = Realizer::new(AppKitFactory::new(
        mtm,
        Arc::new(UnsupportedOpener),
        std::rc::Rc::new(|_| {}),
    ));
    let tree = reference_trees()
        .into_iter()
        .find(|tree| {
            tree.nodes()
                .any(|node| node.kind == tessera_ui::toolkit::component::NodeKind::Number)
        })
        .expect("a reference tree holds a number");
    let slider = |realizer: &Realizer<AppKitFactory>| {
        realizer
            .factory()
            .peers()
            .iter()
            .filter_map(|record| record.object.as_deref()?.downcast_ref::<NSView>())
            .find_map(|view| {
                view.downcast_ref::<objc2_app_kit::NSSlider>()
                    .map(objc2::Message::retain)
                    .or_else(|| common::first_of::<objc2_app_kit::NSSlider>(view))
            })
            .expect("a number with a knob is an NSSlider")
    };
    let realize = |realizer: &mut Realizer<AppKitFactory>| {
        realizer
            .realize(
                &tree,
                &DrawnValues::DEFAULT,
                &localizer,
                Placement::Containers,
            )
            .expect("the tree realizes with container placement");
    };
    realize(&mut realizer);
    tessera_ui::plugin::notify_accent(Some(GREEN));
    realize(&mut realizer);
    let fill = slider(&realizer)
        .trackFillColor()
        .map(|color| srgb_of(&color));
    assert_eq!(
        fill,
        Some(GREEN),
        "the open slider fills with the raw accent"
    );
    tessera_ui::plugin::notify_accent(None);
    let adapter = tessera_ui_macos::AppKitRuntimeAdapter::new();
    common::grant(&adapter);
    let model = || common::mac_model(&Localizer::with_locale("en"));
    adapter.configure_preferences(
        model(),
        std::rc::Rc::new(model),
        std::rc::Rc::new(|| tessera_ui::preferences::OpenWindows::Listed(Vec::new())),
        None,
        std::rc::Rc::new(|_| Ok(())),
    );
    let window = common::present_invisibly(&adapter, mtm, tessera_ui::SectionId::Layouts);
    common::settle(&window);
    let content = window.contentView().expect("the window has content");
    let mut tables = Vec::new();
    common::collect::<NSTableView>(&content, &mut tables);
    let sidebar = tables
        .into_iter()
        .find(|table| table.style() == objc2_app_kit::NSTableViewStyle::SourceList)
        .expect("the window has its sidebar");
    let row = sidebar
        .rowViewAtRow_makeIfNecessary(sidebar.selectedRow(), true)
        .expect("the selected row has a row view");
    let paint = || {
        let bounds = row.bounds();
        let bitmap = row
            .bitmapImageRepForCachingDisplayInRect(bounds)
            .expect("a bitmap for the selected row");
        row.cacheDisplayInRect_toBitmapImageRep(bounds, &bitmap);
        bitmap.TIFFRepresentation().expect("selected row pixels")
    };
    row.setEmphasized(true);
    let native_key = paint();
    row.setEmphasized(false);
    let native_inactive = paint();
    tessera_ui::plugin::notify_accent(Some(GREEN));
    common::settle(&window);
    row.setEmphasized(true);
    assert!(
        native_key.isEqualToData(&paint()),
        "key sidebar selection changed"
    );
    row.setEmphasized(false);
    assert!(
        native_inactive.isEqualToData(&paint()),
        "inactive sidebar selection changed"
    );
    tessera_ui::plugin::notify_accent(None);
    realize(&mut realizer);
    assert_eq!(
        slider(&realizer)
            .trackFillColor()
            .map(|color| srgb_of(&color)),
        None,
        "the slider fills with its own system accent once the system is followed"
    );
    window.close();
}

/// The rows of the cycle in the list that holds them, in order: the first view shown whose
/// children are more than one row.
fn cycle_rows(view: &NSView) -> Option<Vec<Retained<NSView>>> {
    if view.isHidden() {
        return None;
    }
    let rows: Vec<Retained<NSView>> = view
        .subviews()
        .iter()
        .filter(|row| row.class().name().to_bytes() == b"TesseraTurningStack")
        .collect();
    if rows.len() > 1 {
        return Some(rows);
    }
    view.subviews().iter().find_map(|child| cycle_rows(&child))
}

/// Every cycle row draws its picture in the box the core declares and shows no number.
fn the_cycle_rows_draw_the_core_picture_box_and_no_number(mtm: MainThreadMarker) {
    use tessera_ui::PreferencesHost;
    let model = || {
        let mut model = common::mac_model(&Localizer::with_locale("en"));
        let ids: Vec<_> = model
            .layouts
            .available()
            .iter()
            .map(|entry| entry.id)
            .collect();
        model.layouts.active_cycle = ids[..3].to_vec();
        model.selected_layout = ids[1];
        model
    };
    let adapter = tessera_ui_macos::AppKitRuntimeAdapter::new();
    common::grant(&adapter);
    adapter.configure_preferences(
        model(),
        std::rc::Rc::new(model),
        std::rc::Rc::new(|| tessera_ui::preferences::OpenWindows::Listed(Vec::new())),
        None,
        std::rc::Rc::new(|_| Ok(())),
    );
    let window = common::present_invisibly(&adapter, mtm, tessera_ui::SectionId::Layouts);
    common::settle(&window);
    let content = window.contentView().expect("the window has content");
    content.layoutSubtreeIfNeeded();
    let rows: Vec<RealizedCycleRow> = cycle_rows(&content)
        .expect("the page shows the cycle")
        .iter()
        .map(|row| {
            let mut found = Vec::new();
            common::pictures(row, &mut found);
            // The grip is a picture too; the layout's own is the widest.
            let picture = found
                .iter()
                .map(|view| view.frame().size)
                .max_by(|a, b| a.width.total_cmp(&b.width))
                .expect("a row draws its layout's picture");
            let mut fields: Vec<Retained<NSTextField>> = Vec::new();
            common::collect(row, &mut fields);
            RealizedCycleRow {
                picture: [picture.width, picture.height],
                shown: fields
                    .iter()
                    .filter(|field| !field.isHidden())
                    .map(|field| field.stringValue().to_string())
                    .filter(|text| !text.is_empty())
                    .collect(),
            }
        })
        .collect();
    window.close();
    common::spin();
    assert_cycle_rows_conform(&model(), &rows);
}

/// The live Preferences window driven by its own controller: keys go to it as `NSEvent`s and
/// focus and accessibility are read back from AppKit.
struct MacKeyboard {
    harness: tessera_ui_macos::MacHarness,
}

impl MacKeyboard {
    fn new() -> Self {
        let model = || common::mac_model(&Localizer::with_locale("en"));
        Self {
            harness: tessera_ui_macos::MacHarness::new(
                std::rc::Rc::new(model),
                std::rc::Rc::new(|_| Ok(())),
            )
            .invisible(),
        }
    }

    fn sheet(&self) -> Option<Retained<NSWindow>> {
        self.harness.window()?.attachedSheet()
    }

    fn settle(&self) {
        common::spin_pooled();
        // A sheet slides in from the top of its owner before it takes the keys.
        common::spin_for(0.6);
    }
}

/// Every role the profile names, so the live AX role string reads back as the profile's role.
const AX_ROLES: [AxRole; 20] = [
    AxRole::Window,
    AxRole::Panel,
    AxRole::TabGroup,
    AxRole::Row,
    AxRole::Group,
    AxRole::PopUpButton,
    AxRole::MenuButton,
    AxRole::CheckBox,
    AxRole::Slider,
    AxRole::ColorWell,
    AxRole::TextField,
    AxRole::TextArea,
    AxRole::Button,
    AxRole::Table,
    AxRole::StaticText,
    AxRole::RadioButton,
    AxRole::Image,
    AxRole::List,
    AxRole::Menu,
    AxRole::MenuItem,
];

impl NativeKeyboard for MacKeyboard {
    type Role = AppKitRole;

    fn open(&mut self) {
        self.harness.post(WindowInput::Width(900));
        self.harness.post(WindowInput::Open { page: None });
        self.settle();
        if let Some(window) = self.harness.window() {
            window.makeKeyWindow();
        }
        self.settle();
    }
    fn visible(&self) -> bool {
        self.harness.visible()
    }
    fn focused(&self) -> Option<tessera_ui::toolkit::id::NodeId> {
        // While a sheet is attached, AppKit hands it every key: the window's own responder
        // holds no keyboard focus.
        if self.sheet().is_some() {
            return None;
        }
        self.harness.focused()
    }
    fn question_open(&self) -> bool {
        self.harness.question_open() && self.sheet().is_some()
    }
    fn ask(
        &mut self,
        request: tessera_ui::preferences::pages::dialogs::DialogRequest,
        focus_return: Option<tessera_ui::toolkit::id::NodeId>,
    ) {
        self.harness.post(WindowInput::Ask {
            request,
            focus_return,
        });
        self.settle();
        if let Some(sheet) = self.sheet() {
            common::make_invisible(&sheet);
            sheet.makeKeyWindow();
        }
        self.settle();
    }
    fn press(&mut self, key: NamedKey) {
        let (text, code) = match key {
            NamedKey::Escape => ("\u{1b}", common::ESCAPE_KEY_CODE),
            NamedKey::Return => ("\r", common::RETURN_KEY_CODE),
            other => panic!("the suite presses no {other:?}"),
        };
        let target = self
            .sheet()
            .or_else(|| self.harness.window())
            .expect("a window takes the key");
        let text = NSString::from_str(text);
        let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            NSEventType::KeyDown,
            objc2_core_foundation::CGPoint::ZERO,
            NSEventModifierFlags::empty(),
            0.0,
            target.windowNumber(),
            None,
            &text,
            &text,
            false,
            code,
        )
        .expect("a key event");
        objc2::rc::autoreleasepool(|_| target.sendEvent(&event));
        self.settle();
    }
    fn accessible(
        &self,
        id: &tessera_ui::toolkit::id::NodeId,
    ) -> Option<AccessibleFacts<AppKitRole>> {
        let section = tessera_ui::SectionId::all()
            .iter()
            .copied()
            .find(|section| tessera_ui::preferences::pages::shell::nav_item_id(*section) == *id)?;
        let table = self
            .harness
            .sidebar_table()?
            .downcast::<NSTableView>()
            .ok()?;
        let row = isize::try_from(self.harness.sidebar_row(section)?).ok()?;
        // The row as VoiceOver meets it: the table's own accessibility row element.
        let rows = table.accessibilityRows()?;
        let element = rows.iter().nth(usize::try_from(row).ok()?)?;
        let attribute = |name: &str| -> Option<String> {
            let key = NSString::from_str(name);
            // SAFETY: `accessibilityAttributeValue:` is the informal NSAccessibility protocol
            // every accessibility element answers; the value of a text attribute is a string.
            let value: Option<Retained<objc2::runtime::AnyObject>> =
                unsafe { objc2::msg_send![&*element, accessibilityAttributeValue: &*key] };
            value?
                .downcast::<NSString>()
                .ok()
                .map(|text| text.to_string())
        };
        let live = attribute("AXRole")?;
        let ax_role = AX_ROLES
            .into_iter()
            .find(|role| role.as_ax_str() == live)
            .unwrap_or_else(|| panic!("the profile names no role {live}"));
        let name = attribute("AXTitle")
            .or_else(|| attribute("AXDescription"))
            .filter(|label| !label.is_empty())
            .unwrap_or_else(|| row_text(&table, row));
        Some(AccessibleFacts {
            role: AppKitRole {
                class: "NSTableView",
                ax_role,
            },
            name,
            enabled: true,
        })
    }
    fn close(&mut self) {
        self.harness.post(WindowInput::Closed);
        common::close_all(MainThreadMarker::new().expect("main thread"));
    }
}

fn the_keyboard_reaches_the_core_and_the_focus_comes_back() {
    let mut keyboard = MacKeyboard::new();
    assert_keyboard_conforms::<tessera_ui_macos::AppKitProfile, _>(
        &mut keyboard,
        &Localizer::with_locale("en"),
    );
}

pub fn the_hud_shows_and_speaks_what_the_core_built(mtm: MainThreadMarker) {
    let mut hud = mac_hud::MacHud::new(mtm, "de");
    assert_hud_conforms(&mut hud, &Localizer::with_locale("de"));
    let card = tessera_ui::hud::HudCard {
        background: tessera_ui::hud::HUD_CARD_MATERIAL_FILL,
        ..DrawnValues::DEFAULT.hud
    };
    for card in [card, card.with_more_contrast()] {
        tessera_ui_test_support::conformance::hud::assert_hud_notice_contrast(card, |spec| {
            spec.resolve(true)
        });
    }
    common::assert_notice_press(mtm, &hud.surface);
    common::close_all(mtm);
}

/// The swap offer stays whole in every shipped language at 430 and 1120, in both appearances.
pub fn swap_offer_provider_shows_the_whole_offer_in_every_language(mtm: MainThreadMarker) {
    let app = NSApplication::sharedApplication(mtm);
    let original = app.appearance();
    // SAFETY: the appearance name statics are valid on macOS.
    let names = unsafe {
        [
            objc2_app_kit::NSAppearanceNameAqua,
            objc2_app_kit::NSAppearanceNameDarkAqua,
        ]
    };
    for name in names {
        app.setAppearance(objc2_app_kit::NSAppearance::appearanceNamed(name).as_deref());
        tessera_ui_test_support::conformance::assert_swap_offer_conforms(|locale| {
            mac_hud::MacHud::new(mtm, locale)
        });
    }
    app.setAppearance(original.as_deref());
    common::close_all(mtm);
}

fn the_hud_panel_plays_the_core_timeline(mtm: MainThreadMarker) {
    let card = tessera_ui::hud::HUD_CARD;
    let content = objc2_app_kit::NSStackView::new(mtm);
    let native = tessera_ui_macos::NativeHud::new(
        mtm,
        std::rc::Rc::new(Localizer::with_locale("en")),
        content,
        &card,
    );
    let hold = std::time::Duration::from_millis(200);
    let driver = tessera_ui::hud::HudDriver::new(native, card, hold);
    assert_hud_plays_timeline(
        &driver,
        card,
        hold,
        tessera_ui_macos::NativeHud::shown_opacity,
    );
    driver.destroy();
}

/// A recorder realized alone in a window, recording; native `NSEvent`s reach it as AppKit
/// delivers a key to the first responder.
struct MacRecorder {
    mtm: MainThreadMarker,
}

/// The macOS key code of each key the suite presses (`kVK_*`).
fn key_code(key: ChordKey) -> (u16, &'static str) {
    match key {
        ChordKey::Char('j') => (38, "j"),
        ChordKey::Char('a') => (0, "a"),
        ChordKey::Named(NamedKey::Escape) => (common::ESCAPE_KEY_CODE, "\u{1b}"),
        ChordKey::Named(NamedKey::Tab) => (48, "\t"),
        ChordKey::Function(5) => (96, "\u{f708}"),
        ChordKey::Named(NamedKey::Left) => (123, "\u{f702}"),
        other => panic!("the suite presses no {other:?}"),
    }
}

impl NativeRecorder for MacRecorder {
    fn record(&mut self, key: ChordKey, mods: ChordMods) -> RecorderOutcome {
        use tessera_ui::toolkit::component::{NodeKind, Tree, TreeNode};
        use tessera_ui::toolkit::event::UiEvent;
        let id =
            tessera_ui::toolkit::id::NodeId::root(tessera_ui::toolkit::id::Surface::Preferences)
                .child("recorder");
        let mut node = TreeNode::new(id.clone(), NodeKind::ShortcutRecorder);
        node.state = tessera_ui::toolkit::component::NodeState::Text(String::from("<Control>k"));
        let mut root = TreeNode::new(
            tessera_ui::toolkit::id::NodeId::root(tessera_ui::toolkit::id::Surface::Preferences),
            NodeKind::Group,
        );
        root.children.push(node);
        let tree = Tree::new(root).expect("a tree");
        let heard = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let sink = std::rc::Rc::clone(&heard);
        let mut realizer = Realizer::new(AppKitFactory::new(
            self.mtm,
            Arc::new(UnsupportedOpener),
            std::rc::Rc::new(move |event| {
                if let UiEvent::Control { input, .. } = event {
                    sink.borrow_mut().push(input);
                }
            }),
        ));
        let localizer = Localizer::with_locale("en");
        realizer
            .realize(
                &tree,
                &DrawnValues::DEFAULT,
                &localizer,
                Placement::Containers,
            )
            .expect("the recorder realizes");
        let view = realizer
            .factory()
            .peers()
            .into_iter()
            .find(|record| record.id == id)
            .and_then(|record| record.object)
            .and_then(|object| object.downcast::<NSView>().ok())
            .expect("the recorder is a view");
        let window = common::window_for(self.mtm, &view);
        assert!(tessera_ui_macos::peers::begin_capture(&view));
        window.makeFirstResponder(Some(&view));
        let (code, text) = key_code(key);
        let mut flags = NSEventModifierFlags::empty();
        for (held, flag) in [
            (mods.control, NSEventModifierFlags::Control),
            (mods.alt, NSEventModifierFlags::Option),
            (mods.shift, NSEventModifierFlags::Shift),
            (mods.super_key, NSEventModifierFlags::Command),
        ] {
            if held {
                flags |= flag;
            }
        }
        let text = NSString::from_str(text);
        let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            NSEventType::KeyDown,
            objc2_core_foundation::CGPoint::ZERO,
            flags,
            0.0,
            window.windowNumber(),
            None,
            &text,
            &text,
            false,
            code,
        )
        .expect("a key event");
        objc2::rc::autoreleasepool(|_| window.sendEvent(&event));
        common::spin_pooled();
        let recording = tessera_ui_macos::peers::is_capturing(&view);
        let heard = heard.borrow().clone();
        window.close();
        match heard.as_slice() {
            [Edit::Text(accelerator)] => RecorderOutcome::Recorded(accelerator.clone()),
            [Edit::Toggle(false)] => RecorderOutcome::Left,
            [] if recording => RecorderOutcome::StillRecording,
            [] => RecorderOutcome::Cancelled,
            other => panic!("the recorder sent {other:?}"),
        }
    }
}

fn the_recorder_records_what_the_core_grammar_says(mtm: MainThreadMarker) {
    assert_recorder_follows_core(&mut MacRecorder { mtm });
}

fn the_reorder_hint_draws_the_core_keycaps(mtm: MainThreadMarker) {
    use objc2_app_kit::NSBox;
    use tessera_ui_test_support::conformance::{assert_reorder_hint_keycaps, sweep};

    let tree = sweep::<tessera_ui_macos::AppKitProfile>(tessera_ui::Platform::MacOs)
        .find(|page| page.section == tessera_ui::SectionId::Layouts)
        .expect("the sweep has the Layouts page")
        .tree;
    let localizer = Localizer::with_locale("en");
    let mut realizer = Realizer::new(AppKitFactory::new(
        mtm,
        Arc::new(UnsupportedOpener),
        std::rc::Rc::new(|_| {}),
    ));
    realizer
        .realize(
            &tree,
            &DrawnValues::DEFAULT,
            &localizer,
            Placement::Containers,
        )
        .expect("the Layouts page realizes");
    let peers = realizer.factory().peers();
    assert_reorder_hint_keycaps(&tree, &localizer, |node| {
        let label = peers
            .iter()
            .find(|record| record.id == node.id)?
            .object
            .as_deref()?
            .downcast_ref::<NSTextField>()?;
        // SAFETY: The label and its superviews belong to the current AppKit main thread.
        let mut ancestor = unsafe { label.superview() };
        while let Some(view) = ancestor {
            if let Some(surface) = view.downcast_ref::<NSBox>()
                && surface.borderWidth()
                    == f64::from(DrawnValues::DEFAULT.keycap.shape.border_width)
                && surface.cornerRadius() == f64::from(DrawnValues::DEFAULT.keycap.shape.radius)
            {
                return Some(label.stringValue().to_string());
            }
            // SAFETY: The ancestor remains a live view on the AppKit main thread.
            ancestor = unsafe { view.superview() };
        }
        None
    });
}

fn a_control_that_is_off_says_why(mtm: MainThreadMarker) {
    use tessera_ui_test_support::conformance::{ShownReason, assert_disabled_reason_conforms};

    let localizer = Localizer::with_locale("en");
    let mut realizer = Realizer::new(AppKitFactory::new(
        mtm,
        Arc::new(UnsupportedOpener),
        std::rc::Rc::new(|_| {}),
    ));
    assert_disabled_reason_conforms::<tessera_ui_macos::AppKitProfile>(
        tessera_ui::Platform::MacOs,
        |step| {
            realizer
                .realize(
                    &step.tree,
                    &DrawnValues::DEFAULT,
                    &localizer,
                    Placement::Containers,
                )
                .expect("the page realizes");
            let peers = realizer.factory().peers();
            let object = |id: &tessera_ui::toolkit::id::NodeId| {
                peers
                    .iter()
                    .rev()
                    .find(|record| record.id == *id)
                    .and_then(|record| record.object.as_deref())
            };
            step.rows
                .iter()
                .map(|row| ShownReason {
                    line: realizer
                        .factory()
                        .view_of(&row.line)
                        .filter(|line| !line.isHidden())
                        .and_then(|_| object(&row.line))
                        .map(text_of),
                    description: object(&row.control)
                        .and_then(|control| control.downcast_ref::<NSView>())
                        .expect("the control stays")
                        .accessibilityHelp()
                        .map(|help| help.to_string())
                        .unwrap_or_default(),
                })
                .collect()
        },
    );
    tessera_ui_test_support::conformance::assert_shortcut_states::<tessera_ui_macos::AppKitProfile>(
        tessera_ui::Platform::MacOs,
        |tree| {
            use tessera_ui::toolkit::component::NodeKind;
            realizer
                .realize(
                    tree,
                    &DrawnValues::DEFAULT,
                    &localizer,
                    Placement::Containers,
                )
                .expect("the shortcuts page realizes");
            let factory = realizer.factory();
            tree.realized_nodes(false)
                .filter_map(|node| {
                    let view = factory.view_of(&node.id)?;
                    let on = match node.kind {
                        NodeKind::Fold => {
                            common::first_of::<NSButton>(&view)?.isAccessibilityExpanded()
                        }
                        NodeKind::Chip => view.isAccessibilitySelected(),
                        _ => return None,
                    };
                    Some((node.id.clone(), on))
                })
                .collect()
        },
    );
}

fn welcome_window_returns_the_core_button_and_checkbox_events() {
    use tessera_ui::preferences::{PreferencesChange, Welcome, WelcomePress, welcome};
    let state = Welcome {
        start_at_login: Some(true),
        can_arrange: true,
        needs_permission: false,
    };
    assert_eq!(
        welcome::event(state, &welcome::login(), Edit::Toggle(false)),
        Some(welcome::Action::Change(
            PreferencesChange::SetWelcomeStartAtLogin(false)
        ))
    );
    assert_eq!(
        welcome::event(state, &welcome::main_button(), Edit::Press),
        Some(welcome::Action::Change(PreferencesChange::PressWelcome(
            WelcomePress::Arrange
        )))
    );
}
