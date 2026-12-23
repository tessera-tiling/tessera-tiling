// SPDX-License-Identifier: GPL-3.0-or-later
//! The Spacing page of the Qt window, loaded for real by the QML engine, offscreen: the
//! spacing preview above the first row, the title bars as two radios, and "Adjust each side" as
//! a switch under the one distance that turns that row into the four sides. The page is the
//! tree `tessera_ui` declares for it, drawn by `SettingsPanel`.
use crate::support;
use crate::support::fixtures::{KEY_ESCAPE, OpenWindow, PinnedAccent, Probe};
use tessera_ui::SectionId;
use tessera_ui::preferences::{DecorationsSupport, PreferencesChange};
use tessera_ui::preview::PreviewColor;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::view_model::UiModel;

/// The object the settings page names the row of the control `anchor`, and the cell that holds it.
fn row(anchor: &str) -> String {
    format!("settings-row-{anchor}")
}

fn item(anchor: &str) -> String {
    format!("settings-item-{anchor}")
}

/// A QML colour text (`#rrggbb` or `#aarrggbb`) as premultiplied `[alpha, red, green, blue]`.
pub(super) fn premultiplied(text: &str) -> [u8; 4] {
    let hex = text.trim_start_matches('#');
    let value = u32::from_str_radix(hex, 16).unwrap_or_else(|_| panic!("{text} is not a colour"));
    let [a, r, g, b] = match hex.len() {
        6 => [255, (value >> 16) as u8, (value >> 8) as u8, value as u8],
        8 => [
            (value >> 24) as u8,
            (value >> 16) as u8,
            (value >> 8) as u8,
            value as u8,
        ],
        _ => panic!("{text} is not a colour"),
    };
    let scale = |channel: u8| (f64::from(channel) * f64::from(a) / 255.0).round() as u8;
    [a, scale(r), scale(g), scale(b)]
}

crate::support::qt_tests! {
    /// The prototype's overlay scroll bar leaves the page two equal insets: the spacing plate of
    /// the narrow window keeps the same margin at its right as at its left.
    fn the_spacing_plate_has_equal_margins_at_430_px() {
        let open = OpenWindow::open();
        assert!(open.root.set_text("preferences", "width", "430"));
        crate::support::settle();
        open.show(SectionId::Spacing);
        crate::support::settle();
        let panel = open.number("panel", "width");
        let left = open.number("page-description", "x");
        let width = open.number("appearance-spacing-header", "width");
        let right = panel - left - width;
        assert!(
            (right - left).abs() < 1.5,
            "the plate has {left} px at its left and {right} px at its right ({width} wide in {panel})"
        );
    }

    /// The card of the layout shown is a column of the split the prototype's `.detail` is: the two
    /// columns share the page column the core caps, the card pads its picture by the drawn
    /// value, and the picture takes the rest of the card's width.
    fn the_layout_picture_fills_a_half_column_card_inside_its_drawn_padding() {
        let open = OpenWindow::open();
        assert!(open.root.set_text("preferences", "fixedWidth", "1120"));
        crate::support::settle();
        open.show(SectionId::Layouts);
        crate::support::settle();
        assert!(open.root.invoke("collectFrames"));
        let table: serde_json::Value =
            serde_json::from_str(&open.text("preferences", "translation")).unwrap();
        let cap = table["measurePageColumnMaxWidth"].as_f64().unwrap();
        let (list, card) = (
            open.number("layouts-gallery", "width"),
            open.number("layouts-detail", "width"),
        );
        let gap = open.corner("layouts-detail")[0] - open.corner("layouts-gallery")[0] - list;
        assert!(
            (list + gap + card - cap).abs() < 1.0,
            "the split is {} wide, the page column {cap}",
            list + gap + card
        );
        let pad = f64::from(DrawnValues::DEFAULT.layouts.detail_padding);
        let picture = open.number("layout-detail-preview", "width");
        assert!(
            (picture - (card - 2.0 * pad)).abs() < 0.5,
            "the picture is {picture} wide in a card {card} wide padded by {pad}"
        );
    }

    /// The spacing preview is the first item of the page: it fills the page up to the width the
    /// core caps it at (`PreviewFrame::cap_width`), above the first row, inside the page's
    /// scroll.
    fn the_spacing_preview_is_above_the_first_row() {
        let open = OpenWindow::open();
        open.show(SectionId::Spacing);
        let screen = DrawnValues::DEFAULT.screen;
        let preview_width = open.number("appearance-spacing-preview", "width");
        let page_width = open.number("panel", "width");
        assert!(
            preview_width >= page_width.min(f64::from(screen.width)) - 1.0,
            "the preview is {preview_width} px wide on a {page_width} px page"
        );
        let first = open.number(&item("tiling.gap"), "y");
        let header = open.number(&item("spacing"), "y");
        assert!(
            header < first,
            "the preview (y {header}) is not above the first row (y {first})"
        );
    }

    /// The preview is the bare screen plate the prototype draws (`.screen`): no card behind it, so
    /// the gradient tints the page colour, not a white card.
    fn the_spacing_preview_has_no_card_behind_it() {
        let open = OpenWindow::open();
        open.show(SectionId::Spacing);
        assert!(
            open.root.type_of("appearance-spacing-card-frame").is_none(),
            "a card frames the spacing preview"
        );
    }

    /// The preview is as tall as the core's aspect makes it for its width, and never wider than
    /// the cap, so the first controls are in the first view.
    fn the_spacing_preview_has_the_core_aspect_and_cap() {
        let open = OpenWindow::open();
        open.show(SectionId::Spacing);
        let screen = DrawnValues::DEFAULT.screen;
        let width = open.number("appearance-spacing-preview", "width");
        let height = open.number("appearance-spacing-preview", "height");
        assert!(
            width <= f64::from(screen.width) + 1.0,
            "the preview is {width} px wide"
        );
        // The core's frame is the screen's height plus the panel bar's strip when it shows.
        let drawn = &DrawnValues::DEFAULT;
        let fits = |panel| {
            let tall = tessera_ui::preview::screen_frame_height(screen.width, panel, drawn);
            (height - width * f64::from(tall) / f64::from(screen.width)).abs() <= 1.0
        };
        assert!(
            fits(false) || fits(true),
            "the preview is {height} px tall for {width} px"
        );
    }

    /// The title bars choice is two radios; only "hide on organized windows" carries a help line.
    fn the_title_bars_are_two_radios_and_only_the_second_has_help() {
        let open = OpenWindow::builder()
            .edit(|model| {
                model.general.decorations_support = DecorationsSupport::Supported {
                    refusals: Vec::new(),
                };
            })
            .open();
        open.show(SectionId::Spacing);
        let name = row("spacing.look");
        assert_eq!(open.root.type_of(&name).as_deref(), Some("RadioRow"));
        assert_eq!(open.text(&format!("{name}-option-0"), "description"), "");
        assert_eq!(
            open.text(&format!("{name}-option-1"), "description"),
            open.state.text("ui-window-decorations-hide-tiled-help")
        );
    }

    /// The Mouse page draws its switches as cards; the rows of the Spacing page stay in
    /// form after the reader has been there and back.
    fn switch_rows_stay_in_form_after_visiting_mouse() {
        let open = OpenWindow::open();
        open.show(SectionId::Spacing);
        // The built-in display row sits in the closed "More options" fold: no cell until it opens.
        let rows = ["spacing.padding-sides"];
        for anchor in rows {
            assert_eq!(open.text(&row(anchor), "card"), "false", "{anchor} before Mouse");
        }
        for _ in 0..2 {
            open.show(SectionId::Mouse);
            open.show(SectionId::Spacing);
            for anchor in rows {
                assert_eq!(open.text(&row(anchor), "card"), "false", "{anchor} after Mouse");
            }
        }
    }

    /// The preview stays the core's height (no grey strip above it, no extra room) and the
    /// first row is in view on the page, with no scroll: the preview starts at the page's top.
    fn the_spacing_preview_starts_at_the_top_and_leaves_the_first_row_in_view() {
        let open = OpenWindow::open();
        open.show(SectionId::Spacing);
        let header = open.number(&item("spacing"), "y");
        let picture = open.number("appearance-spacing-preview", "height");
        let header_height = open.number("appearance-spacing-header", "height");
        assert!(
            (header_height - picture).abs() <= 1.0,
            "the header is {header_height} px tall around a {picture} px picture"
        );
        let first = open.number(&item("tiling.gap"), "y");
        let first_height = open.number(&item("tiling.gap"), "height");
        let view = open.number("panel", "height");
        assert!(
            first + first_height - header <= view,
            "the first row ends {} px below the preview's top in a {view} px view",
            first + first_height - header
        );
    }

    /// "Adjust each side" is a switch between the one distance (a slider) and the four sides,
    /// off while the sides agree. Flipping it on turns the distance row into the
    /// four sides, and off makes the four sides the distance that holds (the top one): the one
    /// change it sends.
    fn adjust_each_side_is_a_switch_between_the_distance_and_the_builtin_display_row() {
        let base = UiModel::for_locale("en").preferences.general.screen_padding;
        let open = OpenWindow::open();
        open.show(SectionId::Spacing);
        let distance = open.number(&item("tiling.padding"), "y");
        let switch_at = open.number(&item("spacing.padding-sides"), "y");
        assert!(
            distance < switch_at,
            "the switch is under the distance (the built-in display row is in the closed fold)"
        );
        let name = row("spacing.padding-sides");
        assert_eq!(open.root.type_of(&name).as_deref(), Some("SwitchRow"));
        assert_eq!(open.text(&name, "checked"), "false");
        assert_eq!(
            open.text(&name, "label"),
            open.state.text("ui-label-padding-sides")
        );
        let slider = format!("{}-slider", row("tiling.padding"));
        let side = row("spacing.padding-top");
        assert!(open.root.type_of(&slider).is_some());
        assert!(open.root.type_of(&side).is_none());

        assert!(open.root.set_text(&name, "checked", "true"));
        assert!(open.root.emit(&name, "toggled"));
        assert!(support::until(|| open.root.type_of(&side).is_some()));
        assert!(support::until(|| open.root.type_of(&slider).is_none()));
        assert!(open.sent().is_empty());

        assert!(open.root.set_text(&name, "checked", "false"));
        assert!(open.root.emit(&name, "toggled"));
        assert!(support::until(|| open.root.type_of(&slider).is_some()));
        assert!(support::until(|| open.root.type_of(&side).is_none()));
        assert_eq!(open.sent(), [PreferencesChange::SetPadding(base.top)]);
    }

    /// With the sides apart, the distance row is a field for each of the four distances, each
    /// named by its row and with no slider; one of them sends all four sides.
    fn each_side_is_one_row_with_a_field() {
        let base = UiModel::for_locale("en").preferences.general.screen_padding;
        let open = OpenWindow::builder()
            .edit(move |model| model.general.screen_padding.top = base.top + 4)
            .open();
        open.show(SectionId::Spacing);
        let localizer = tessera_i18n::Localizer::with_locale("en");
        assert!(
            open.root
                .type_of(&format!("{}-slider", row("tiling.padding")))
                .is_none()
        );
        let sides = [base.top + 4, base.right, base.bottom, base.left];
        for (side, (anchor, label)) in [
            ("spacing.padding-top", "ui-label-padding-top"),
            ("spacing.padding-right", "ui-label-padding-right"),
            ("spacing.padding-bottom", "ui-label-padding-bottom"),
            ("spacing.padding-left", "ui-label-padding-left"),
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(open.text(&row(anchor), "label"), localizer.text(label));
            assert_eq!(
                open.text(&format!("{}-field", row(anchor)), "value"),
                sides[side].to_string()
            );
        }
        let field = format!("{}-field", row("spacing.padding-right"));
        assert!(open.root.set_text(&field, "value", "31"));
        assert!(open.root.emit(&field, "valueModified"));
        support::settle();
        assert_eq!(
            open.sent(),
            vec![PreferencesChange::SetPaddingSides {
                top: base.top + 4,
                right: 31,
                bottom: base.bottom,
                left: base.left,
            }]
        );
    }

    /// A text the page refused stays in the number box as a draft: Escape, sent with no node,
    /// shows the confirmed value again and keeps the window; with no draft left the next Escape
    /// goes on and closes the window.
    fn escape_on_an_appearance_number_drops_its_draft_then_closes_the_window() {
        let base = UiModel::for_locale("en").preferences.general.screen_padding;
        let open = OpenWindow::builder()
            .edit(move |model| model.general.screen_padding.top = base.top + 4)
            .open();
        open.show(SectionId::Spacing);
        let name = row("spacing.padding-right");
        let field = format!("{name}-field");
        let typed = format!("{field}-text");
        let confirmed = open.text(&name, "typed");
        assert_eq!(confirmed, base.right.to_string());
        assert!(open.root.set_text(&typed, "text", "abc"));
        assert!(open.root.emit(&typed, "editingFinished"));
        assert!(
            support::until(|| open.text(&name, "typed") == "abc"),
            "the page did not keep the refused text as a draft"
        );
        assert!(open.sent().is_empty(), "a refused text reached the session");

        assert!(open.root.press_key(&field, KEY_ESCAPE, 0, ""));
        assert!(
            support::until(|| open.text(&name, "typed") == confirmed),
            "Escape kept the draft"
        );
        assert_eq!(open.text(&typed, "text"), confirmed);
        assert_eq!(
            open.text("preferences", "visible"),
            "true",
            "Escape closed the window with a draft open"
        );

        assert!(open.root.press_key(&field, KEY_ESCAPE, 0, ""));
        assert!(
            support::until(|| open.text("preferences", "visible") == "false"),
            "with no draft Escape did not close the window"
        );
    }

    /// Switching the notice channel between Plasma notifications and on-screen overlay with the
    /// Application page open updates the dependent HUD rows and keeps the test notice button live
    /// without closing or reopening the window.
    fn toggling_notice_channel_updates_dependent_rows_and_test_button_live() {
        use tessera_settings::NotificationStyle;

        let open = OpenWindow::builder()
            .follow(|model, change| {
                if let PreferencesChange::SetNotificationStyle(style) = change {
                    model.general.notification_style = *style;
                }
            })
            .open();
        open.show(SectionId::Application);

        let channel = row("application.notification-style");
        let overlay_option = format!("{channel}-option-0");
        let system_option = format!("{channel}-option-1");
        let test_button = format!("{}.button", row("application.test-notification"));
        let dependent = [
            row("application.layout-hud"),
            row("application.layout-hud-space"),
            row("application.window-count-hud"),
            row("application.hud-duration"),
        ];

        assert_eq!(open.text(&overlay_option, "checked"), "false");
        assert_eq!(open.text(&system_option, "checked"), "true");
        assert!(open.root.type_of(&test_button).is_some(), "test notice button missing");
        for name in &dependent {
            assert!(open.root.type_of(name).is_none(), "{name} shown under System");
        }

        assert!(open.root.emit(&overlay_option, "toggle"));
        assert!(support::until(|| open.root.type_of(&dependent[0]).is_some()));
        for name in &dependent {
            assert!(
                open.root.type_of(name).is_some(),
                "{name} did not appear live under Overlay"
            );
        }
        assert_eq!(open.text(&overlay_option, "checked"), "true");
        assert_eq!(open.text(&system_option, "checked"), "false");
        assert_eq!(
            open.sent(),
            vec![PreferencesChange::SetNotificationStyle(NotificationStyle::Hud)]
        );

        assert!(open.root.emit(&test_button, "clicked"));
        support::settle();
        assert_eq!(
            open.sent().last(),
            Some(&PreferencesChange::TestNotification)
        );

        assert!(open.root.emit(&system_option, "toggle"));
        assert!(support::until(|| open.root.type_of(&dependent[0]).is_none()));
        for name in &dependent {
            assert!(
                open.root.type_of(name).is_none(),
                "{name} did not hide live under System"
            );
        }
        assert_eq!(
            open.sent().last(),
            Some(&PreferencesChange::SetNotificationStyle(NotificationStyle::System))
        );
    }

    /// The prototype's `.screen` fill is `linear-gradient(135deg, ...)`: iso-colour lines run at
    /// 45 degrees, so the colour at (x, y) is the stop mix at `(x + y) / (w + h)` whatever the
    /// aspect. A horizontal or vertical gradient puts the corners and the two anti-diagonal
    /// points on other colours.
    fn the_spacing_preview_fill_is_a_135_degree_gradient() {
        // The fill starts in the theme's accent and ends in the core's accent fill, which are one
        // colour under a themed window: pin two far apart so the stops tell a direction whatever
        // accent the process had.
        let _pinned = PinnedAccent::new((200, 40, 40));
        let drawn = DrawnValues::DEFAULT.with_accent(PreviewColor(40, 40, 200));
        let open = OpenWindow::builder().drawn(drawn).open();
        open.show(SectionId::Spacing);
        let (w, h) = (
            open.number("appearance-spacing-gradient", "width"),
            open.number("appearance-spacing-gradient", "height"),
        );
        let inset = open.number("appearance-spacing-canvas", "radius") + 3.0;
        let stop = |name: &str| premultiplied(&open.text("appearance-spacing-gradient", name));
        let (start, end) = (stop("startColor"), stop("endColor"));
        assert!(
            (0..4).any(|c| start[c].abs_diff(end[c]) >= 8),
            "the stops {start:?} and {end:?} are too close to tell a direction"
        );

        let s = w.min(h);
        let points = [
            (inset, inset),
            (w - inset, h - inset),
            (w - inset, inset),
            (inset, h - inset),
            (s - inset, inset),
            (inset, s - inset),
        ];
        for (x, y) in points {
            let got = open
                .root
                .item_pixel("appearance-spacing-gradient", x, y)
                .unwrap_or_else(|| panic!("no pixel of the gradient at ({x}, {y})"));
            let t = (x + y) / (w + h);
            let want: Vec<f64> = (0..4)
                .map(|c| f64::from(start[c]) + (f64::from(end[c]) - f64::from(start[c])) * t)
                .collect();
            for c in 0..4 {
                assert!(
                    (f64::from(got[c]) - want[c]).abs() <= 4.0,
                    "pixel ({x}, {y}) of {w}x{h} is {got:?}, a 135deg gradient gives {want:?} (t = {t})"
                );
            }
        }
    }

    /// The "More options" fold of the Spacing page draws its rows once the reader opens it:
    /// smart outer spacing and the built-in display row sit under its header.
    fn the_open_more_options_fold_draws_its_rows() {
        let open = OpenWindow::open();
        open.show(SectionId::Spacing);
        // The fold's node has no key: its object name ends at the dash.
        let fold = "settings-box-";
        assert_eq!(
            open.text(&format!("{fold}-title"), "text"),
            open.state.text("ui-fold-more-options")
        );
        let rows = ["spacing.smart-gaps", "spacing.disable-padding"];
        for anchor in rows {
            assert!(open.root.type_of(&row(anchor)).is_none(), "{anchor} while the fold is closed");
        }
        open.click(fold, "open the More options fold");
        for anchor in rows {
            assert!(open.root.type_of(&row(anchor)).is_some(), "{anchor} in the open fold");
        }
        // The header stands over the rows, not behind them.
        let under = || {
            let [_, top, _, height] = open.root.item_rect(fold).expect("the header is drawn");
            let first = open.root.item_rect(&row(rows[0])).expect("the row is drawn")[1];
            (top + height, first)
        };
        support::until(|| under().0 <= under().1 + 1.0);
        support::settle();
        let (foot, first) = under();
        assert!(foot <= first + 1.0, "the header ends at {foot}, its first row starts at {first}");
    }
}
