// SPDX-License-Identifier: GPL-3.0-or-later
//! What no offscreen run proves: a layer-shell surface on a live Wayland compositor, and the
//! placement of the window by the X11 composition root. The X window (id, size,
//! frameless, kept above) is
//! checked by `hud_x11` on a private X server.

use crate::support;
use crate::support::fixtures::{PinnedScheme, Probe, QmlProbe};
use crate::support::show_card;
use std::rc::Rc;
use tessera_core::geometry::Rect;
use tessera_core::layout::LayoutId;
use tessera_i18n::{Localizer, TextDirection};
use tessera_ui::hud::{Hud, HudColor, HudMessage, HudNotice, HudSurface, NoticeAction, fit_card};
use tessera_ui::toolkit::component::{Level, NodeKind, TextRef};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::hud::hud;
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui::tray::TrayAction;
use tessera_ui_qt::hud::{
    CardContent, HUD_LAYER_URL, HUD_URL, QtHud, card_content, card_style_json, layout_frames_json,
    load, miniature_frames_json,
};
use tessera_ui_qt::palette;
use tessera_ui_qt::peers::factory::QtFactory;
use tessera_ui_qt::platform::shim::{self, Root};

struct HudGuard(QtHud);

impl HudGuard {
    fn detached(
        timeout: std::time::Duration,
        localizer: std::sync::Arc<Localizer>,
        drawn: DrawnValues,
    ) -> Self {
        Self(QtHud::detached(timeout, localizer, drawn))
    }
}

impl std::ops::Deref for HudGuard {
    type Target = QtHud;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl Drop for HudGuard {
    fn drop(&mut self) {
        self.0.destroy();
    }
}

fn load_hud() -> Root {
    support::track(load(HUD_URL, &DrawnValues::DEFAULT))
        .unwrap_or_else(|| panic!("{HUD_URL} does not load"))
}

/// `#aarrggbb`, how Qt writes a colour that is not opaque (`#rrggbb` when it is).
fn qt_color(color: HudColor) -> String {
    let alpha = (f64::from(color.alpha_percent) * 2.55).round() as u8;
    let rgb = format!("{:02x}{:02x}{:02x}", color.red, color.green, color.blue);
    if alpha == 255 {
        format!("#{rgb}")
    } else {
        format!("#{alpha:02x}{rgb}")
    }
}

/// The colour as Qt reads it back: an opaque colour loses its alpha.
fn as_qt_reads(colour: &str) -> String {
    match colour.strip_prefix("#ff") {
        Some(rest) if rest.len() == 6 => format!("#{rest}"),
        _ => colour.to_owned(),
    }
}

/// `(pixel size, weight)` of the font of `object`, from Qt's `QFont::toString`
/// (`family,pointSize,pixelSize,styleHint,weight,...`).
fn font(root: Root, object: &str) -> (f64, u32) {
    let font = root.text(object, "font");
    let fields: Vec<&str> = font.split(',').collect();
    let field = |index: usize| fields.get(index).copied().unwrap_or("");
    (
        field(2)
            .parse()
            .unwrap_or_else(|_| panic!("no pixel size in {font}")),
        field(4)
            .parse()
            .unwrap_or_else(|_| panic!("no weight in {font}")),
    )
}

/// What `present` takes: the JSON the surface builds from a notice.
fn content_json(message: &str, detail: &str, summary: &str, frames: &str) -> String {
    CardContent {
        title: message.to_owned(),
        detail: detail.to_owned(),
        summary: summary.to_owned(),
        frames: frames.to_owned(),
        ..CardContent::default()
    }
    .json()
}

/// Shows the notice of the tall layout with `title` and `detail` and returns the window.
fn present_layout(title: &str, detail: &str) -> Root {
    let root = load_hud();
    let content = content_json(
        title,
        detail,
        "",
        &layout_frames_json(&DrawnValues::DEFAULT, LayoutId::Tall),
    );
    assert!(root.invoke_text("present", &content, 5000));
    support::settle();
    root
}

/// The area the core fits the card to in these tests: inside the one screen of the offscreen
/// platform, which starts at the origin.
fn work_area() -> Rect {
    Rect::new(0, 0, 400, 300).expect("a work area")
}

/// The text block the card shows, as the core is told it: the widest line, the lines stacked
/// with the gap the core names.
fn measured_text(root: Root) -> (u32, u32) {
    let gap = f64::from(DrawnValues::DEFAULT.hud.line_gap);
    let width = root
        .number("message", "contentWidth")
        .max(root.number("detail", "contentWidth"));
    let height = root.number("message", "height") + root.number("detail", "height") + gap;
    (width.ceil() as u32, height.ceil() as u32)
}

crate::support::qt_tests! {
    fn the_overlay_sheet_loads_from_its_qrc_url() {
        let url = "qrc:/qt/qml/app/tesseratiling/tessera/qml/OverlaySheet.qml";
        assert!(support::track(tessera_ui_qt::platform::shim::load(url)).is_some(), "{url} does not load");
    }

    fn a_card_the_core_has_not_drawn_yet_holds_valid_font_weights() {
        let root = support::track(tessera_ui_qt::platform::shim::load(HUD_URL))
            .unwrap_or_else(|| panic!("{HUD_URL} does not load"));
        for weight in ["titleWeight", "detailWeight", "nameWeight"] {
            assert!(
                root.number("card", weight) >= 1.0,
                "card.{weight} is not a weight Qt accepts"
            );
        }
    }

    fn the_hud_window_loads_from_its_qrc_url_with_the_catalog_title() {
        let root = load_hud();
        let title = root.text("hud", "title");
        assert!(!title.is_empty(), "the window has no title");
        assert_ne!(
            title, "hud-window-title",
            "the title is the catalog id, not its text"
        );
        assert_eq!(
            title,
            tessera_i18n::Localizer::with_locale("en").text("hud-window-title")
        );
    }

    fn less_motion_uses_the_neutral_long_duration_boundary() {
        let fixture = QmlProbe::write_file("MotionDuration.qml", r#"
            import QtQuick
            import app.tesseratiling.tessera
            Window {
                objectName: "motionProbe"
                readonly property int longDuration: Translation.longDuration
            }
        "#);
        let probe = support::track(shim::load(&fixture.url)).expect("load the motion probe");
        let duration = probe.number("motionProbe", "longDuration");
        let root = load_hud();
        assert!(duration.is_finite() && duration >= 0.0, "invalid native duration: {duration}");
        assert_eq!(root.text("hud", "lessMotion"), (duration <= 1.0).to_string());
    }

    fn each_card_speaks_its_summary_once() {
        let root = load_hud();
        shim::record_announcements(true);
        for summary in ["Columns, two windows", "Rows, three windows"] {
            let content = content_json("Layout", "", summary, "");
            assert!(root.invoke_text("present", &content, 5000));
            support::settle();
        }
        let heard = shim::take_announcements();
        shim::record_announcements(false);
        assert_eq!(heard, vec![
            (shim::Politeness::Polite, "Columns, two windows".to_owned()),
            (shim::Politeness::Polite, "Rows, three windows".to_owned()),
        ]);
    }

    fn present_shows_the_line_and_dismiss_takes_the_card_away() {
        let root = load_hud();
        let content = content_json("Layout: columns", "", "", "");
        assert!(root.invoke_text("present", &content, 5000));
        support::settle();
        assert_eq!(root.text("message", "text"), "Layout: columns");
        assert_eq!(root.text("hud", "visible"), "true");
        assert_ne!(
            root.window_id(),
            0,
            "a shown window has a platform id the composition root can place"
        );
        assert!(root.text("hud", "pixelWidth").parse::<f64>().unwrap() > 0.0);
        assert!(root.text("hud", "pixelHeight").parse::<f64>().unwrap() > 0.0);

        assert!(root.invoke("dismiss"));
        support::settle();
        assert_eq!(root.text("hud", "visible"), "false");
    }

    fn the_notice_draws_the_layout_thumbnail_beside_its_name() {
        let root = load_hud();
        let frames = layout_frames_json(&DrawnValues::DEFAULT, LayoutId::Tall);
        assert!(
            frames.starts_with("[{") && frames.ends_with("}]"),
            "{frames}"
        );
        let content = content_json(
            "Main on left",
            "Work · 2 windows",
            "Layout: Main on left (Work · 2 windows)",
            &frames,
        );
        assert!(root.invoke_text("present", &content, 5000));
        support::settle();
        assert_eq!(root.text("thumbnail", "visible"), "true");
        assert_eq!(root.text("thumbnail", "frames"), frames);
        assert_eq!(root.text("message", "text"), "Main on left");
        // The second line sits under the name.
        assert_eq!(root.text("detail", "text"), "Work · 2 windows");
        assert_eq!(root.text("detail", "visible"), "true");

        let content = content_json("Bye", "", "Bye", "");
        assert!(root.invoke_text("present", &content, 5000));
        support::settle();
        assert_eq!(
            root.text("thumbnail", "visible"),
            "false",
            "no layout, no drawing"
        );
        assert_eq!(root.text("detail", "visible"), "false", "no second line");
    }



    fn failed_comparison_refresh_keeps_the_still_image() {
        use tessera_ui::hud::HudPictureSource;
        let root = load_hud();
        let mut notice = HudNotice::told(Level::Info, "Swap offer");
        let failed = load_hud();
        assert!(failed.set_text("hud", "deviceScale", "4294967295"));
        let mut initial = HudNotice::told(Level::Info, "Swap offer");
        initial.comparison = Some((HudPictureSource::BuiltIn(LayoutId::Tall), HudPictureSource::BuiltIn(LayoutId::Grid)));
        let initial = card_content(&Hud::tree(&initial), &Localizer::with_locale("en"), &DrawnValues::DEFAULT);
        show_card(failed, &initial, &DrawnValues::DEFAULT, TextDirection::Ltr, Some(Rect::new(0, 0, 1120, 900).unwrap()), 15000);
        assert!(support::until(|| failed.text("hud", "swapCacheKey").is_empty()));
        assert_eq!(failed.text("comparison-row", "visible"), "false");
        notice.comparison = Some((HudPictureSource::BuiltIn(LayoutId::Tall), HudPictureSource::BuiltIn(LayoutId::Grid)));
        let content = card_content(&Hud::tree(&notice), &Localizer::with_locale("en"), &DrawnValues::DEFAULT);
        show_card(root, &content, &DrawnValues::DEFAULT, TextDirection::Ltr, Some(Rect::new(0, 0, 1120, 900).unwrap()), 15000);
        assert!(support::until(|| root.text_of("comparison-now", "imageReady").as_deref() == Some("true")));
        let key = root.text("hud", "swapCacheKey");
        assert!(root.set_text("hud", "deviceScale", "4294967295"));
        let elapsed = Rc::new(std::cell::Cell::new(false));
        let done = elapsed.clone();
        shim::once(std::time::Duration::from_secs(2), Box::new(move || done.set(true)));
        assert!(support::until(|| elapsed.get()));
        assert_eq!(root.text("hud", "swapCacheKey"), key);
        assert_eq!(root.text("comparison-now", "imageReady"), "true");
    }

    fn replacing_another_hud_retires_its_comparison() {
        use tessera_ui::hud::HudPictureSource;
        let old = load_hud();
        let new = load_hud();
        let mut notice = HudNotice::told(Level::Info, "Swap offer");
        notice.comparison = Some((HudPictureSource::BuiltIn(LayoutId::Tall), HudPictureSource::BuiltIn(LayoutId::Grid)));
        let content = card_content(&Hud::tree(&notice), &Localizer::with_locale("en"), &DrawnValues::DEFAULT);
        let area = Some(Rect::new(0, 0, 1120, 900).unwrap());
        show_card(old, &content, &DrawnValues::DEFAULT, TextDirection::Ltr, area, 15000);
        assert!(support::until(|| old.text_of("comparison-now", "imageReady").as_deref() == Some("true")));
        assert!(!old.text("hud", "swapCacheKey").is_empty());
        show_card(new, &content, &DrawnValues::DEFAULT, TextDirection::Ltr, area, 15000);
        assert_eq!(old.text("hud", "swapCacheKey"), "");
        assert_eq!(old.text("comparison-row", "visible"), "false");
        assert!(support::until(|| new.text_of("comparison-now", "imageReady").as_deref() == Some("true")));
    }
    fn closing_gated_comparison_does_not_wait_or_apply_the_late_result() {
        use tessera_ui::hud::HudPictureSource;
        let root = load_hud();
        let mut notice = HudNotice::told(Level::Info, "Swap offer");
        notice.comparison = Some((HudPictureSource::BuiltIn(LayoutId::Tall), HudPictureSource::BuiltIn(LayoutId::Grid)));
        let content = card_content(&Hud::tree(&notice), &Localizer::with_locale("en"), &DrawnValues::DEFAULT);
        let (entered, release) = tessera_ui_qt::hud::gate_comparison_preparation();
        show_card(root, &content, &DrawnValues::DEFAULT, TextDirection::Ltr, Some(work_area()), 15000);
        entered.recv_timeout(std::time::Duration::from_secs(10)).expect("preparation begins");
        let (closed, wait) = std::sync::mpsc::channel();
        let releaser = std::thread::spawn(move || {
            let finished = wait.recv_timeout(std::time::Duration::from_secs(1)).is_ok();
            release.send(()).unwrap();
            finished
        });
        let replacement = CardContent { title: "Replacement".into(), ..Default::default() };
        show_card(root, &replacement, &DrawnValues::DEFAULT, TextDirection::Ltr, Some(work_area()), 15000);
        closed.send(()).unwrap();
        assert!(releaser.join().unwrap(), "closing waited for preparation");
        support::settle();
        assert_eq!(root.text("message", "text"), "Replacement");
        assert_eq!(root.text("hud", "swapCacheKey"), "");
        assert_eq!(root.text("comparison-row", "visible"), "false");
        let mut final_card = content.clone();
        final_card.title = "Final".into();
        show_card(root, &final_card, &DrawnValues::DEFAULT, TextDirection::Ltr, Some(work_area()), 15000);
        assert!(support::until(|| root.text_of("comparison-now", "imageReady").as_deref() == Some("true")));
        assert_eq!(root.text("message", "text"), "Final");
    }

    fn destroy_and_missing_work_area_retire_comparisons() {
        use tessera_ui::hud::HudPictureSource;
        let mut notice = HudNotice::told(Level::Info, "Swap offer");
        notice.comparison = Some((HudPictureSource::BuiltIn(LayoutId::Tall), HudPictureSource::BuiltIn(LayoutId::Grid)));
        let tree = Hud::tree(&notice);
        let content = card_content(&tree, &Localizer::with_locale("en"), &DrawnValues::DEFAULT);
        let root = load(HUD_URL, &DrawnValues::DEFAULT).expect("HUD window");
        show_card(root, &content, &DrawnValues::DEFAULT, TextDirection::Ltr, Some(work_area()), 15000);
        assert!(!root.text("hud", "swapCacheKey").is_empty());
        assert!(root.invoke("dismiss"));
        assert_eq!(root.text("hud", "swapCacheKey"), "");
        show_card(root, &content, &DrawnValues::DEFAULT, TextDirection::Ltr, Some(work_area()), 15000);
        assert!(!root.text("hud", "swapCacheKey").is_empty());
        show_card(root, &content, &DrawnValues::DEFAULT, TextDirection::Ltr, None, 15000);
        assert_eq!(root.text("hud", "swapCacheKey"), "");
        assert!(root.invoke("deleteLater"));
        shim::flush_deferred_deletes();
        let hud = HudGuard::detached(std::time::Duration::from_secs(15), std::sync::Arc::new(Localizer::with_locale("en")), DrawnValues::DEFAULT);
        hud.place_within(work_area());
        hud.show(&tree);
        let root = support::track(hud.window_root()).expect("visible HUD");
        assert!(!root.text("hud", "swapCacheKey").is_empty());
        hud.destroy();
        assert_eq!(root.text("hud", "swapCacheKey"), "");
        assert_eq!(root.text("hud", "visible"), "false");
    }




    fn swap_picture_preparation_does_not_block_the_qt_thread() {
        use tessera_ui::hud::HudPictureSource;
        let root = load_hud();

        assert!(root.set_text("hud", "deviceScale", "2"));
        let mut notice = HudNotice::told(Level::Info, "Swap offer");
        notice.comparison = Some((HudPictureSource::BuiltIn(LayoutId::Tall), HudPictureSource::BuiltIn(LayoutId::Grid)));
        let content = card_content(&Hud::tree(&notice), &Localizer::with_locale("en"), &DrawnValues::DEFAULT);
        let qt_thread = std::thread::current().id();
        tessera_ui_qt::hud::take_comparison_preparation_threads();
        show_card(root, &content, &DrawnValues::DEFAULT, TextDirection::Ltr, Some(Rect::new(0, 0, 1120, 900).unwrap()), 15000);
        let mut threads = tessera_ui_qt::hud::take_comparison_preparation_threads();
        assert!(support::until(|| root.text_of("comparison-now", "imageReady").as_deref() == Some("true")));
        assert!(support::until(|| root.text_of("comparison-suggested", "imageReady").as_deref() == Some("true")));
        assert!(support::until(|| root.number("card", "comparisonIndex") > 0.0));
        threads.extend(tessera_ui_qt::hud::take_comparison_preparation_threads());

        assert!(threads.len() >= 2, "the still and animation were prepared");
        assert!(threads.into_iter().all(|thread| thread != qt_thread), "the Qt thread prepared artwork");
        assert!(support::until(|| root.number("card", "comparisonIndex") == 75.0), "the two passes end on the still");
        assert!(tessera_ui_qt::hud::take_comparison_preparation_threads().is_empty(), "playing the passes prepared artwork again");
    }

    fn swap_picture_keeps_the_old_image_until_the_new_scale_is_ready() {
        use tessera_ui::hud::HudPictureSource;
        let root = load_hud();
        let mut notice = HudNotice::told(Level::Info, "Swap offer");
        notice.comparison = Some((HudPictureSource::BuiltIn(LayoutId::Tall), HudPictureSource::BuiltIn(LayoutId::Grid)));
        let content = card_content(&Hud::tree(&notice), &Localizer::with_locale("en"), &DrawnValues::DEFAULT);
        show_card(root, &content, &DrawnValues::DEFAULT, TextDirection::Ltr, Some(Rect::new(0, 0, 1120, 900).unwrap()), 15000);
        assert!(support::until(|| root.text_of("comparison-now", "imageReady").as_deref() == Some("true")));
        let key = root.text("hud", "swapCacheKey");
        assert!(root.set_text("hud", "lessMotion", "true"));
        assert!(support::until(|| root.text("hud", "swapCacheKey") != key && root.text("comparison-now", "imageReady") == "true"));
        let key = root.text("hud", "swapCacheKey");
        let (w, h) = (root.number("comparison-now", "width"), root.number("comparison-now", "height"));
        let pixel = root.item_pixel("comparison-now", w * 0.25, h * 0.5).expect("old picture");
        assert!(root.set_text("hud", "deviceScale", "2"));
        assert_eq!(root.text("hud", "swapCacheKey"), key, "the old image stays while preparing");
        assert_eq!(root.item_pixel("comparison-now", w * 0.25, h * 0.5), Some(pixel));
        assert!(support::until(|| root.text("hud", "swapCacheKey") != key && root.text("comparison-now", "imageReady") == "true"));
    }

    fn swap_picture_accent_refresh_is_prepared_off_the_qt_thread() {
        use tessera_ui::hud::HudPictureSource;
        let mut notice = HudNotice::told(Level::Info, "Swap offer");
        notice.comparison = Some((HudPictureSource::BuiltIn(LayoutId::Tall), HudPictureSource::BuiltIn(LayoutId::Grid)));
        let hud = HudGuard::detached(std::time::Duration::from_secs(15), std::sync::Arc::new(Localizer::with_locale("en")), DrawnValues::DEFAULT);
        hud.place_within(Rect::new(0, 0, 1120, 900).unwrap());
        hud.show(&Hud::tree(&notice));
        let root = support::track(hud.window_root()).expect("visible HUD");
        assert!(support::until(|| root.text_of("comparison-now", "imageReady").as_deref() == Some("true")));
        let key = root.text("hud", "swapCacheKey");
        assert!(root.set_text("hud", "lessMotion", "true"));
        assert!(support::until(|| root.text("hud", "swapCacheKey") != key && root.text("comparison-now", "imageReady") == "true"));
        let key = root.text("hud", "swapCacheKey");
        let (w, h) = (root.number("comparison-now", "width"), root.number("comparison-now", "height"));
        let old = root.item_pixel("comparison-now", w * 0.25, h * 0.5).expect("old accent");
        tessera_ui_qt::hud::take_comparison_preparation_threads();
        tessera_ui::plugin::notify_accent(Some([255, 128, 0]));
        assert!(support::until(|| root.text("hud", "swapCacheKey") != key && root.text("comparison-now", "imageReady") == "true"));
        assert!(support::until(|| root.item_pixel("comparison-now", w * 0.25, h * 0.5).is_some_and(|pixel| pixel != old)), "the visible picture follows the accent");
        let threads = tessera_ui_qt::hud::take_comparison_preparation_threads();
        assert!(!threads.is_empty());
        assert!(threads.into_iter().all(|thread| thread != std::thread::current().id()));
        hud.destroy();
        tessera_ui::plugin::notify_accent(None);
    }

    fn closing_a_card_during_preparation_does_not_update_its_replacement() {
        use tessera_ui::hud::HudPictureSource;
        let old = load(HUD_URL, &DrawnValues::DEFAULT).expect("HUD window");
        assert!(old.set_text("hud", "deviceScale", "2"));
        let mut notice = HudNotice::told(Level::Info, "Old comparison");
        notice.comparison = Some((HudPictureSource::BuiltIn(LayoutId::Tall), HudPictureSource::BuiltIn(LayoutId::Grid)));
        let content = card_content(&Hud::tree(&notice), &Localizer::with_locale("en"), &DrawnValues::DEFAULT);
        show_card(old, &content, &DrawnValues::DEFAULT, TextDirection::Ltr, Some(Rect::new(0, 0, 1120, 900).unwrap()), 15000);
        assert!(old.invoke("deleteLater"));
        shim::flush_deferred_deletes();
        let replacement = load_hud();
        assert!(replacement.invoke_text("present", &content_json("Replacement", "", "Replacement", ""), 15000));
        let elapsed = Rc::new(std::cell::Cell::new(false));
        let done = elapsed.clone();
        shim::once(std::time::Duration::from_secs(2), Box::new(move || done.set(true)));
        assert!(support::until(|| elapsed.get()));
        assert_eq!(replacement.text("message", "text"), "Replacement");
        assert_eq!(replacement.text("comparison-row", "visible"), "false");
    }

    fn swap_offer_shows_both_comparison_pictures() {
        use tessera_ui::hud::HudPictureSource;
        let root = load_hud();
        let mut notice = HudNotice::told(Level::Info, "Swap offer\nThese windows do not fit");
        notice.comparison = Some((HudPictureSource::BuiltIn(LayoutId::Tall), HudPictureSource::BuiltIn(LayoutId::Grid)));
        let content = card_content(&Hud::tree(&notice), &Localizer::with_locale("en"), &DrawnValues::DEFAULT);
        show_card(root, &content, &DrawnValues::DEFAULT, TextDirection::Ltr, Some(Rect::new(0, 0, 1120, 900).unwrap()), 15000);
        support::settle();
        assert_eq!(root.text_of("comparison-now", "visible").as_deref(), Some("true"));
        assert_eq!(root.text_of("comparison-suggested", "visible").as_deref(), Some("true"));
        assert!(root.number("comparison-now", "width") > 0.0);
        assert_eq!(root.number("comparison-now", "width"), root.number("comparison-suggested", "width"));
        assert!(support::until(|| root.text("comparison-now", "imageReady") == "true"));
        assert!(support::until(|| root.text("comparison-suggested", "imageReady") == "true"));
        let pixels = |name: &str| {
            let width = root.number(name, "width");
            let height = root.number(name, "height");
            [0.15, 0.35, 0.55, 0.75, 0.9].into_iter().flat_map(|y| [0.15, 0.35, 0.55, 0.75, 0.9].into_iter().map(move |x| root.item_pixel(name, x * width, y * height).unwrap())).collect::<Vec<_>>()
        };
        let current = pixels("comparison-now");
        let proposed = pixels("comparison-suggested");
        assert!(current.iter().any(|pixel| pixel[0] > 0));
        assert!(proposed.iter().any(|pixel| pixel[0] > 0));
        assert!(support::until(|| pixels("comparison-now") != current));
        assert!(support::until(|| pixels("comparison-suggested") != proposed));
        assert!(support::until(|| root.number("card", "comparisonIndex") == 75.0));
        assert_ne!(pixels("comparison-now"), pixels("comparison-suggested"));
        let old_key = root.text("hud", "swapCacheKey");
        let next_scale = if root.number("hud", "deviceScale") == 1.0 { "2" } else { "1" };
        root.set_text("hud", "deviceScale", next_scale);
        assert!(support::until(|| root.text("hud", "swapCacheKey") != old_key));
        assert!(support::until(|| root.text_of("comparison-now", "imageReady").as_deref() == Some("true") && root.text_of("comparison-suggested", "imageReady").as_deref() == Some("true")));
        let key = root.text("hud", "swapCacheKey");
        let contrast = root.text("hud", "moreContrast") == "true";
        root.set_text("hud", "moreContrast", if contrast { "false" } else { "true" });
        assert!(support::until(|| root.text("hud", "swapCacheKey") != key));
        let screenshot = std::env::temp_dir().join(format!("tessera-qt-swap-comparison-{}.png", std::process::id()));
        assert!(root.grab_png(&screenshot));
        show_card(root, &content, &DrawnValues::DEFAULT, TextDirection::Rtl, Some(Rect::new(0, 0, 1120, 900).unwrap()), 5000);
        support::settle();
        assert!(root.number("comparison-now-column", "x") > root.number("comparison-suggested-column", "x"));
        assert_eq!(root.text("comparison-arrow", "text"), "←");
        std::fs::remove_file(screenshot).unwrap();
    }

    fn swap_offer_keeps_its_action_when_picture_cannot_be_prepared() {
        use tessera_ui::hud::HudPictureSource;
        let root = load_hud();
        root.set_text("hud", "buttonLabels", r#"["Apply"]"#);
        let mut notice = HudNotice::told(Level::Info, "Swap offer");
        notice.comparison = Some((HudPictureSource::BuiltIn(LayoutId::Tall), HudPictureSource::BuiltIn(LayoutId::Grid)));
        let content = card_content(&Hud::tree(&notice), &Localizer::with_locale("en"), &DrawnValues::DEFAULT);
        show_card(root, &content, &DrawnValues::DEFAULT, TextDirection::Ltr, Some(Rect::new(0, 0, 140, 900).unwrap()), 5000);
        support::settle();
        assert_eq!(root.text("hud", "visible"), "true");
        assert_eq!(root.text("message", "text"), "Swap offer");
        assert_eq!(root.text("hudButton0", "text"), "Apply");
    }

    fn swap_picture_names_wrap_and_describe_the_arrangement() {
        use tessera_ui::hud::HudPictureSource;
        let root = load_hud();
        let area = Rect::new(0, 0, 1000, 600).unwrap();
        let picture = || HudPictureSource::Evaluated { name: "A very long custom layout name that must wrap in the comparison".into(), area, placements: vec![] };
        let mut notice = HudNotice::told(Level::Info, "Swap offer");
        notice.comparison = Some((picture(), picture()));
        let tree = Hud::tree(&notice);
        let localizer = Localizer::with_locale("en");
        let parts = tessera_ui::toolkit::hud::HudParts::of(&tree).unwrap().comparison.unwrap();
        let expected = parts.now.accessible_name.as_ref().unwrap().resolve(&localizer);
        let content = card_content(&tree, &localizer, &DrawnValues::DEFAULT);
        show_card(root, &content, &DrawnValues::DEFAULT, TextDirection::Ltr, Some(Rect::new(0, 0, 430, 900).unwrap()), 5000);
        support::settle();
        assert!(support::until(|| root.text_of("comparison-now-name", "lineCount").and_then(|value| value.parse::<u32>().ok()).is_some_and(|count| count > 1)));
        assert!(support::until(|| root.accessible_name("comparison-now").as_deref() == Some(expected.as_str())));
        let card = DrawnValues::DEFAULT.hud;
        for name in ["comparison-now-name", "comparison-suggested-name"] {
            assert_eq!(font(root, name), (f64::from(card.detail_font_size), u32::from(card.title_font_weight.css())), "{name}");
            assert_eq!(root.text(name, "color"), qt_color(palette::resolve(card.text, true)), "{name}");
        }
    }

    fn the_line_hides_itself_after_its_timeout() {
        let root = load_hud();
        assert!(root.invoke_text("present", &content_json("Bye", "", "", ""), 60));
        support::settle();
        support::settle();
        assert_eq!(
            root.text("hud", "visible"),
            "false",
            "the card outlived its timeout"
        );
    }

    fn the_card_takes_the_look_of_the_neutral_card() {
        let root = present_layout("Main on left", "Work");
        assert_eq!(root.number("card", "radius"), f64::from(DrawnValues::DEFAULT.hud.radius));
        assert_eq!(root.text("card", "color"), qt_color(palette::resolve(DrawnValues::DEFAULT.hud.background, true)));
        assert_eq!(root.text("message", "color"), qt_color(palette::resolve(DrawnValues::DEFAULT.hud.text, true)));
        assert_eq!(root.text("detail", "color"), qt_color(palette::resolve(DrawnValues::DEFAULT.hud.detail, true)));
        assert_eq!(
            root.number("thumbnail", "width"),
            f64::from(DrawnValues::DEFAULT.hud.thumbnail_width)
        );
        // Two lines with fonts of their own: the name larger and heavier than the detail.
        assert_eq!(
            font(root, "message"),
            (
                f64::from(DrawnValues::DEFAULT.hud.title_font_size),
                u32::from(DrawnValues::DEFAULT.hud.title_font_weight.css())
            )
        );
        assert_eq!(
            font(root, "detail"),
            (
                f64::from(DrawnValues::DEFAULT.hud.detail_font_size),
                u32::from(DrawnValues::DEFAULT.hud.detail_font_weight.css())
            )
        );
        assert_ne!(font(root, "message"), font(root, "detail"));
        if let Some(dir) = support::fixtures::kept_screenshot_dir() {
            let path = dir.join("hud-qt.png");
            assert!(root.grab_png(&path), "the card renders to {path:?}");
        }
    }

    /// The card kept as evidence when `TESSERA_QML_SCREENSHOT_DIR` is set, in the form it takes
    /// for a notice without a layout: one line, no thumbnail, the narrowest the card is.
    fn the_card_is_kept_in_its_narrow_form() {
        let root = load_hud();
        let content = content_json("Main on left", "", "Main on left", "");
        assert!(root.invoke_text("present", &content, 5000));
        support::settle();
        assert_eq!(root.text("message", "text"), "Main on left");
        assert_eq!(root.text("detail", "visible"), "false", "a title alone");
        assert_eq!(root.text("thumbnail", "visible"), "false", "no layout");
        if let Some(dir) = support::fixtures::kept_screenshot_dir() {
            let path = dir.join("hud-qt-compact.png");
            assert!(root.grab_png(&path), "the card renders to {path:?}");
        }
    }

    /// Every key of the card's style reaches the card: the QML holds no measure or colour of
    /// its own, so a key the style names and the card does not carry shows here.
    fn the_hud_window_card_takes_every_style_key_from_hud_card() {
        let root = load_hud();
        let style = card_style_json(&DrawnValues::DEFAULT);
        let keys: serde_json::Map<String, serde_json::Value> =
            serde_json::from_str(&style).expect("the card style is a JSON object");
        assert!(!keys.is_empty(), "the card style names no property");
        for (property, value) in &keys {
            let shown = root.text("card", property);
            match value {
                serde_json::Value::Number(number) => assert_eq!(
                    shown
                        .parse::<f64>()
                        .unwrap_or_else(|_| panic!("card.{property} is not a number")),
                    number.as_f64().unwrap_or_default(),
                    "card.{property}"
                ),
                serde_json::Value::String(colour) => {
                    assert_eq!(shown, as_qt_reads(colour), "card.{property}");
                }
                other => panic!("the card style holds {other} for {property}"),
            }
        }
    }

    /// Every layout and visual value on the live HUD window and card comes from
    /// `DrawnValues::hud`: loading with `tessera_ui_test_support::test_support::DRAWN_PROBE` changes every card property,
    /// room and text font away from the defaults.
    fn the_hud_reads_every_layout_and_visual_value_from_drawn_values() {
        let probe = tessera_ui_test_support::test_support::DRAWN_PROBE;
        let root = support::track(load(HUD_URL, &probe)).unwrap_or_else(|| panic!("{HUD_URL} does not load"));

        let style = card_style_json(&probe);
        let keys: serde_json::Map<String, serde_json::Value> =
            serde_json::from_str(&style).expect("the probe card style is a JSON object");
        assert!(!keys.is_empty(), "the probe card style names no property");
        for (property, value) in &keys {
            let shown = root.text("card", property);
            match value {
                serde_json::Value::Number(number) => assert_eq!(
                    shown
                        .parse::<f64>()
                        .unwrap_or_else(|_| panic!("card.{property} is not a number")),
                    number.as_f64().unwrap_or_default(),
                    "card.{property}"
                ),
                serde_json::Value::String(colour) => {
                    assert_eq!(shown, as_qt_reads(colour), "card.{property}");
                }
                other => panic!("the probe card style holds {other} for {property}"),
            }
        }

        assert_eq!(
            root.number("card", "room"),
            f64::from((probe.hud.shadow_blur + probe.hud.shadow_offset_y).max(probe.hud.badge_room()))
        );
        assert_eq!(
            font(root, "message"),
            (
                f64::from(probe.hud.title_font_size),
                u32::from(probe.hud.title_font_weight.css())
            )
        );
        assert_eq!(
            font(root, "detail"),
            (
                f64::from(probe.hud.detail_font_size),
                u32::from(probe.hud.detail_font_weight.css())
            )
        );
    }

    /// The timeline of the core is the only clock of the card: the window changes neither its
    /// opacity nor its size.
    fn the_window_moves_no_card_by_itself() {
        let root = load_hud();
        assert!(root.set_text("card", "opacity", "0.5"));
        assert!(root.set_text("card", "scale", "0.5"));
        assert!(root.invoke_text("present", &content_json("Tall", "", "Tall", ""), 5000));
        support::settle();
        support::settle();
        assert_eq!(root.number("card", "opacity"), 0.5);
        assert_eq!(root.number("card", "scale"), 0.5);
    }

    /// With less motion the first frame of the card is the last one: whole, at its own size.
    /// Without it the card starts as the core's timeline does.
    fn the_card_appears_at_once_when_the_system_asks_for_less_motion() {
        let drawn = DrawnValues::DEFAULT;
        let hud = HudGuard::detached(
            std::time::Duration::from_secs(5),
            std::sync::Arc::new(Localizer::with_locale("en")),
            drawn,
        );
        hud.place_within(Rect::new(0, 0, 1280, 800).expect("a work area"));
        let show = || hud.show(&Hud::tree(&HudNotice::told(Level::Info, "Tall")));
        show();
        let root = support::track(hud.window_root()).expect("the HUD window is loaded");
        let first_frame = |less: bool| {
            assert!(root.set_text("hud", "lessMotion", &less.to_string()));
            show();
            (root.number("card", "opacity"), root.number("card", "scale"))
        };
        assert_eq!(
            first_frame(false),
            (0.0, f64::from(drawn.hud.fade_in_scale_percent) / 100.0)
        );
        assert_eq!(first_frame(true), (1.0, 1.0));
        hud.destroy();
    }

    /// The contrast hint of Qt gives the next card a solid ground and an outline; the card after it
    /// is the one of before. A black colour scheme asks for nothing.
    fn a_card_opens_with_the_contrast_that_is_asked_for() {
        let _pinned = PinnedScheme::new(true);
        let hud = HudGuard::detached(
            std::time::Duration::from_secs(5),
            std::sync::Arc::new(Localizer::with_locale("en")),
            DrawnValues::DEFAULT,
        );
        hud.place_within(Rect::new(0, 0, 1280, 800).expect("a work area"));
        let show = || hud.show(&Hud::tree(&HudNotice::told(Level::Info, "Tall")));
        show();
        let root = support::track(hud.window_root()).expect("the HUD window is loaded");
        let card = || {
            show();
            (
                root.text("card", "color"),
                root.number("card", "border.width"),
                root.text("card", "border.color"),
                root.number("card", "width"),
            )
        };
        let normal = card();
        assert_eq!(normal.1, 0.0, "no request, no outline");

        assert!(root.set_text("hud", "moreContrast", "true"));
        let strong = card();
        assert_eq!(strong, ("#1c1c1f".to_owned(), 1.0, "#ffffff".to_owned(), normal.3));
        assert!(root.set_text("hud", "moreContrast", "false"));
        assert_eq!(card(), normal, "the hint ended");

        shim::set_window_background((0, 0, 0));
        shim::set_window_text((255, 255, 255));
        support::settle();
        assert_eq!(card(), normal, "white on black is a choice of colours, not a request");
        hud.destroy();
    }

    /// The card's own border is the core's `border_width`, 0 by default and the declared width
    /// when the core declares another: the QML holds no width of its own.
    fn the_card_border_takes_its_width_from_hud_card() {
        let root = load_hud();
        assert_eq!(root.number("card", "border.width"), 0.0);
        let mut drawn = DrawnValues::DEFAULT;
        drawn.hud.border_width = 3;
        let root = support::track(load(HUD_URL, &drawn)).unwrap_or_else(|| panic!("{HUD_URL} does not load"));
        assert_eq!(root.number("card", "borderWidth"), 3.0);
        assert_eq!(root.number("card", "border.width"), 3.0);
    }

    /// Whether the HUD stays above other windows is the core's stacking of its surface, set on
    /// the window as a property (`x11/hud.rs` reads the window manager's side of it).
    fn the_window_stays_above_as_the_core_stacks_the_hud() {
        let root = load_hud();
        assert_eq!(
            tessera_ui::toolkit::id::Surface::Hud.stacking(),
            tessera_ui::stacking::Stacking::Above
        );
        assert_eq!(root.text("hud", "above"), "true");
    }

    fn the_window_is_a_tool_window() {
        assert_eq!(load_hud().is_tool_window(), Some(true));
    }

    fn the_card_is_as_wide_as_what_it_holds() {
        let root = present_layout("Main on left", "Primary (DP-2)");
        let (left, right) = (
            f64::from(DrawnValues::DEFAULT.hud.padding_left),
            f64::from(DrawnValues::DEFAULT.hud.padding_right),
        );
        let gap = f64::from(DrawnValues::DEFAULT.hud.spacing);
        let thumbnail = root.number("thumbnail", "width");
        let lines = root.number("lines", "width");
        assert_eq!(
            root.number("card", "width"),
            left + thumbnail + gap + lines + right
        );
        let short = root.number("card", "width");
        assert!(root.invoke_text("present", &content_json("Main on left with a much longer name", "Work · 5 windows", "", &layout_frames_json(&DrawnValues::DEFAULT, LayoutId::Tall)), 5000));
        support::settle();
        assert!(
            root.number("card", "width") > short,
            "the card kept its width"
        );

        // A notice without a layout: the same card, no thumbnail and no gap.
        assert!(root.invoke_text("present", &content_json("Bye", "", "", ""), 5000));
        support::settle();
        assert_eq!(
            root.number("card", "width"),
            left + root.number("lines", "width") + right
        );
        // The window leaves the same room for the shadow and the badge on every side, in whole pixels.
        let room = root.number("card", "room");
        assert!(room > 0.0);
        assert_eq!(
            root.number("hud", "width"),
            (root.number("card", "width") + 2.0 * room).ceil()
        );
    }

    /// The core says how wide a line may be: a long announcement wraps there, and the card
    /// never grows past the area it was fitted to.
    fn a_long_announcement_wraps_at_the_text_room_the_core_gives() {
        let root = load_hud();
        let area = work_area();
        let room = fit_card(&DrawnValues::DEFAULT.hud, area, false, None).text_room;
        let content = CardContent {
            title: "word ".repeat(20),
            ..CardContent::default()
        };
        show_card(root, &content, &DrawnValues::DEFAULT, TextDirection::Ltr, Some(area), 5000);
        support::settle();
        assert!(
            root.number("message", "lineCount") > 1.0,
            "the line did not wrap: room {room}, content {}, width {}, card {}",
            root.number("message", "contentWidth"),
            root.number("message", "width"),
            root.number("card", "width")
        );
        assert!(
            root.number("message", "contentWidth") <= f64::from(room),
            "a line is wider than the room {room} the core gave"
        );
        assert!(root.number("card", "width") <= f64::from(area.width()));
    }

    /// The card is the rectangle the core fits around the text it measured, and the window is
    /// placed so the card sits there, its room around it.
    fn the_card_sits_at_the_rect_the_core_fits() {
        let root = load_hud();
        let area = Rect::new(100, 50, 400, 300).expect("a work area");
        let content = CardContent {
            title: "Main on left".to_owned(),
            detail: "Work · 5 windows".to_owned(),
            summary: String::new(),
            frames: layout_frames_json(&DrawnValues::DEFAULT, LayoutId::Tall),
            ..CardContent::default()
        };
        show_card(root, &content, &DrawnValues::DEFAULT, TextDirection::Ltr, Some(area), 5000);
        support::settle();
        let card = fit_card(&DrawnValues::DEFAULT.hud, area, true, Some(measured_text(root)))
            .card
            .expect("the card fits the area");
        assert_eq!(root.number("card", "width"), f64::from(card.width()));
        assert_eq!(root.number("card", "height"), f64::from(card.height()));
        let room = root.number("card", "room");
        assert_eq!(root.number("hud", "placeLeft"), f64::from(card.x()) - room);
        assert_eq!(root.number("hud", "placeTop"), f64::from(card.y()) - room);
    }

    /// The card of a failure: the sign stands in the middle of the first line, before its first
    /// word. The next card, news that is good, has no sign.
    fn a_failure_shows_a_sign_before_its_first_word() {
        let card = DrawnValues::DEFAULT.hud;
        let hud = HudGuard::detached(
            std::time::Duration::from_secs(5),
            std::sync::Arc::new(Localizer::with_locale("en")),
            DrawnValues::DEFAULT,
        );
        hud.place_within(work_area());
        let show = |text: &str, level| {
            hud.show(&Hud::tree(&HudNotice::told(level, text.to_owned())));
            support::settle();
        };
        show("Tall", Level::Info);
        let root = support::track(hud.window_root()).expect("the HUD window is loaded");
        // The first frame of a card without motion is whole, so its colours are its own.
        assert!(root.set_text("hud", "lessMotion", "true"));

        show(&"word ".repeat(20), Level::Failure);
        assert!(root.number("message", "lineCount") > 1.0, "the title wraps");
        let line = root.number("message", "firstLineHeight");
        assert!(line > 0.0, "the first line has a height");
        assert_eq!(root.number("card", "signTop"), card.sign_top(line));
        assert!((root.number("sign", "y") - card.sign_top(line)).abs() <= 0.5);
        let room = f64::from(card.sign + card.sign_gap);
        assert!(root.number("message", "firstLineEnd") > room, "the first line holds a word");
        assert!(root.number("message", "firstLineEnd") <= root.number("message", "width"));
        // The sign is the approved artwork in its own red, not the ink of the card.
        let art = tessera_ui::preview::artwork::Artwork::Status("hud-error")
            .frame(true, None, None, tessera_ui::preview::artwork::Playback::Still)
            .and_then(|frame| frame.raster(card.sign, card.sign))
            .expect("the approved sign");
        let red = art
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|pixel| pixel[3] == 255)
            .max_by_key(|pixel| pixel[0])
            .expect("the sign has opaque pixels");
        assert!(
            support::until(|| {
                root.items_painting("sign-raster", [red[0], red[1], red[2]]) == Some(1)
            }),
            "the sign is drawn in {red:?}"
        );
        if let Some(dir) = support::fixtures::kept_screenshot_dir() {
            let path = dir.join("hud-qt-failure.png");
            assert!(root.grab_png(&path), "the card renders to {path:?}");
        }

        show("Tall", Level::Info);
        assert_eq!(root.text("sign", "visible"), "false");
        hud.destroy();
    }

    /// The composition root names the area before every show: a card handed no area is not
    /// shown, with no size or place of its own, and a card still up is taken away.
    fn a_card_handed_no_area_is_not_shown() {
        let root = load_hud();
        let content = CardContent {
            title: "Main on left".to_owned(),
            ..CardContent::default()
        };
        show_card(root, &content, &DrawnValues::DEFAULT, TextDirection::Ltr, None, 5000);
        support::settle();
        assert_eq!(root.text("hud", "visible"), "false", "a fresh HUD");

        show_card(root, &content, &DrawnValues::DEFAULT, TextDirection::Ltr, Some(work_area()), 5000);
        support::settle();
        assert_eq!(root.text("hud", "visible"), "true", "the probe: an area shows it");
        show_card(root, &content, &DrawnValues::DEFAULT, TextDirection::Ltr, None, 5000);
        support::settle();
        assert_eq!(root.text("hud", "visible"), "false", "a card still up");
    }

    /// Qt reports its screens as rectangles; which one the card appears on is the core's call.
    fn the_window_reports_the_screens_it_knows() {
        let screens: serde_json::Value =
            serde_json::from_str(&load_hud().text("hud", "screenRects")).expect("JSON rects");
        let first = screens.get(0).expect("the platform has a screen");
        assert!(first["w"].as_u64().unwrap_or(0) > 0 && first["h"].as_u64().unwrap_or(0) > 0);
    }

    fn the_plain_window_carries_no_layer_shell_surface() {
        assert!(!load_hud().has_layer_shell());
    }

    fn the_layer_window_loads_and_carries_the_overlay_surface() {
        if !support::module_installed("org/kde/layershell") {
            support::skip_test(
                "the_layer_window_loads_and_carries_the_overlay_surface",
                "the QML module org/kde/layershell (layer-shell-qt) is not installed",
            );
            return;
        }
        let root = support::track(load(HUD_LAYER_URL, &DrawnValues::DEFAULT)).unwrap_or_else(|| panic!("{HUD_LAYER_URL} does not load"));
        assert!(
            root.has_layer_shell(),
            "no LayerShellQt::Window is attached"
        );
        assert!(root.invoke_text("present", &content_json("Layer", "", "", ""), 5000));
        support::settle();
        assert_eq!(root.text("message", "text"), "Layer");
    }

    /// The HUD's preview is a node the factory realizes with the miniature the core declared:
    /// the lib draws its tiles from that, not from a layout table of its own.
    fn the_hud_preview_keeps_the_miniature_of_the_core() {
        let localizer = Localizer::with_locale("en");
        let tree = hud(&HudNotice::layout_card(LayoutId::Tall, Some("DP-1"), Some(3), &localizer));
        let mut realizer = Realizer::new(QtFactory::new(Rc::new(|_| {})));
        realizer
            .realize(&tree, &DrawnValues::DEFAULT, &localizer, Placement::Containers)
            .expect("the HUD realizes with container placement");
        let inventory = realizer.factory().inventory();
        let preview = inventory
            .values()
            .find(|record| record.kind == NodeKind::Preview)
            .expect("a layout card has a preview");
        assert!(preview.miniature.is_some(), "the preview keeps the core's miniature");
    }

    fn the_hud_paints_the_neutral_layout_artwork() {
        use tessera_ui::preview::artwork::{PictureContext, Playback};
        use tessera_ui::toolkit::factory::{Position, ResolvedNode};
        let localizer = Localizer::with_locale("en");
        let tree = hud(&HudNotice::layout_card(LayoutId::Tall, None, None, &localizer));
        let content = card_content(&tree, &localizer, &DrawnValues::DEFAULT);
        let root = load_hud();
        assert!(root.invoke_text("present", &content.json(), 5000));
        let image = "thumbnail-artwork";
        assert!(root.set_text(image, "reducedMotion", "true"));
        assert!(support::until(|| root.text_of(image, "ready").as_deref() == Some("true") && root.text_of(image, "wakePending").as_deref() == Some("false")));
        let width = DrawnValues::DEFAULT.hud.thumbnail_width;
        let height = DrawnValues::DEFAULT.hud.thumbnail_height();
        let node = tree.nodes().find(|node| node.miniature.is_some()).unwrap();
        let resolved = ResolvedNode::of(node, None, 0, Position::Frame(tessera_ui::toolkit::layout::Rect { x: 0, y: 0, width, height }), &localizer, Rc::new(DrawnValues::DEFAULT));
        let expected = resolved.picture_artwork(PictureContext { dark: true, high_contrast: false, size: (f64::from(width), f64::from(height)), playback: Playback::Still }).unwrap().raster(width, height).unwrap();
        for (x, y) in [(0.25, 0.25), (0.5, 0.25), (0.75, 0.25), (0.25, 0.75), (0.5, 0.75), (0.75, 0.75)] {
            let px = (x * f64::from(width)) as usize;
            let py = (y * f64::from(height)) as usize;
            let rgba = &expected.rgba[(py * expected.width + px) * 4..][..4];
            let alpha = u16::from(rgba[3]);
            let want = [rgba[3], (u16::from(rgba[0]) * alpha / 255) as u8, (u16::from(rgba[1]) * alpha / 255) as u8, (u16::from(rgba[2]) * alpha / 255) as u8];
            let got = root.item_pixel(image, px as f64, py as f64).expect("HUD artwork paints");
            assert!((0..4).all(|i| got[i].abs_diff(want[i]) <= 12), "({px}, {py}): {got:?} != {want:?}");
        }
    }

    /// The card's lines are the text of the nodes drawn in the two HUD styles, the summary is the
    /// root's, and the thumbnail draws the pieces of the core's miniature: the lib decides none.
    fn the_card_shows_the_lines_the_core_declared() {
        let localizer = Localizer::with_locale("en");
        let tree = hud(&HudNotice::layout_card(LayoutId::Tall, Some("DP-1"), Some(3), &localizer));
        let content = card_content(&tree, &localizer, &DrawnValues::DEFAULT);
        assert_eq!(content.title, "Main on left");
        assert!(content.detail.contains('3'), "{:?}", content.detail);
        assert!(content.summary.contains("Main on left"), "{:?}", content.summary);
        let miniature = tree
            .nodes()
            .find_map(|node| node.miniature.as_ref())
            .expect("a layout card has a miniature");
        assert_eq!(content.frames, miniature_frames_json(&DrawnValues::DEFAULT, miniature));
        assert_eq!(content.frames.matches(r#""w":"#).count(), 4, "{}", content.frames);
    }

    /// The floating layout's windows are the miniature's floating pieces: every frame is dashed
    /// and none is a main pane.
    fn a_floating_card_draws_every_window_dashed() {
        let localizer = Localizer::with_locale("en");
        let tree = hud(&HudNotice::layout_card(LayoutId::Floating, None, Some(3), &localizer));
        let miniature = tree
            .nodes()
            .find_map(|node| node.miniature.as_ref())
            .expect("a layout card has a miniature");
        assert_eq!(
            miniature.floating.len(),
            DrawnValues::DEFAULT.thumbnail.floating_max,
            "the thumbnail draws the configured number of floating windows"
        );
        let frames = card_content(&tree, &localizer, &DrawnValues::DEFAULT).frames;
        assert_eq!(frames, miniature_frames_json(&DrawnValues::DEFAULT, miniature));
        assert_eq!(
            frames.matches(r#""float":true"#).count(),
            DrawnValues::DEFAULT.thumbnail.floating_max,
            "{frames}"
        );
        assert!(!frames.contains(r#""main":true"#), "{frames}");
    }

    /// A notice without a layout is one line: no second line, no thumbnail.
    fn a_plain_notice_is_a_title_alone() {
        let localizer = Localizer::with_locale("en");
        let tree = hud(&HudNotice::new(HudMessage::ScopeChanged("Work"), &localizer));
        let content = card_content(&tree, &localizer, &DrawnValues::DEFAULT);
        assert!(!content.title.is_empty());
        assert_eq!(content.summary, content.title);
        assert_eq!(content.detail, "");
        assert_eq!(content.frames, "");
    }

    /// The tree holds `TextRef`s: a language switch resolves the same tree again.
    fn the_same_tree_is_worded_by_the_localizer_it_is_given() {
        let en = Localizer::with_locale("en");
        let tree = hud(&HudNotice::layout_card(LayoutId::Tall, None, None, &en));
        assert_eq!(card_content(&tree, &en, &DrawnValues::DEFAULT).title, "Main on left");
        let de = Localizer::with_locale("de");
        assert_eq!(card_content(&tree, &de, &DrawnValues::DEFAULT).title, "Hauptbereich links");
    }

    /// The peer shows the HUD of the tree it is handed: the line the card shows is that tree's
    /// title, and the tiles it draws are the miniature of that tree's thumbnail. A notice that
    /// names no layout draws no tiles, so the content follows the tree and never a path of its
    /// own.
    fn the_peer_realizes_the_tree_it_is_handed() {
        let localizer = Localizer::with_locale("en");
        let factory = QtFactory::new(Rc::new(|_| {}));
        let mut realizer = Realizer::new(factory.clone());

        // A layout card: its title is the line and its thumbnail is the tiles.
        let card = hud(&HudNotice::layout_card(LayoutId::Tall, Some("DP-1"), Some(3), &localizer));
        realizer
            .realize(&card, &DrawnValues::DEFAULT, &localizer, Placement::Containers)
            .expect("the HUD realizes with container placement");
        let peer = factory.peer(&card.root().id).expect("the HUD has a peer");
        peer.show(&card);
        let record = factory
            .record(&card.root().id)
            .expect("the HUD keeps a record");
        assert_eq!(
            record.text.as_deref(),
            Some("Main on left"),
            "the card shows the title of the tree it was handed"
        );
        assert!(
            record.miniature.is_some(),
            "the card draws the miniature of the tree it was handed"
        );
        assert!(record.open, "the HUD is shown");

        // A notice with no layout has no thumbnail: the card draws no tiles.
        let plain = hud(&HudNotice::new(HudMessage::ScopeChanged("Work"), &localizer));
        realizer
            .realize(&plain, &DrawnValues::DEFAULT, &localizer, Placement::Containers)
            .expect("the HUD realizes with container placement");
        let peer = factory.peer(&plain.root().id).expect("the HUD has a peer");
        peer.show(&plain);
        let record = factory
            .record(&plain.root().id)
            .expect("the HUD keeps a record");
        assert!(
            record.miniature.is_none(),
            "a notice that names no layout draws no tiles"
        );
        assert!(record.open, "the HUD is shown");
    }

    /// A label longer than a narrow card wraps onto a second line; it is never elided.
    fn a_long_button_label_wraps_on_a_narrow_card() {
        let hud = HudGuard::detached(
            std::time::Duration::from_secs(5),
            std::sync::Arc::new(Localizer::with_locale("en")),
            DrawnValues::DEFAULT,
        );
        hud.place_within(Rect::new(0, 0, 320, 900).expect("a work area"));
        let en = Localizer::with_locale("en");
        let long = "Use this layout and swap the two windows that did not fit side by side";
        let card = HudNotice::told(Level::Info, "Swap offer").with_actions(
            NoticeAction {
                label: TextRef::verbatim(long),
                action: TrayAction::OpenPreferences,
            },
            None,
            &en,
        );
        hud.show(&Hud::tree(&card));
        support::settle();
        let root = support::track(hud.window_root()).expect("the HUD window is loaded");
        assert_eq!(
            root.text_of("hudButton0Label", "truncated").as_deref(),
            Some("false")
        );
        assert!(
            root.number("hudButton0", "height") >= root.number("hudButton0Label", "contentHeight"),
            "the button holds both lines"
        );
    }

    /// The card stacks its lines the gap the core names apart: between the two lines, above the
    /// buttons and between them. A card without buttons leaves no gap where they would stand.
    fn the_card_stacks_its_lines_the_gap_the_core_names_apart() {
        let gap = f64::from(DrawnValues::DEFAULT.hud.line_gap);
        let button = |label: &str, action: TrayAction| NoticeAction {
            label: TextRef::verbatim(label),
            action,
        };
        let hud = HudGuard::detached(
            std::time::Duration::from_secs(5),
            std::sync::Arc::new(Localizer::with_locale("en")),
            DrawnValues::DEFAULT,
        );
        hud.place_within(work_area());
        let en = Localizer::with_locale("en");
        let card = HudNotice::layout_card(LayoutId::Tall, Some("Work"), Some(3), &en).with_actions(
            button("Settings", TrayAction::OpenPreferences),
            Some(button("Welcome", TrayAction::OpenWelcome)),
            &en,
        );
        hud.show(&Hud::tree(&card));
        support::settle();
        let root = support::track(hud.window_root()).expect("the HUD window is loaded");
        let below = |upper: &str, lower: &str| {
            root.number(lower, "y") - (root.number(upper, "y") + root.number(upper, "height"))
        };
        for (upper, lower, what) in [
            ("message", "detail", "the second line"),
            ("detail", "actions", "the buttons"),
            ("hudButton0", "hudButton1", "the second button"),
        ] {
            let stood = below(upper, lower);
            assert!(
                (stood - gap).abs() < 0.5,
                "{what} stands {stood} under {upper}, the core names {gap}"
            );
        }
        // No button: the card leaves no gap where the buttons would stand, on the same window.
        hud.show(&Hud::tree(&HudNotice::layout_card(
            LayoutId::Tall,
            Some("Work"),
            Some(3),
            &en,
        )));
        support::settle();
        assert_eq!(root.text("actions", "visible"), "false", "no button, no stack");
        let stacked = root.number("lines", "height");
        let without_button =
            root.number("message", "height") + root.number("detail", "height") + gap;
        assert!(
            (stacked - without_button).abs() < 0.5,
            "the card stacks {stacked} without a button where the lines and one gap make {without_button}"
        );
        hud.destroy();
    }
    fn comparison_worker_stops_when_the_hud_is_dropped() {
        use tessera_ui::hud::HudPictureSource;
        let workers = || std::fs::read_dir("/proc/self/task").unwrap().filter_map(|entry| {
            std::fs::read_to_string(entry.ok()?.path().join("comm")).ok()
        }).filter(|name| name.trim() == "tessera-qt-pict").count();
        let baseline = workers();
        let mut notice = HudNotice::told(Level::Info, "Swap offer");
        notice.comparison = Some((HudPictureSource::BuiltIn(LayoutId::Tall), HudPictureSource::BuiltIn(LayoutId::Grid)));
        let hud = QtHud::detached(std::time::Duration::from_secs(15), std::sync::Arc::new(Localizer::with_locale("en")), DrawnValues::DEFAULT);
        hud.place_within(Rect::new(0, 0, 1120, 900).unwrap());
        hud.show(&Hud::tree(&notice));
        let _window = support::track(shim::top_window("hud")).expect("visible HUD");
        assert!(support::until(|| workers() == baseline + 1));
        drop(hud);
        assert!(support::until(|| workers() == baseline), "the comparison worker survived HUD shutdown");
    }

    fn destroyed_hud_window_is_not_used_by_its_driver() {
        use tessera_ui::hud::{HudPlacement, HudWindowLayer};
        let hud = QtHud::detached(std::time::Duration::from_secs(15), std::sync::Arc::new(Localizer::with_locale("en")), DrawnValues::DEFAULT);
        hud.place_within(work_area());
        hud.show(&Hud::tree(&HudNotice::told(Level::Info, "Window")));
        let root = hud.window_root().expect("HUD window");
        assert!(root.invoke("deleteLater"));
        shim::flush_deferred_deletes();
        hud.driver().with_layer_mut(|layer| layer.set_presentation(1.0, 1.0));
        assert!(matches!(hud.placement(), HudPlacement::Unsupported));
        hud.destroy();
    }
}
