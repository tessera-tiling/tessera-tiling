// SPDX-License-Identifier: GPL-3.0-or-later
//! The Qt provider repeats no value the core decides. The reference trees and the
//! control/rule-editor tree are realized through the Qt factory, every node the factory hands to
//! QML is drawn by the settings page's own cell (`tests/qml/ProviderValues.qml`), and what the
//! live cells hold and draw is compared by the shared harness with the core's own decision
//! functions. The shared behavior suites read the live Qt peers the same way: the accent the
//! layout previews paint after a platform accent change, and the HUD window. Qt wants the process's main
//! thread, so this is a plain `main`, like the other Qt binaries; a host that cannot run it
//! prints `UNRUN <prerequisite>`.

#[cfg(all(target_os = "linux", tessera_qt_available))]
#[path = "support/mod.rs"]
// The binary uses a few of the window fixtures of the shared support, not all of them.
#[allow(dead_code, unused_imports)]
mod support;

#[cfg(all(target_os = "linux", tessera_qt_available))]
mod values {
    use crate::support;
    use crate::support::fixtures::{OpenWindow, Probe, QmlProbe, Shortcut};
    use tessera_core::geometry::Rect;
    use tessera_i18n::Localizer;
    use tessera_ui::HudSurface;
    use tessera_ui::color_scheme::SchemeChoice;
    use tessera_ui::hud::{HUD_TIMEOUT, Hud, HudNotice};
    use tessera_ui::preferences::OpenWindows;
    use tessera_ui::preferences::PreferencesChange;
    use tessera_ui::preferences::chord::{ChordKey, ChordMods, NamedKey};
    use tessera_ui::preferences::navigation::preferences_page_action;
    use tessera_ui::preferences::pages::dialogs::DialogRequest;
    use tessera_ui::preferences::pages::shell::nav_item_id;
    use tessera_ui::preferences::window_controller::WindowInput;
    use tessera_ui::toolkit::component::{Level, Symbol, Tree};
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::id::NodeId;
    use tessera_ui::toolkit::names::Color;
    use tessera_ui::toolkit::realize::{Placement, Realizer};
    use tessera_ui::toolkit::reference::reference_trees;
    use tessera_ui::view_model::UiModel;
    use tessera_ui::{ActionBus, PreferencesHost, SectionId};
    use tessera_ui_qt::QtRuntime;
    use tessera_ui_qt::hud::{QtHud, QtHudLayer};
    use tessera_ui_qt::peers::factory::QtFactory;
    use tessera_ui_qt::peers::json::node_json;
    use tessera_ui_qt::platform::{bridge, shim};
    use tessera_ui_qt::profile::{QtProfile, QtRole};
    use tessera_ui_test_support::adapters::FakeSystemAppearance;
    use tessera_ui_test_support::conformance::{
        AccessibleFacts, DrawnBadge, NativeKeyboard, NativeRecorder, ProvidedNode, RealizedAccent,
        RealizedCycleRow, RealizedHud, RealizedOffer, ReasonRow, ReasonStep, RecorderOutcome,
        ShownReason, assert_accent_refresh_conforms, assert_cycle_rows_conform,
        assert_disabled_reason_conforms, assert_hud_conforms, assert_hud_plays_timeline,
        assert_keyboard_conforms, assert_provider_repeats_no_core_value,
        assert_recorder_follows_core, assert_swap_offer_conforms, contributed_page_tree,
        control_and_rule_form_tree, layout_suggestion_page_tree,
    };
    fn matches_pixel(
        root: shim::Root,
        image: &str,
        expected: &tessera_ui::thumbnail::Thumbnail,
        x: usize,
        y: usize,
    ) -> bool {
        let Some(actual) = root.item_pixel(image, x as f64, y as f64) else {
            return false;
        };
        let Some(pixel) = expected
            .rgba
            .get((y * expected.width + x) * 4..(y * expected.width + x) * 4 + 4)
        else {
            return false;
        };
        let alpha = u16::from(pixel[3]);
        let wanted = [
            pixel[3],
            (u16::from(pixel[0]) * alpha / 255) as u8,
            (u16::from(pixel[1]) * alpha / 255) as u8,
            (u16::from(pixel[2]) * alpha / 255) as u8,
        ];
        (0..4).all(|i| actual[i].abs_diff(wanted[i]) <= 12)
    }

    fn stable_interior(
        image: &tessera_ui::thumbnail::Thumbnail,
        bounds: (usize, usize, usize, usize),
        target: (usize, usize),
    ) -> Option<(usize, usize)> {
        let (left, top, right, bottom) = bounds;
        let pixel = |x: usize, y: usize| &image.rgba[(y * image.width + x) * 4..][..4];
        (top.max(1)..bottom.min(image.height.saturating_sub(1)))
            .flat_map(|y| {
                (left.max(1)..right.min(image.width.saturating_sub(1))).map(move |x| (x, y))
            })
            .filter(|&(x, y)| {
                let center = pixel(x, y);
                center[3] > 240
                    && (y - 1..=y + 1).all(|yy| {
                        (x - 1..=x + 1)
                            .all(|xx| (0..4).all(|i| pixel(xx, yy)[i].abs_diff(center[i]) <= 8))
                    })
            })
            .min_by_key(|&(x, y)| x.abs_diff(target.0).pow(2) + y.abs_diff(target.1).pow(2))
    }

    fn hud_main_point(
        width: f64,
        height: f64,
        drawn: &DrawnValues,
        image: &tessera_ui::thumbnail::Thumbnail,
    ) -> (usize, usize) {
        let (main, _) = tessera_ui::preview::tiles::hud_tiles(tessera_core::layout::LayoutId::Tall)
            .into_iter()
            .find(|(_, main)| *main)
            .expect("main pane");
        let area = drawn.preview.area;
        let x = |value: f64| (value / f64::from(area.width()) * width) as usize;
        let y = |value: f64| (value / f64::from(area.height()) * height) as usize;
        stable_interior(
            image,
            (
                x(main.x),
                y(main.y),
                x(main.x + main.width),
                y(main.y + main.height),
            ),
            (x(main.x + main.width * 0.5), y(main.y + main.height * 0.5)),
        )
        .expect("uniform main pane")
    }

    fn hud_frame(drawn: &DrawnValues, width: f64, height: f64) -> tessera_ui::thumbnail::Thumbnail {
        tessera_ui::preview::artwork::Artwork::Layout(
            tessera_core::layout::LayoutId::Tall,
            drawn.hud.thumbnail_width,
        )
        .frame(
            true,
            Some(&drawn.dark.preview),
            None,
            tessera_ui::preview::artwork::Playback::Still,
        )
        .expect("HUD artwork")
        .raster(width.round() as u32, height.round() as u32)
        .expect("HUD raster")
    }

    struct QtArtwork {
        open: OpenWindow,
        factory: QtFactory,
        peer: Option<tessera_ui_qt::peers::QtPeer>,
        case: Option<tessera_ui_test_support::conformance::ArtworkCase>,
    }

    impl tessera_ui_test_support::conformance::RealizedStillArtwork for QtArtwork {
        fn show(&mut self, case: &tessera_ui_test_support::conformance::ArtworkCase) {
            use tessera_ui::toolkit::component::{NodeKind, TreeNode};
            use tessera_ui::toolkit::factory::ToolkitFactory;
            use tessera_ui::toolkit::peers::Peer;
            let node = TreeNode::new(case.node.id.clone(), NodeKind::Diagram)
                .with_diagram(case.node.diagram.clone().expect("diagram case"))
                .with_decorative(case.node.decorative);
            if self.peer.is_none() {
                self.peer = Some(self.factory.diagram(&case.node));
            }
            self.peer.as_mut().unwrap().update(&case.node);
            let json = node_json(&self.factory, &node).expect("realized diagram JSON");
            assert!(
                self.open
                    .root
                    .set_text("artwork-probe", "dark", &case.dark.to_string())
            );
            assert!(
                self.open
                    .root
                    .set_text("artwork-probe", "dataJson", &json.to_string())
            );
            support::settle();
            assert!(
                self.open
                    .root
                    .set_text(&case.node.id.to_string(), "lessMotion", "true")
            );
            support::settle();
            let image = format!("{}-artwork", case.node.id);
            let (width, height) = (case.size.0 * case.scale, case.size.1 * case.scale);
            let expected = tessera_ui::preview::artwork::PictureSource::of(&case.node)
                .artwork(tessera_ui::preview::artwork::PictureContext {
                    dark: case.dark,
                    high_contrast: false,
                    size: (f64::from(case.size.0), f64::from(case.size.1)),
                    playback: tessera_ui::preview::artwork::Playback::Still,
                })
                .unwrap()
                .raster(width, height)
                .unwrap();
            assert!(support::until(|| {
                if self.open.root.text_of(&image, "ready").as_deref() != Some("true") {
                    return false;
                }
                self.open
                    .root
                    .item_rgba(&case.node.id.to_string(), width, height)
                    .is_some_and(|rgba| {
                        let actual = tessera_ui::thumbnail::Thumbnail {
                            width: width as usize,
                            height: height as usize,
                            rgba,
                        };
                        tessera_ui_test_support::conformance::compare_artwork_pixels(
                            &actual, &expected,
                        )
                        .is_ok()
                    })
            }));
            self.case = Some(case.clone());
        }

        fn capture(&mut self) -> tessera_ui::thumbnail::Thumbnail {
            let case = self.case.as_ref().unwrap();
            let (width, height) = (case.size.0 * case.scale, case.size.1 * case.scale);
            let rgba = self
                .open
                .root
                .item_rgba(&case.node.id.to_string(), width, height)
                .expect("Qt picture at display scale");
            tessera_ui::thumbnail::Thumbnail {
                width: width as usize,
                height: height as usize,
                rgba,
            }
        }

        fn decoration_exposed(&self) -> bool {
            let name = self.case.as_ref().unwrap().node.id.to_string();
            self.open
                .root
                .item_accessible_exposed(&name)
                .expect("Qt accessibility tree")
                || self.open.root.text_of(&name, "activeFocusOnTab").as_deref() == Some("true")
        }

        fn close(&mut self) {
            support::destroy_loaded_and_flush();
        }
    }

    struct QtPlaybackArtwork {
        open: OpenWindow,
        factory: QtFactory,
        peer: Option<tessera_ui_qt::peers::QtPeer>,
        case: Option<tessera_ui_test_support::conformance::ArtworkCase>,
        /// Length, loop and frame step of the animation the case asks for.
        timing: (u32, u32, u32),
    }

    // The next tests of this process draw with the wall clock, also after a failure here.
    impl Drop for QtPlaybackArtwork {
        fn drop(&mut self) {
            tessera_ui_qt::platform::picture_test_clock::release();
        }
    }

    impl tessera_ui_test_support::conformance::RealizedArtwork for QtPlaybackArtwork {
        fn show(&mut self, case: &tessera_ui_test_support::conformance::ArtworkCase) {
            use tessera_ui::toolkit::component::{NodeKind, TreeNode};
            use tessera_ui::toolkit::factory::ToolkitFactory;
            use tessera_ui::toolkit::peers::Peer;
            let diagram = case.node.diagram.is_some();
            let mut node = TreeNode::new(
                case.node.id.clone(),
                if diagram {
                    NodeKind::Diagram
                } else {
                    NodeKind::Preview
                },
            )
            .with_decorative(case.node.decorative);
            if let Some(geometry) = &case.node.diagram {
                node = node.with_diagram(geometry.clone());
            }
            if let Some(miniature) = &case.node.miniature {
                node = node.with_miniature(miniature.clone());
            }
            if self
                .case
                .as_ref()
                .is_none_or(|old| old.node.id != case.node.id)
            {
                self.peer = Some(if diagram {
                    self.factory.diagram(&case.node)
                } else {
                    self.factory.preview(&case.node)
                });
            }
            self.peer.as_mut().unwrap().update(&case.node);
            let json = node_json(&self.factory, &node).expect("realized picture JSON");
            let root = &self.open.root;
            assert!(root.set_text("artwork-probe", "dark", &case.dark.to_string()));
            assert!(
                root.set_text(
                    "artwork-probe",
                    "reduced",
                    &(case.motion != tessera_ui_test_support::conformance::ArtworkMotion::Normal)
                        .to_string()
                )
            );
            assert!(root.set_text("artwork-probe", "pictureWidth", &case.size.0.to_string()));
            assert!(root.set_text("artwork-probe", "pictureHeight", &case.size.1.to_string()));
            tessera_ui_qt::platform::picture_test_clock::set(0);
            assert!(root.set_text("artwork-probe", "dataJson", &json.to_string()));
            let playback =
                if case.motion == tessera_ui_test_support::conformance::ArtworkMotion::Normal {
                    tessera_ui::preview::artwork::Playback::At(0)
                } else {
                    tessera_ui::preview::artwork::Playback::Still
                };
            let (width, height) = (case.size.0 * case.scale, case.size.1 * case.scale);
            let frame = tessera_ui::preview::artwork::PictureSource::of(&case.node)
                .artwork(tessera_ui::preview::artwork::PictureContext {
                    dark: case.dark,
                    high_contrast: false,
                    size: (f64::from(case.size.0), f64::from(case.size.1)),
                    playback,
                })
                .unwrap();
            let expected = frame.raster(width, height).unwrap();
            self.timing = (frame.duration_ms, frame.loop_ms, frame.frame_ms);
            assert!(
                support::until(|| {
                    root.text_of("picture", "ready").as_deref() == Some("true")
                        && root
                            .item_rgba("picture", width, height)
                            .is_some_and(|rgba| {
                                let actual = tessera_ui::thumbnail::Thumbnail {
                                    width: width as usize,
                                    height: height as usize,
                                    rgba,
                                };
                                tessera_ui_test_support::conformance::compare_artwork_pixels(
                                    &actual, &expected,
                                )
                                .is_ok()
                            })
                }),
                "the displayed picture did not reach its initial frame"
            );
            self.case = Some(case.clone());
        }

        fn advance(&mut self, elapsed_ms: u32) {
            use tessera_ui::preview::artwork::Playback;
            use tessera_ui_qt::platform::picture_test_clock;
            let (duration, loop_ms, frame_ms) = self.timing;
            let still = self.case.as_ref().unwrap().motion
                != tessera_ui_test_support::conformance::ArtworkMotion::Normal;
            let wanted = Playback::scheduled(duration, loop_ms, frame_ms, elapsed_ms.into(), still);
            picture_test_clock::set(elapsed_ms.into());
            assert!(
                support::until(|| still || picture_test_clock::shown() == Some(wanted)),
                "{wanted:?} was not shown, but {:?}",
                picture_test_clock::shown()
            );
        }

        fn capture(&mut self) -> tessera_ui::thumbnail::Thumbnail {
            let case = self.case.as_ref().unwrap();
            eprintln!(
                "Qt artwork capture: dark={} scale={} motion={:?} fallback={} shown={:?}",
                case.dark,
                case.scale,
                case.motion,
                case.fallback,
                tessera_ui_qt::platform::picture_test_clock::shown()
            );
            let (width, height) = (case.size.0 * case.scale, case.size.1 * case.scale);
            let rgba = self
                .open
                .root
                .item_rgba("picture", width, height)
                .expect("displayed Qt picture");
            tessera_ui::thumbnail::Thumbnail {
                width: width as usize,
                height: height as usize,
                rgba,
            }
        }

        fn decoration_exposed(&self) -> bool {
            self.open
                .root
                .item_accessible_exposed("picture")
                .expect("Qt accessibility tree")
                || self
                    .open
                    .root
                    .text_of("picture", "activeFocusOnTab")
                    .as_deref()
                    == Some("true")
        }

        fn close(&mut self) {
            support::destroy_loaded_and_flush();
        }
    }

    support::qt_tests! {
        fn qt_artwork_animation_conforms() {
            let qml = QmlProbe::write_file("ArtworkPlayback.qml", r#"
import QtQuick
import QtQuick.Controls as QQC2
import app.tesseratiling.tessera
QQC2.ApplicationWindow {
    id: probe
    objectName: "artwork-probe"
    width: 180; height: 120; visible: true
    property bool dark: false
    property bool reduced: false
    property int pictureWidth: 72
    property int pictureHeight: 48
    property string dataJson: "null"
    readonly property var node: JSON.parse(dataJson)
    Item { objectName: "scale-probe" }
    ArtworkView {
        objectName: "picture"
        width: probe.pictureWidth; height: probe.pictureHeight
        pictureKey: probe.node?.diagram ? JSON.parse(probe.node.diagram).artwork : probe.node?.preview?.artwork ?? null
        dark: probe.dark
        reducedMotion: probe.reduced
        Accessible.ignored: true
    }
}"#);
            let open = OpenWindow::builder().locale("en").open_at(&qml.url);
            let mut surface = QtPlaybackArtwork { open, factory: QtFactory::new(std::rc::Rc::new(|_| {})), peer: None, case: None, timing: (0, 0, 0) };
            let scale = surface.open.root.item_scale("scale-probe");
            let expected: u32 = std::env::var("QT_SCALE_FACTOR").expect("QT_SCALE_FACTOR").parse().unwrap();
            assert_eq!(scale, f64::from(expected), "Qt window scale");
            tessera_ui_test_support::conformance::assert_artwork_conforms_at_scale(&mut surface, expected);
        }

        fn qt_compact_symbols_show_the_neutral_picture_in_every_appearance() {
            use tessera_ui::toolkit::component::{NodeKind, TreeNode};
            use tessera_ui::toolkit::factory::{Position, ResolvedNode};
            use tessera_ui::toolkit::id::Surface;
            let qml = QmlProbe::write_file("CompactSymbol.qml", r#"
import QtQuick
import QtQuick.Controls as QQC2
import app.tesseratiling.tessera
QQC2.ApplicationWindow {
    id: probe
    objectName: "symbol-probe"
    width: 180; height: 120; visible: true
    property bool contrast: false
    property string artJson: "null"
    Binding { target: StyleCatalog; property: "highContrast"; value: probe.contrast }
    SymbolIcon {
        objectName: "symbol"
        width: implicitWidth; height: implicitHeight
        art: JSON.parse(probe.artJson)
    }
}"#);
            let open = OpenWindow::builder().locale("en").open_at(&qml.url);
            let root = &open.root;
            let scale: u32 = std::env::var("QT_SCALE_FACTOR").expect("QT_SCALE_FACTOR").parse().unwrap();
            use tessera_ui::toolkit::app_glyph::AppGlyph;
            let symbols = [
                Symbol::Copy,
                Symbol::StatusUnknown,
                Symbol::StatusGranted,
                Symbol::StatusDenied,
                Symbol::StatusRevoked,
                Symbol::BenefitArrange,
                Symbol::BenefitNoRecording,
                Symbol::BenefitLocal,
                Symbol::BrandMark,
                Symbol::Permission,
                Symbol::Warning,
                Symbol::Disclosure,
                Symbol::Remove,
                Symbol::Monitor,
                Symbol::Plus,
                Symbol::Edit,
                Symbol::Target,
                Symbol::Grip,
                Symbol::Regex,
                Symbol::MoveEarlier,
                Symbol::MoveLater,
                Symbol::Search,
                Symbol::Clear,
                Symbol::Level(Level::Info),
                Symbol::Level(Level::Success),
                Symbol::Level(Level::Warning),
                Symbol::Level(Level::Failure),
                Symbol::Application(AppGlyph::Browser),
                Symbol::Application(AppGlyph::Terminal),
                Symbol::Application(AppGlyph::Editor),
                Symbol::Application(AppGlyph::Calculator),
                Symbol::Application(AppGlyph::Folder),
                Symbol::Application(AppGlyph::Music),
                Symbol::Application(AppGlyph::Window),
                Symbol::OwnApplication,
            ];
            let sections = SectionId::all().iter().copied().map(Symbol::Section);
            let mut approved = 0;
            for symbol in symbols.into_iter().chain(sections) {
                let tree = TreeNode::new(NodeId::root(Surface::Preferences), NodeKind::Button)
                    .with_symbol(symbol);
                let node = ResolvedNode::of(
                    &tree,
                    None,
                    0,
                    Position::Frame(tessera_ui::toolkit::layout::Rect { x: 0, y: 0, width: 16, height: 16 }),
                    &Localizer::with_locale("en"),
                    std::rc::Rc::new(DrawnValues::DEFAULT),
                );
                // The core draws no artwork for the rest: the system's glyph stays.
                let Some(art) = tessera_ui_qt::symbols::publish(&node) else {
                    continue;
                };
                approved += 1;
                assert!(root.set_text("symbol-probe", "artJson", &serde_json::to_string(&art).unwrap()));
                for (dark, contrast, rtl) in [
                    (false, false, false),
                    (true, false, false),
                    (false, true, false),
                    (true, true, false),
                    (false, false, true),
                ] {
                    root.set_right_to_left(rtl);
                    assert!(root.set_text("symbol-probe", "contrast", &contrast.to_string()));
                    assert!(root.set_text("symbol", "dark", &dark.to_string()));
                    let flags = format!(
                        "/{}/{}/{}/{}/{scale}/",
                        art.key,
                        u8::from(dark),
                        u8::from(contrast),
                        u8::from(rtl)
                    );
                    let shows_flags = || {
                        root.text_of("symbol-raster", "source").filter(|source| source.contains(&flags))
                    };
                    assert!(
                        support::until(|| shows_flags().is_some()),
                        "{symbol:?}: no url with {flags}"
                    );
                    let source = shows_flags().expect("symbol url");
                    let id = source.strip_prefix("image://tessera-symbol/").expect("symbol url");
                    let expected = tessera_ui_qt::symbols::raster(id).expect("neutral raster");
                    let (width, height) = (expected.width as u32, expected.height as u32);
                    let shown = std::cell::Cell::new(false);
                    assert!(
                        support::until(|| {
                            let grabbed = root.item_rgba("symbol-raster", width, height);
                            shown.set(grabbed.is_some());
                            grabbed.as_ref().is_some_and(|rgba| {
                                tessera_ui_test_support::conformance::compare_artwork_pixels(
                                    &tessera_ui::thumbnail::Thumbnail {
                                        width: expected.width,
                                        height: expected.height,
                                        rgba: rgba.clone(),
                                    },
                                    &expected,
                                )
                                .is_ok()
                            })
                        }),
                        "{symbol:?} dark={dark} contrast={contrast} at {width}x{height}: {}",
                        shown.get()
                    );
                    assert!(!root.item_accessible_exposed("symbol-raster").expect("accessibility"));
                }
            }
            root.set_right_to_left(false);
            assert!(approved >= 20, "only {approved} approved symbols");
            support::destroy_loaded_and_flush();
        }
        fn qt_artwork_still_conforms() {
            let qml = QmlProbe::write_file("Artwork.qml", r#"
import QtQuick
import QtQuick.Controls as QQC2
import app.tesseratiling.tessera
QQC2.ApplicationWindow {
    id: probe
    objectName: "artwork-probe"
    width: 180; height: 120; visible: true
    property bool dark: false
    property string dataJson: "null"
    Item { objectName: "scale-probe" }
    TreeNodeView { node: JSON.parse(probe.dataJson) }
}"#);
            let open = OpenWindow::builder().locale("en").open_at(&qml.url);
            let mut surface = QtArtwork { open, factory: QtFactory::new(std::rc::Rc::new(|_| {})), peer: None, case: None };
            let scale = surface.open.root.item_scale("scale-probe");
            let expected: u32 = std::env::var("QT_SCALE_FACTOR").expect("QT_SCALE_FACTOR").parse().unwrap();
            assert_eq!(scale, f64::from(expected), "Qt window scale");
            tessera_ui_test_support::conformance::assert_still_artwork_at_scale(&mut surface, expected);
        }

        fn undo_notice_keyboard_and_long_question() {
            tessera_ui_test_support::conformance::assert_undo_conforms::<QtProfile>();
        }

    fn clicking_another_radio_moves_the_legible_ring() {
        use crate::support::fixtures::{PinnedAccent, PinnedScheme};
        let _scheme = PinnedScheme::new(false);
        let _accent = PinnedAccent::new((0x3d, 0xae, 0xe9));
        let qml = QmlProbe::write_file("RadioPaint.qml", r#"
import QtQuick
import QtQuick.Controls as QQC2
import app.tesseratiling.tessera
QQC2.ApplicationWindow {
    id: frame
    objectName: "radio-probe"
    width: 430; height: 300; visible: true
    readonly property bool dark: false
    readonly property color nativeRing: Translation.colorAccent
    Component.onCompleted: Ui.host = frame
    RadioRow {
        id: radio
        objectName: "radio"
        anchors.left: parent.left; anchors.right: parent.right
        title: "Placement"; options: ["Tile", "Float"]; selected: 0
        onChosen: position => radio.selected = position
    }
}"#);
        let open = OpenWindow::builder().locale("en").open_at(&qml.url);
        let ink = |name: &str| open.text(name, "indicatorColor");
        let first = "radio-option-0";
        let second = "radio-option-1";
        let ring = ink(first);
        assert_eq!(ring, open.text("radio-probe", "nativeRing"));
        assert_ne!(ink(second), ring);
        support::activated(open.root);
        assert!(open.root.click_item(second), "the second radio takes a real click");
        assert!(support::until(|| open.text(second, "checked") == "true"));
        assert_ne!(ink(first), ring, "the old option kept the accent ring");
        assert_eq!(ink(second), ring, "the live ring did not move to the selected option");
    }

    fn a_failure_tag_reads_in_danger_ink_on_its_painted_tint() {
        use crate::support::fixtures::PinnedScheme;
        use tessera_ui::accent::parse_hex_rgb;
        use tessera_ui::wcag::{composite, contrast_ratio};
        let qml = QmlProbe::write_file("FailureTag.qml", r#"
import QtQuick
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera
QQC2.ApplicationWindow {
    id: frame
    objectName: "paint"
    width: 500; height: 80; visible: true
    readonly property color nativeDanger: Kirigami.Theme.negativeTextColor
    color: Ui.surfaceBackground
    Component.onCompleted: { Ui.host = frame; Bus.attach(); }
    InfoRow {
        width: parent.width; objectName: "failed-row"
        text: "broken.js"; body: "SyntaxError"; tagText: "Error"
        tagPill: ({radius: 99, borderWidth: 1, paddingInline: 8, paddingBlock: 3, textPercent: 85, weight: Font.DemiBold, failure: true})
    }
}"#);
        for dark in [false, true] {
            let _scheme = PinnedScheme::new(dark);
            let open = OpenWindow::builder().locale("en").open_at(&qml.url);
            support::settle();
            let ink = |item, role| parse_hex_rgb(&open.text(item, role)).expect("opaque paint role");
            let failed = ink("failed-row", "tagInk");
            let under = composite(ink("paint", "nativeDanger"), ink("paint", "color"), 0.16);
            assert!(contrast_ratio(failed.map(f64::from), under.map(f64::from)) >= 4.5, "{dark}: the failure tag {failed:?} fades into its tint {under:?}");
            assert_eq!(open.root.items_painting("failed-row-tag", failed), Some(1), "{dark}: the failure tag ink is not painted");
        }
    }

    fn a_brand_tag_and_information_sign_read_on_their_painted_grounds() {
        use crate::support::fixtures::{PinnedAccent, PinnedScheme};
        use tessera_ui_qt::platform::bridge::{Announcement, announce};
        use tessera_ui::accent::parse_hex_rgb;
        use tessera_ui::wcag::contrast_ratio;
        let qml = QmlProbe::write_file("TagAndSign.qml", r#"
import QtQuick
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera
QQC2.ApplicationWindow {
    id: frame
    objectName: "paint"
    width: 500; height: 230; visible: true
    readonly property bool dark: color.hslLightness < 0.5
    readonly property color tint: Qt.tint(Ui.surfaceBackground, Ui.selectionColor)
    readonly property color nativeLink: Kirigami.Theme.linkColor
    readonly property color nativeHighlight: Kirigami.Theme.highlightColor
    color: Ui.surfaceBackground
    property string dataJson: "null"
    readonly property var node: JSON.parse(dataJson)
    Component.onCompleted: { Ui.host = frame; Bus.attach(); }
    Rectangle {
        width: parent.width; height: 100; color: frame.tint
        InfoRow {
            width: parent.width; objectName: "tinted-row"
            text: "Edition"; body: "Preview"; tagText: "Preview"
            tagPill: ({radius: 99, borderWidth: 1, paddingInline: 8, paddingBlock: 3, textPercent: 85, weight: Font.DemiBold})
        }
    }
    StatusBand {
        y: 120; width: parent.width
        objectName: "status-info"; text: "Information"
        symbol: frame.node?.symbol ?? ""
        art: frame.node?.symbolArt ?? null
    }
}"#);
        let localizer = Localizer::with_locale("en");
        let drawn = DrawnValues::for_design(tessera_ui::provider::Design::Kde);
        let mut realizer = Realizer::new(QtFactory::new(std::rc::Rc::new(|_| {})));
        let notice = tessera_ui::preferences::pages::notices::banner(
            &NodeId::root(tessera_ui::toolkit::id::Surface::Preferences),
            "information", Level::Info,
            [tessera_ui::toolkit::component::TextRef::verbatim("Information")], None,
        );
        let tree = Tree::new(notice).expect("notice tree");
        realizer.realize(&tree, &drawn, &localizer, Placement::Containers).expect("notice");
        let node = node_json(realizer.factory(), tree.root()).expect("notice JSON");
        for (dark, accent) in [(false, (0x3d, 0xae, 0xe9)), (true, (0x23, 0x47, 0x65))] {
            let _scheme = PinnedScheme::new(dark);
            let _accent = PinnedAccent::new(accent);
            let open = OpenWindow::builder().locale("en").open_at(&qml.url);
            assert!(open.root.set_text("paint", "dataJson", &node.to_string()));
            support::settle();
            let ink = |item, role| parse_hex_rgb(&open.text(item, role)).expect("opaque paint role");
            let tag = || ink("tinted-row", "tagInk");
            // The approved KDE information emblem is a raster, not a themed mask
            // (specs/assets/prototype/assets/symbols.js:65-73).
            let mark = || {
                use tessera_ui::preview::artwork::{Artwork, Playback};
                assert_eq!(open.painted_symbol("status-info-icon"), node["symbolArt"]["key"].as_u64().expect("symbol key"));
                let actual = open.symbol("status-info-icon", "source").1;
                let expected = Artwork::Status("emblem-information")
                    .frame(dark, None, None, Playback::Still).unwrap()
                    .raster(actual.width as u32, actual.height as u32).unwrap();
                assert_eq!(actual.rgba, expected.rgba, "the information emblem follows the approved artwork");
                let fill = actual.rgba.as_chunks::<4>().0.iter()
                    .filter(|pixel| pixel[3] == 255)
                    .max_by_key(|pixel| pixel[..3].iter().max().unwrap() - pixel[..3].iter().min().unwrap())
                    .expect("the emblem has opaque fill");
                let fill = [fill[0], fill[1], fill[2]];
                let ground = ink("paint", "color");
                assert!(contrast_ratio(fill.map(f64::from), ground.map(f64::from)) >= 3.0,
                    "{dark}: the information emblem does not contrast with its ground");
                assert!(open.root.items_painting("status-info-icon", fill).is_some_and(|n| n > 0),
                    "{dark}: the information emblem is not painted");
            };
            assert_eq!(tag(), ink("paint", "nativeLink"), "{dark}: the tag keeps native Link");
            mark();

            announce(Announcement::FreeAccent(Some([0x35, 0x84, 0xe4])));
            support::settle();
            let free_tag = tag();
            let tint = ink("paint", "tint");
            let raw: [u8; 3] = [0x35, 0x84, 0xe4];
            let card = ink("paint", "color");
            let expected: [u8; 3] = std::array::from_fn(|i| {
                ((u16::from(card[i]) * 84 + u16::from(raw[i]) * 16 + 50) / 100) as u8
            });
            assert!(tint.into_iter().zip(expected).all(|(a, b)| a.abs_diff(b) <= 1), "{dark}: drew {tint:?} instead of the 16% tint {expected:?}");
            assert!(contrast_ratio(free_tag.map(f64::from), tint.map(f64::from)) >= 4.5, "{dark}: the free tag {free_tag:?} fades into its tint {tint:?}");
            assert_eq!(open.root.items_painting("tinted-row-tag", free_tag), Some(1), "{dark}: the free tag ink is not painted");
            mark();

            announce(Announcement::FreeAccent(None));
            support::settle();
            assert_eq!(tag(), ink("paint", "nativeLink"));
            mark();
        }
    }

    fn page_notice_looks_and_values() {
        let probe = QmlProbe::write_file("Notice.qml",r#"
import QtQuick
import app.tesseratiling.tessera
Window {
    id: probe
    width: 430
    height: 200
    visible: true
    objectName: "probe"
    property string dataJson: "null"
    readonly property var node: JSON.parse(dataJson)
    readonly property string spoken: band.Accessible.name
    readonly property color highlight: Translation.colorAccent
    readonly property color warning: Translation.colorWarning
    readonly property color danger: Translation.colorDanger
    readonly property color success: Translation.colorSuccess
    property int created: 0
    StatusBand {
        id: band
        objectName: "notice"
        width: parent.width
        text: probe.node ? Ui.text(Ui.parts(Ui.part(probe.node, "text"), "line")[0]) : ""
        symbol: probe.node?.symbol ?? ""
        art: probe.node?.symbolArt ?? null
        Component.onCompleted: probe.created++
    }
}"#);
        let open = OpenWindow::builder().locale("en").open_at(&probe.url);
        let mut realizer = Realizer::new(QtFactory::new(std::rc::Rc::new(|_| {})));
        let drawn = DrawnValues::for_design(tessera_ui::provider::Design::Kde);
        let localizer = Localizer::with_locale("en");
        tessera_ui_test_support::conformance::assert_page_notices(&drawn,12,70,|tree,level| {
            realizer.realize(tree,&drawn,&localizer,Placement::Containers).expect("notice");
            let node = node_json(realizer.factory(),tree.root()).expect("notice JSON");
            assert!(open.root.set_text("probe","dataJson",&node.to_string()));
            support::settle();
            // The prototype selects KDE emblems by severity (assets/symbols.js:65-73).
            use tessera_ui::preview::artwork::{Artwork, Playback};
            let artwork = match level {
                Level::Info => Artwork::Status("emblem-information"),
                Level::Warning => Artwork::Status("emblem-warning"),
                Level::Failure => Artwork::Status("emblem-error"),
                Level::Success => Artwork::Icon("ok"),
            };
            assert_eq!(open.painted_symbol("notice-icon"), node["symbolArt"]["key"].as_u64().expect("symbol key"));
            let actual = open.symbol("notice-icon", "source").1;
            let dark = open.text("notice-icon", "dark") == "true";
            let expected = artwork.frame(dark, None, None, Playback::Still).unwrap()
                .raster(actual.width as u32, actual.height as u32).unwrap();
            assert_eq!(actual.rgba, expected.rgba, "the notice shows the approved {level:?} artwork");
            let created = open.text("probe","created");
            assert_eq!(created,"1");
            (created,open.text("probe","spoken"))
        });
    }

    fn icon_tile_draws_a_square() {
        use tessera_ui::toolkit::component::{Look, NodeKind, Symbol, TreeNode};
        use tessera_ui::toolkit::id::Surface;
        let id = NodeId::root(Surface::Preferences).child("tile");
        let tree = Tree::new(TreeNode::new(id.clone(), NodeKind::Diagram).with_symbol(Symbol::Edit).with_look(Look::IconTile).with_decorative(true)).expect("tree");
        let mut realizer = Realizer::new(QtFactory::new(std::rc::Rc::new(|_| {})));
        realizer.realize(&tree,&DrawnValues::DEFAULT,&Localizer::with_locale("en"), Placement::Containers).expect("realize");
        let node = node_json(realizer.factory(),tree.nodes().next().expect("node")).expect("json");
        let probe = QmlProbe::write_file("Tile.qml",r#"
import QtQuick
import app.tesseratiling.tessera
Window {
    id: probe
    width: 430
    height: 200
    visible: true
    objectName: "probe"
    property string dataJson: "null"
    TreeNodeView { node: JSON.parse(probe.dataJson) }
}"#);
        let open = OpenWindow::builder().locale("en").open_at(&probe.url);
        assert!(open.root.set_text("probe","dataJson",&node.to_string()));
        support::settle();
        for dimension in ["implicitWidth","implicitHeight"] {
            assert_eq!(open.text(&id.to_string(),dimension),"32");
        }
        assert_eq!(open.text(&id.to_string(), "radius"), DrawnValues::DEFAULT.control_radius.to_string());
    }

    fn the_provider_repeats_no_value_the_core_decides() {
        let localizer = Localizer::with_locale("en");
        let mut trees = reference_trees();
        trees.push(tessera_ui_test_support::conformance::welcome_window_tree());
        trees.push(control_and_rule_form_tree());
        trees.push(contributed_page_tree());
        trees.push(tessera_ui_test_support::conformance::broken_configuration_tree());
        trees.extend(tessera_ui_test_support::conformance::problem_trees());
        trees.push(tessera_ui_test_support::conformance::integration_page_tree());
        trees.push(layout_suggestion_page_tree::<QtProfile>());
        trees.push(tessera_ui_test_support::conformance::swap_bands_tree());
        let mut given = Vec::new();
        for tree in &trees {
            let mut realizer = Realizer::new(QtFactory::new(std::rc::Rc::new(|_| {})));
            realizer
                .realize(tree, &DrawnValues::DEFAULT, &localizer, Placement::Containers)
                .expect("a tree realizes with container placement");
            given.extend(tree.nodes().filter_map(|node| node_json(realizer.factory(), node)));
        }

        let probe = QmlProbe::write_file(
            "ProviderValues.qml",
            include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/qml/ProviderValues.qml")),
        );
        let open = OpenWindow::builder().locale("en").open_at(&probe.url);
        let trees_json = serde_json::Value::Array(given).to_string();
        assert!(open.root.set_text("provider-values", "trees", &trees_json));
        support::settle();
        let count: usize = open.text("provider-values", "count").parse().expect("a count");
        let secondary_text_alpha: f64 = open
            .text("provider-values", "secondaryTextAlpha")
            .parse()
            .expect("secondary-text alpha");
        let core_secondary_text_alpha =
            f64::from(Color::SecondaryText.emphasis_percent().expect("core opacity")) / 100.0;
        assert!(
            (secondary_text_alpha - core_secondary_text_alpha).abs() <= 1.0 / f64::from(u16::MAX),
            "secondary-text alpha {secondary_text_alpha} differs from core {core_secondary_text_alpha}"
        );
        assert!(count > 0, "the probe draws the nodes it was handed");
        support::wait_for("every probe dialog sampled while open", || {
            (0..count)
                .all(|index| open.text(&format!("provided-{index}"), "settled") == "true")
                .then_some(())
        });

        let provided: Vec<ProvidedNode> = (0..count)
            .map(|index| {
                let cell = format!("provided-{index}");
                let read = |property: &str| open.text(&cell, property);
                let optional = |value: String| (!value.is_empty()).then_some(value);
                ProvidedNode {
                    id: read("givenId"),
                    kind: read("nodeKind"),
                    default_button: optional(read("defaultButton")),
                    row_body: read("body"),
                    key: optional(read("keyOf")),
                    text: read("shown"),
                    // The probe reports -1 for a box with no chosen option, and "" for no box.
                    selected: read("chosen").parse::<usize>().ok(),
                }
            })
            .collect();
        assert_provider_repeats_no_core_value(&trees, &localizer, &provided, &|_| false);
        }

    /// Every cycle row draws its picture in the box the core declares and shows no number.
    fn the_cycle_rows_draw_the_core_picture_box_and_no_number() {
        let mut model = UiModel::for_locale("en").preferences;
        let ids: Vec<_> = model.layouts.available().iter().map(|entry| entry.id).collect();
        model.layouts.active_cycle = ids[..3].to_vec();
        model.selected_layout = ids[1];
        let probe = QmlProbe::write_file(
            "LayoutsRows.qml",
            include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/qml/LayoutsRows.qml")),
        );
        let open = OpenWindow::builder().model(model.clone()).open_at(&probe.url);
        support::settle();
        let rows: Vec<RealizedCycleRow> = model
            .layouts
            .active_cycle
            .iter()
            .map(|layout| {
                let key = layout.key();
                let [_, _, width, height] = open
                    .root
                    .item_rect(&format!("layout-preview-{key}"))
                    .unwrap_or_else(|| panic!("the row of {key} draws a picture"));
                assert!(
                    open.root.invoke_text("rowTexts", key, 0),
                    "the page shows the row of {key}"
                );
                let texts = open.root.text_of("row-texts", "texts").expect("the row texts");
                RealizedCycleRow {
                    picture: [width, height],
                    shown: serde_json::from_str(&texts).expect("a JSON array of texts"),
                }
            })
            .collect();
        assert_cycle_rows_conform(&model, &rows);
    }

    fn the_layouts_reorder_hint_draws_inline_keycaps() {
        let probe = QmlProbe::write_file(
            "LayoutsRows.qml",
            include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/qml/LayoutsRows.qml")),
        );
        let open = OpenWindow::builder().locale("en").open_at(&probe.url);
        support::settle();
        let localizer = Localizer::with_locale("en");
        let tree = tessera_ui_test_support::conformance::sweep::<QtProfile>(tessera_ui::Platform::Linux)
            .find(|page| page.section == SectionId::Layouts)
            .expect("the sweep has the Layouts page")
            .tree;
        tessera_ui_test_support::conformance::assert_reorder_hint_keycaps(&tree, &localizer, |node| {
            let name = node.id.to_string();
            (open.root.text_of(&name, "visible").as_deref() == Some("true"))
                .then(|| open.root.text_of(&name, "text"))
                .flatten()
        });
    }

    /// A change of the platform accent repaints the open layout previews through the core.
    fn a_system_accent_change_repaints_the_open_previews() {
        let source = FakeSystemAppearance::watching(Some(FIRST_ACCENT));
        let mut window = LayoutsWindow::new();
        assert_accent_refresh_conforms::<tessera_ui_qt::profile::QtProfile>(&mut window, source);
    }

    fn a_visible_notice_repaints_without_a_layout_change() {
        use tessera_ui::hud::{Hud, HudNotice};
        use tessera_ui::plugin::notify_accent;
        let mut hud = LiveHud::new("en");
        let en = Localizer::with_locale("en");
        notify_accent(Some([53, 132, 228]));
        hud.show(&Hud::tree(&HudNotice::layout_card(tessera_core::layout::LayoutId::Tall, None, None, &en)));
        let root = LiveHud::window();
        let image = "thumbnail-artwork";
        let width: f64 = root.text_of(image, "width").unwrap().parse().unwrap();
        let height: f64 = root.text_of(image, "height").unwrap().parse().unwrap();
        let appearance = tessera_ui_qt::platform::QtEnvironmentAppearance::new(None, None, false, false);
        let drawn = DrawnValues::DEFAULT.for_notice(&appearance);
        let before = hud_frame(&drawn, width, height);
        let (x, y) = hud_main_point(width, height, &drawn, &before);
        assert!(support::until(|| matches_pixel(root, image, &before, x, y)), "the main pane paints the initial accent");
        notify_accent(Some([255, 128, 0]));
        let after = hud_frame(&DrawnValues::DEFAULT.for_notice(&appearance), width, height);
        assert!(support::until(|| matches_pixel(root, image, &after, x, y) && !matches_pixel(root, image, &before, x, y)), "the main pane paints the new accent and not the old one");
        notify_accent(None);
    }

    /// The live HUD draws and speaks the core's card, with the window count only when the model
    /// holds it.
    fn the_hud_shows_and_speaks_what_the_core_built() {
        let mut hud = LiveHud::new("de");
        assert_hud_conforms(&mut hud, &Localizer::with_locale("de"));
        let card = DrawnValues::DEFAULT.hud;
        for card in [card, card.with_more_contrast()] {
            tessera_ui_test_support::conformance::hud::assert_hud_notice_contrast(
                card,
                |spec| tessera_ui_qt::palette::resolve(spec, true),
            );
        }
        tessera_ui_test_support::conformance::assert_notice_press_with_title(
            &hud.hud,
            support::settle,
            |label, button| {
                let window = LiveHud::window();
                assert_eq!(window.text_of("hud", "pointerMode").as_deref(), Some("button"));
                assert_eq!(window.accepts_keyboard(), Some(false));
                assert_eq!(window.text_of("hud", "layerRejectsKeyboard").as_deref(), Some("true"));
                assert_eq!(window.accepts_pointer(), Some(true));
                use tessera_ui::toolkit::{layout::TranslationTable, names::Measure};
                if !button {
                    assert_eq!(window.text_of("message", "text").as_deref(), Some(label));
                    assert!(window.click_item("message"));
                    return;
                }
                let name = ["hudButton0", "hudButton1"].into_iter()
                    .find(|name| window.text_of(name, "text").as_deref() == Some(label))
                    .expect("named button");
                let [left, top, width, height] = window.item_rect("card").expect("card");
                let [x, y, w, h] = window.item_rect(name).expect("button");
                let least = f64::from(tessera_ui_tables::qt::QtTable::REFERENCE.metric(Measure::MinTarget));
                assert!(w >= least && h >= least, "{label}: {w} x {h}");
                assert!(x >= left && y >= top && x + w <= left + width && y + h <= top + height,
                    "{label}: {:?} in {:?}", window.item_rect(name), window.item_rect("card"));
                assert!(window.invoke_text("clickButton", label, 0));
            },
            || LiveHud::window().text_of("hud", "visible").as_deref() == Some("true"),
        );
        let mut progress = tessera_ui::working_set::Card {
            title: "Work".into(), placed: 0, total: 2, lines: vec![],
            action: Some("Cancel".into()), close: None, speak: true,
        };
        hud.show(&progress.tree());
        let window = LiveHud::window();
        assert!(window.set_text("hudButton0", "objectName", "sameButton"));
        progress.placed = 1;
        progress.title = "One of two".into();
        progress.action = Some("Stop".into());
        hud.show(&progress.tree());
        assert_eq!(window.text_of("sameButton", "text").as_deref(), Some("Stop"));
    }

    /// The swap offer stays whole in every shipped language at 430 and 1120, on a light and on a
    /// dark desktop.
    fn swap_offer_provider_shows_the_whole_offer_in_every_language() {
        for dark in [false, true] {
            let _scheme = crate::support::fixtures::PinnedScheme::new(dark);
            assert_swap_offer_conforms(LiveHud::new);
        }
    }

    /// The live HUD window fades in, holds and hides frame by frame as the core's timeline says.
    fn the_hud_window_plays_the_core_timeline() {
        plays_the_timeline_of(DrawnValues::DEFAULT);
    }

    /// The fade is the one the core declares: another time, size and curve play as well.
    fn the_hud_window_plays_the_timeline_of_other_drawn_values() {
        plays_the_timeline_of(tessera_ui_test_support::test_support::DRAWN_PROBE);
    }

    /// KDE's recorder of a shortcut row means by a native key press what the core's chord
    /// grammar says.
    fn the_recorder_follows_the_core_chord_grammar() {
        assert_recorder_follows_core(&mut LiveRecorder {
            row: Shortcut::new(None),
        });
    }

    /// Each drag-modifier key of the Mouse page is a cap with the drawn key cap radius, border,
    /// padding and thicker bottom border.
    fn the_drag_keys_take_the_drawn_key_cap_values() {
        // Values no system default has, with a bottom border thicker than the others.
        let mut drawn = DrawnValues::DEFAULT;
        drawn.keycap.shape.radius = 9;
        drawn.keycap.shape.padding_inline = 13;
        drawn.keycap.shape.padding_block = 5;
        drawn.keycap.shape.border_width = 2;
        drawn.keycap.bottom_border_width = 7;
        let cap = drawn.keycap;
        let open = OpenWindow::builder().drawn(drawn).open();
        open.show(SectionId::Mouse);
        assert!(
            support::until(|| open.root.text_of("mouse-drag-keycap-0", "text").is_some()),
            "the Mouse page never drew a drag key"
        );
        let number = |name: &str, property: &str| -> f64 {
            open.root
                .text_of(name, property)
                .and_then(|text| text.parse().ok())
                .unwrap_or_else(|| panic!("{name}.{property} is a number"))
        };
        let mut index = 0;
        while open.root.text_of(&format!("mouse-drag-keycap-{index}"), "text").is_some() {
            let (key, face, bottom) = (
                format!("mouse-drag-keycap-{index}"),
                format!("mouse-drag-keycap-face-{index}"),
                format!("mouse-drag-keycap-bottom-{index}"),
            );
            for (name, property, expected) in [
                (key.as_str(), "leftPadding", cap.shape.padding_inline),
                (key.as_str(), "rightPadding", cap.shape.padding_inline),
                (key.as_str(), "topPadding", cap.shape.padding_block),
                (key.as_str(), "bottomPadding", cap.shape.padding_block),
                (face.as_str(), "radius", cap.shape.radius),
                (face.as_str(), "border.width", cap.shape.border_width),
                (bottom.as_str(), "height", cap.bottom_border_width - cap.shape.border_width),
            ] {
                assert_eq!(number(name, property), f64::from(expected), "{name}.{property}");
            }
            index += 1;
        }
        assert!(index > 1, "the drag modifier has more than one key");
    }

    /// A control that is off says why, in the line of its row and to a screen reader, and both
    /// go away when it is on again in the same window.
    fn a_control_that_is_off_says_why() {
        // The page opens with equal screen edges: one that opens with different edges shows the
        // four distances in place of the one.
        let open = OpenWindow::builder().locale("en").open();
        assert_disabled_reason_conforms::<QtProfile>(tessera_ui::Platform::Linux, |step| {
            open.show(step.section);
            *open.held.borrow_mut() = step.model.clone();
            bridge::announce(bridge::Announcement::Refresh);
            support::settle();
            step.rows
                .iter()
                .map(|row| {
                    let (line, control) = reason_names(step, row);
                    let shown = open.root.text_of(&line, "visible").as_deref() == Some("true");
                    ShownReason {
                        line: shown.then(|| open.text(&line, "text")),
                        description: open
                            .root
                            .accessible_description(&control)
                            .unwrap_or_else(|| panic!("{control} has an accessible interface")),
                    }
                })
                .collect()
        });
        let shortcuts = &open;
        shortcuts.show(tessera_ui::SectionId::Shortcuts);
        support::settle();
        let mut first = true;
        tessera_ui_test_support::conformance::assert_shortcut_states::<QtProfile>(
            tessera_ui::Platform::Linux, |tree| {
                if !first {
                    shortcuts.click("shortcuts-bases", "toggle base combinations");
                }
                first = false;
                tree.realized_nodes(false).filter_map(|node| {
                    use tessera_ui::toolkit::component::NodeKind;
                    let on = match node.kind {
                        NodeKind::Fold => shortcuts.root.accessible_expanded("shortcuts-bases")?,
                        NodeKind::Chip => shortcuts.root.accessible_selected(
                            &format!("shortcuts-group-{}", node.id.key("chip")?)
                        )?,
                        _ => return None,
                    };
                    Some((node.id.clone(), on))
                }).collect()
            },
        );
    }

    /// Native keys reach the production Preferences window through Qt's own event path, and
    /// what it does with them is read back from the live items and their accessible interfaces.
    fn the_window_answers_the_keyboard_as_the_core_says() {
        let mut window = LiveKeyboard::new();
        assert_keyboard_conforms::<QtProfile, _>(&mut window, &Localizer::with_locale("en"));
    }
    }

    /// The object names of the line and of the control of `row`.
    fn reason_names(step: &ReasonStep, row: &ReasonRow) -> (String, String) {
        match step.section {
            SectionId::Spacing => {
                let id = row.control.to_string();
                let key = id
                    .rsplit("/row:")
                    .next()
                    .and_then(|row| row.strip_suffix("/control"))
                    .expect("the control of a row");
                let name = format!("settings-row-{key}");
                (format!("{name}-description"), name)
            }
            SectionId::Rules if row.control.name() == Some("move-later") => {
                let id = row.control.to_string();
                let list = id
                    .split_once("/list/")
                    .and_then(|(list, _)| list.rsplit('/').next())
                    .expect("a rule is in a list");
                let at = step
                    .tree
                    .nodes()
                    .filter(|node| node.id.name() == Some("move-later"))
                    .position(|node| node.id == row.control)
                    .expect("the rule stays");
                (
                    format!("rules-{list}-last-{at}"),
                    format!("rules-{list}-move-later-{at}"),
                )
            }
            SectionId::Rules => (
                "rules-small-windows-reason".to_owned(),
                "rules-small-windows-threshold".to_owned(),
            ),
            _ => {
                let name = "layout-knob-session.main-pane-count";
                (format!("{name}-limit"), name.to_owned())
            }
        }
    }

    /// The live card of `drawn` starts at the size the core gives its first frame, then plays the
    /// timeline of the core.
    fn plays_the_timeline_of(drawn: DrawnValues) {
        // The card holds as long as the core's timeline does.
        let hud = QtHud::detached(
            HUD_TIMEOUT,
            std::sync::Arc::new(Localizer::with_locale("en")),
            drawn,
        );
        hud.place_within(Rect::new(0, 0, 1280, 800).expect("a work area"));
        // The layer shows a card an announcement filled: announce one first.
        hud.show(&Hud::tree(&HudNotice::told(Level::Info, "Tall")));
        let window = support::track(shim::top_window("hud")).expect("the HUD window is loaded");
        assert_eq!(
            window.number("card", "scale"),
            f64::from(drawn.hud.fade_in_scale_percent) / 100.0
        );
        support::settle();
        assert_hud_plays_timeline(
            hud.driver(),
            drawn.hud,
            HUD_TIMEOUT,
            QtHudLayer::shown_opacity,
        );
        hud.destroy();
    }

    /// The production runtime, its Preferences window opened as the tray opens it.
    struct LiveKeyboard {
        runtime: QtRuntime,
        window: Option<shim::Root>,
    }

    impl LiveKeyboard {
        fn new() -> Self {
            let runtime =
                QtRuntime::new("en", SchemeChoice::System).expect("Qt started for this binary");
            let model = || UiModel::for_locale("en").preferences;
            runtime.configure_preferences(
                model(),
                std::rc::Rc::new(model),
                std::rc::Rc::new(|| OpenWindows::Listed(Vec::new())),
                None,
                std::rc::Rc::new(|_| Ok(())),
            );
            Self {
                runtime,
                window: None,
            }
        }

        fn root(&self) -> shim::Root {
            self.window.expect("the window is open")
        }

        fn app() -> std::rc::Rc<tessera_ui_qt::preferences::app::QtApp> {
            bridge::app().expect("the runtime built a window")
        }

        /// The sidebar position of the row realizing `id`.
        fn row_of(id: &NodeId) -> Option<usize> {
            Self::app()
                .sections()
                .into_iter()
                .position(|section| nav_item_id(section) == *id)
        }
    }

    /// The name Qt gives a `QAccessible::Role` value.
    fn accessible_role(role: i32) -> &'static str {
        match role {
            0x22 => "ListItem",
            0x25 => "PageTab",
            0x2B => "Button",
            other => Box::leak(format!("{other:#x}").into_boxed_str()),
        }
    }

    impl NativeKeyboard for LiveKeyboard {
        type Role = QtRole;

        fn open(&mut self) {
            self.runtime.activate_action(tessera_ui::PREFERENCES_ACTION);
            support::settle();
            self.window = self.runtime.preferences_window();
            // The focus lands once the window is shown and active.
            let _ = support::until(|| self.focused().is_some());
        }

        fn visible(&self) -> bool {
            self.root().text_of("preferences", "visible").as_deref() == Some("true")
        }

        fn focused(&self) -> Option<NodeId> {
            let root = self.root();
            if root.text_of("sections", "activeFocus").as_deref() != Some("true") {
                return None;
            }
            let row: usize = root.text_of("sections", "currentIndex")?.parse().ok()?;
            Self::app()
                .sections()
                .get(row)
                .map(|section| nav_item_id(*section))
        }

        fn question_open(&self) -> bool {
            self.root()
                .text_of("diag-reset-prompt", "visible")
                .as_deref()
                == Some("true")
        }

        // The window asks to restore the layouts on its About page, where the tray's item opens it.
        fn ask(&mut self, request: DialogRequest, focus_return: Option<NodeId>) {
            self.runtime
                .activate_action(&preferences_page_action(SectionId::About));
            support::settle();
            Self::app().post(WindowInput::Ask {
                request,
                focus_return,
            });
            support::settle();
            // A person answers once the prompt has finished appearing.
            assert!(
                support::until(|| self
                    .root()
                    .text_of("diag-reset-prompt", "opened")
                    .as_deref()
                    == Some("true")),
                "the question never opened"
            );
        }

        fn press(&mut self, key: NamedKey) {
            let (code, text) = match key {
                NamedKey::Escape => (0x0100_0000, ""),
                NamedKey::Return => (0x0100_0004, "\r"),
                other => panic!("the suite presses no {other:?}"),
            };
            self.root().press_key("", code, 0, text);
            // A closing question answers once its exit transition ends.
            let _ = support::until(|| !self.question_open());
            support::settle();
        }

        fn accessible(&self, id: &NodeId) -> Option<AccessibleFacts<QtRole>> {
            let row = format!("section-{}", Self::row_of(id)?);
            let root = self.root();
            Some(AccessibleFacts {
                role: QtRole {
                    qml: Box::leak(root.type_of(&row)?.into_boxed_str()),
                    accessible: accessible_role(root.accessible_role(&row)?),
                },
                name: root.accessible_name(&row)?,
                enabled: root.text_of(&row, "enabled").as_deref() == Some("true"),
            })
        }

        fn close(&mut self) {
            if let Some(window) = self.window.take() {
                assert!(window.invoke("close"));
                support::settle();
            }
        }
    }

    /// The live recorder of the first shortcut row of the production Preferences window.
    struct LiveRecorder {
        row: Shortcut,
    }

    /// The `Qt::Key` code and typed text the platform makes for `key`.
    fn qt_key(key: ChordKey) -> (i32, String) {
        match key {
            ChordKey::Char(letter) => (
                i32::try_from(u32::from(letter.to_ascii_uppercase())).expect("a code point"),
                letter.to_string(),
            ),
            ChordKey::Function(number) => (0x0100_0030 + i32::from(number) - 1, String::new()),
            ChordKey::Named(NamedKey::Escape) => (0x0100_0000, String::new()),
            ChordKey::Named(NamedKey::Tab) => (0x0100_0001, String::new()),
            ChordKey::Named(NamedKey::Left) => (0x0100_0012, String::new()),
            other => panic!("the suite presses no {other:?}"),
        }
    }

    /// The `Qt::KeyboardModifiers` bits of `mods`.
    fn qt_mods(mods: ChordMods) -> i32 {
        [
            (mods.shift, 0x0200_0000),
            (mods.control, 0x0400_0000),
            (mods.alt, 0x0800_0000),
            (mods.super_key, 0x1000_0000),
        ]
        .into_iter()
        .filter_map(|(held, bit)| held.then_some(bit))
        .sum()
    }

    impl NativeRecorder for LiveRecorder {
        fn record(&mut self, key: ChordKey, mods: ChordMods) -> RecorderOutcome {
            let open = &self.row.open;
            let recorder = self.row.part("recorder");
            let before = open.sent().len();
            assert!(open.root.emit(&recorder, "forceActiveFocus"));
            assert!(open.root.emit(&recorder, "startCapturing"));
            assert!(
                support::until(|| open.text(&recorder, "recording") == "true"),
                "the recorder never started recording"
            );
            let (code, text) = qt_key(key);
            open.root.press_key("", code, qt_mods(mods), &text);
            support::settle();
            let recorded = open
                .sent()
                .into_iter()
                .skip(before)
                .find_map(|change| match change {
                    PreferencesChange::SetShortcut { accelerator, .. }
                    | PreferencesChange::SetCommandShortcut { accelerator, .. } => {
                        Some(accelerator)
                    }
                    _ => None,
                });
            if let Some(accelerator) = recorded {
                return RecorderOutcome::Recorded(accelerator);
            }
            if open.text(&recorder, "recording") == "true" {
                // The next press starts from a recorder at rest.
                open.root.press_key("", 0x0100_0000, 0, "");
                support::settle();
                return RecorderOutcome::StillRecording;
            }
            // Escape and Tab both end on Change: the recorder keeps its place in the row only
            // when the focus did not move on.
            if open.text(&recorder, "focus") == "true" {
                RecorderOutcome::Cancelled
            } else {
                assert!(open.root.emit(&recorder, "forceActiveFocus"));
                RecorderOutcome::Left
            }
        }
    }

    /// The production HUD surface; its card is read back from the live HUD window.
    struct LiveHud {
        hud: QtHud,
        tracked: bool,
    }

    impl LiveHud {
        fn new(locale: &str) -> Self {
            let hud = QtHud::detached(
                std::time::Duration::from_secs(60),
                std::sync::Arc::new(Localizer::with_locale(locale)),
                DrawnValues::DEFAULT,
            );
            hud.place_within(Rect::new(0, 0, 1280, 800).expect("a work area"));
            hud.show(&Hud::tree(&HudNotice::told(Level::Info, "Tall")));
            assert!(
                hud.window_root()
                    .expect("the HUD window is loaded")
                    .set_text("hud", "lessMotion", "true")
            );
            Self {
                hud,
                tracked: false,
            }
        }

        fn window() -> shim::Root {
            shim::top_window("hud").expect("the HUD window is loaded")
        }
        fn own_window(&self) -> shim::Root {
            self.hud.window_root().expect("the HUD window is loaded")
        }
    }
    impl Drop for LiveHud {
        fn drop(&mut self) {
            self.hud.destroy();
        }
    }

    impl RealizedHud for LiveHud {
        fn show(&mut self, tree: &Tree) {
            self.hud.show(tree);
            if !self.tracked {
                support::track(Some(self.own_window()));
                self.tracked = true;
            }
            support::settle();
        }
        fn drawn_texts(&self) -> Vec<String> {
            let window = self.own_window();
            ["message", "detail"]
                .into_iter()
                .filter(|line| window.text_of(line, "visible").as_deref() == Some("true"))
                .filter_map(|line| window.text_of(line, "text"))
                .filter(|text| !text.is_empty())
                .collect()
        }
        fn accessible_text(&self) -> String {
            self.own_window()
                .accessible_name("message")
                .unwrap_or_default()
        }
        fn drawn_symbols(&self) -> Vec<(Symbol, u32)> {
            let window = self.own_window();
            let shown = |name: &str| window.text_of(name, "visible").as_deref() == Some("true");
            // An icon that did not load has no size of its own.
            let badge = shown("badge").then(|| {
                let side = window.number("badge", "implicitWidth") as u32;
                (Symbol::BrandMark, side)
            });
            // The prototype uses distinct HUD warning and error artwork (assets/symbols.js:69-72).
            let sign = shown("sign").then(|| {
                use tessera_ui::preview::artwork::{Artwork, Playback};
                let actual = window.symbol("sign", "source").1;
                let expected = |name| {
                    Artwork::Status(name)
                        .frame(true, None, None, Playback::Still)
                        .expect("the approved HUD sign exists")
                        .raster(actual.width as u32, actual.height as u32)
                        .expect("the approved HUD sign paints")
                };
                let level = if actual.rgba == expected("hud-warning").rgba {
                    Level::Warning
                } else {
                    assert_eq!(actual.rgba, expected("hud-error").rgba, "unknown HUD sign");
                    Level::Failure
                };
                (Symbol::Level(level), window.number("sign", "width") as u32)
            });
            badge.into_iter().chain(sign).collect()
        }
        fn drawn_badge(&self) -> DrawnBadge {
            support::badge::drawn(self.own_window())
        }
    }

    /// The items of the card that draw a text of the offer.
    const OFFER_TEXTS: [&str; 8] = [
        "message",
        "detail",
        "comparison-now-caption",
        "comparison-now-name",
        "comparison-suggested-caption",
        "comparison-suggested-name",
        "hudButton0Label",
        "hudButton1Label",
    ];

    impl RealizedOffer for LiveHud {
        fn show_in(&mut self, area: Rect, tree: &Tree) {
            let input = self.hud.input().expect("a card input");
            input.bind(std::sync::Arc::new(|_| {}));
            self.hud.place_within(area);
            RealizedHud::show(self, tree);
        }
        fn whole_texts(&self) -> Vec<String> {
            let window = self.own_window();
            OFFER_TEXTS
                .into_iter()
                .filter(|item| window.text_of(item, "visible").as_deref() == Some("true"))
                .filter(|item| window.text_of(item, "truncated").as_deref() == Some("false"))
                .filter(|item| {
                    window.number(item, "contentWidth") <= window.number(item, "width") + 1.0
                        && window.number(item, "contentHeight")
                            <= window.number(item, "height") + 1.0
                })
                .filter_map(|item| window.text_of(item, "text"))
                .collect()
        }
        fn spoken(&self) -> String {
            self.accessible_text()
        }
        fn picture_names(&self) -> Vec<String> {
            let window = self.own_window();
            ["comparison-now", "comparison-suggested"]
                .into_iter()
                .filter(|item| window.text_of(item, "visible").as_deref() == Some("true"))
                .filter_map(|item| window.accessible_name(item))
                .collect()
        }
        fn card_and_button(&self, label: &str) -> (Rect, Rect) {
            let window = self.own_window();
            let place = |item: &str| {
                let [x, y, width, height] = window.item_rect(item).expect("a drawn item");
                let whole = |side: f64| side.round() as i32;
                Rect::new(
                    whole(x),
                    whole(y),
                    whole(width) as u32,
                    whole(height) as u32,
                )
                .expect("an item has a size")
            };
            let button = ["hudButton0", "hudButton1"]
                .into_iter()
                .find(|name| window.text_of(name, "text").as_deref() == Some(label))
                .expect("the button with the label");
            (place("card"), place(button))
        }
        fn painted(
            &mut self,
            desktop: tessera_ui::toolkit::names::ColorScheme,
            texts: &[String],
        ) -> Vec<[[u8; 3]; 2]> {
            use tessera_ui_test_support::conformance::hud::painted_label_pair;
            let window = self.own_window();
            let scale = window.item_scale("card");
            let [left, top, width, height] = window.item_rect("card").expect("the card");
            let (stride, rows) = (
                (width * scale).round() as usize,
                (height * scale).round() as usize,
            );
            let pixels = window
                .item_rgba("card", stride as u32, rows as u32)
                .expect("the painted card");
            let paper = if desktop.is_dark() { 0 } else { 255 };
            let at = |x: usize, y: usize| -> [u8; 3] {
                let i = 4 * (y * stride + x);
                let alpha = u32::from(pixels[i + 3]);
                std::array::from_fn(|c| {
                    ((u32::from(pixels[i + c]) * alpha + paper * (255 - alpha) + 127) / 255) as u8
                })
            };
            let sample = |text: &String| {
                let item = OFFER_TEXTS
                    .into_iter()
                    .find(|item| window.text_of(item, "text").as_ref() == Some(text))
                    .expect("the item of the text");
                let [x, y, w, h] = window.item_rect(item).expect("a drawn item");
                let px = |length: f64| (length * scale) as usize;
                let (x, y) = (x - left, y - top);
                painted_label_pair(
                    (px(y)..px(y + h).min(rows))
                        .flat_map(|y| (px(x)..px(x + w).min(stride)).map(move |x| [x, y]))
                        .map(|[x, y]| at(x, y)),
                )
            };
            texts.iter().map(sample).collect()
        }
        fn close(&mut self) {
            self.hud.destroy();
        }
    }

    /// Two platform accents the accent suite switches between: legible in both schemes and far
    /// from the brand teal, the Breeze blue and each other.
    const FIRST_ACCENT: [u8; 3] = [0x1c, 0x71, 0xd8];

    /// The object names of the layout previews of the Layouts page.
    const PREVIEWS: &str = "layout-preview-";

    /// The production runtime, its Preferences window configured as the composition root does,
    /// open on the Layouts page; each preview is read back as the pixels it renders.
    struct LayoutsWindow {
        runtime: QtRuntime,
        window: Option<shim::Root>,
        accents: std::cell::RefCell<Vec<([u8; 3], [u8; 3])>>,
    }

    impl LayoutsWindow {
        fn new() -> Self {
            let runtime =
                QtRuntime::new("en", SchemeChoice::System).expect("Qt started for this binary");
            let model = || UiModel::for_locale("en").preferences;
            runtime.configure_preferences(
                model(),
                std::rc::Rc::new(model),
                std::rc::Rc::new(|| OpenWindows::Listed(Vec::new())),
                None,
                std::rc::Rc::new(|_| Ok(())),
            );
            Self {
                runtime,
                window: None,
                accents: std::cell::RefCell::new(Vec::new()),
            }
        }

        fn root(&self) -> shim::Root {
            self.window.expect("the window is open")
        }

        fn assert_next_panel_and_card(&self) {
            use tessera_ui::HudHost;
            use tessera_ui_test_support::conformance::guide::fixture;
            let raw = tessera_ui::accent::raw_accent_in_force(true).expect("raw accent in force");

            let area = Rect::new(0, 0, 1120, 780).expect("work area");
            let mut guide = self.runtime.create_panel().expect("Qt guide");
            let mut panel = fixture("dark");
            assert_eq!(guide.accent(), Some(raw));
            panel.paint_with(raw);
            let face = panel.fill;
            guide.place_within(area);
            guide.show(&panel);
            let root = shim::top_window("guide").expect("shown guide");
            assert!(
                support::until(|| root
                    .items_painting("guide-canvas", face)
                    .is_some_and(|count| count > 0)),
                "the next shortcuts panel must paint {face:?}"
            );
            guide.close();

            let en = std::sync::Arc::new(Localizer::with_locale("en"));
            let notice = Hud::tree(&HudNotice::layout_card(
                tessera_core::layout::LayoutId::Tall,
                None,
                None,
                &en,
            ));
            let hud = QtHud::detached(HUD_TIMEOUT, en, DrawnValues::DEFAULT);
            hud.place_within(area);
            hud.show(&notice);
            let root = shim::top_window("hud").expect("the next layout card");
            let face = tessera_ui::accent::layout_card_fill(raw);
            let wanted = tessera_ui::accent::to_hex(face);
            assert_eq!(
                root.text_of("card", "mainTile").as_deref(),
                Some(wanted.as_str()),
                "the next layout card must hand its thumbnail the new colour"
            );
            let image = "thumbnail-artwork";
            let width: f64 = root.text_of(image, "width").unwrap().parse().unwrap();
            let height: f64 = root.text_of(image, "height").unwrap().parse().unwrap();
            let drawn = DrawnValues::DEFAULT.for_notice(
                &tessera_ui_qt::platform::QtEnvironmentAppearance::new(None, None, false, false),
            );
            let expected = hud_frame(&drawn, width, height);
            let (x, y) = hud_main_point(width, height, &drawn, &expected);
            assert!(
                support::until(|| matches_pixel(root, image, &expected, x, y)),
                "the main pane paints the current accent"
            );
            if let Some(previous) = self
                .accents
                .borrow()
                .iter()
                .rev()
                .map(|(_, value)| *value)
                .find(|value| *value != raw)
            {
                let [r, g, b] = tessera_ui::accent::layout_card_fill(previous);
                let mut old = drawn;
                old.dark.preview.accent.fill = tessera_ui::preview::PreviewColor(r, g, b);
                let old = hud_frame(&old, width, height);
                assert!(
                    !matches_pixel(root, image, &old, x, y),
                    "the main pane must not retain the previous accent"
                );
            }
            hud.destroy();
            root.invoke("deleteLater");
            shim::flush_deferred_deletes();
        }
    }

    impl RealizedAccent for LayoutsWindow {
        fn open(&mut self) {
            self.runtime
                .activate_action(&preferences_page_action(SectionId::Layouts));
            support::settle();
            let window = self
                .runtime
                .preferences_window()
                .expect("the page action opened the window");
            self.window = Some(window);
            assert!(
                support::until(|| window.items_painting(PREVIEWS, [0, 0, 0]).is_some()),
                "the Layouts page shows layout previews"
            );
        }
        fn settle(&mut self) {
            support::settle();
            support::settle();
            self.assert_next_panel_and_card();
        }
        fn dark(&self) -> bool {
            self.root().text_of("preferences", "dark").as_deref() == Some("true")
        }
        /// The accent in force, when the slider of the main pane ratio on the Layouts page
        /// paints it; the other parts are left to the system accent and not read back.
        fn part_accent(&self, part: tessera_ui::accent::AccentPart) -> Option<[u8; 3]> {
            if part != tessera_ui::accent::AccentPart::Number {
                return None;
            }
            let accent = tessera_ui::accent::user_accent()?;
            let slider = "layout-knob-session.main-pane-ratio-slider";
            let ground =
                tessera_ui::accent::parse_hex_rgb(&self.root().text_of(slider, "markGround")?)?;
            let mark = tessera_ui::accent::AccentPaint::new(accent, self.dark(), ground).mark();
            let number = |property| self.root().text_of(slider, property)?.parse::<f64>().ok();
            // Inside the filled part of the track, left of the handle.
            let filled = self.root().item_pixel(
                slider,
                number("background.x")? + 6.0,
                number("height")? / 2.0,
            )?;
            let [red, green, blue] = mark;
            (filled == [255, red, green, blue]).then_some(mark)
        }

        fn system_part_is_native(&self, part: tessera_ui::accent::AccentPart) -> bool {
            part == tessera_ui::accent::AccentPart::Number
        }

        fn expected_part_accent(
            &self,
            part: tessera_ui::accent::AccentPart,
            mark: [u8; 3],
        ) -> [u8; 3] {
            if part != tessera_ui::accent::AccentPart::Number {
                return mark;
            }
            let slider = "layout-knob-session.main-pane-ratio-slider";
            let ground = self
                .root()
                .text_of(slider, "markGround")
                .expect("slider ground");
            let ground = tessera_ui::accent::parse_hex_rgb(&ground).expect("slider ground RGB");
            let raw =
                tessera_ui::accent::raw_accent_in_force(self.dark()).expect("accent in force");
            tessera_ui::accent::AccentPaint::new(raw, self.dark(), ground).mark()
        }

        fn preview_paints(&self, rgb: [u8; 3]) -> bool {
            use tessera_ui::preview::PreviewColor;
            use tessera_ui::preview::artwork::Playback;
            use tessera_ui::toolkit::id::{NodeId, Surface};
            let current =
                tessera_ui::accent::raw_accent_in_force(self.dark()).expect("accent in force");
            let mut accents = self.accents.borrow_mut();
            let in_force = tessera_ui::accent::accent_fill(current).0 == rgb;
            if in_force && !accents.iter().any(|(key, _)| *key == rgb) {
                accents.push((rgb, current));
            }
            let Some(raw) = accents
                .iter()
                .find_map(|(key, value)| (*key == rgb).then_some(*value))
            else {
                return false;
            };
            drop(accents);
            let Some(app) = tessera_ui_qt::platform::bridge::app() else {
                return false;
            };
            let drawn = app
                .drawn()
                .with_accent(PreviewColor(raw[0], raw[1], raw[2]));
            let name = "layout-preview-tall";
            let root = self.root();
            let Some(width) = root
                .text_of(name, "width")
                .and_then(|v| v.parse::<f64>().ok())
            else {
                return false;
            };
            let Some(height) = root
                .text_of(name, "height")
                .and_then(|v| v.parse::<f64>().ok())
            else {
                return false;
            };
            let node = tessera_ui::preferences::pages::previews::thumbnail_preview(
                &NodeId::root(Surface::Preferences),
                "tall",
                tessera_core::layout::LayoutId::Tall,
                &drawn,
                width,
            );
            let Some(preview) = node.preview else {
                return false;
            };
            let (w, h) = tessera_ui::preview::extent(&preview, &drawn);
            let Some(expected) = preview
                .artwork(&drawn, self.dark(), false, w, h, Playback::Still)
                .and_then(|frame| frame.raster(width.round() as u32, height.round() as u32))
            else {
                return false;
            };
            let Some(plan) = tessera_ui::preferences::pages::previews::picture_plan_settled(
                &preview, &drawn, w, h,
            ) else {
                return false;
            };
            let Some(main) = plan
                .windows
                .iter()
                .find(|window| window.fill == tessera_ui::preview::PaletteRole::AccentFill)
            else {
                return false;
            };
            let rect = main.body.rect;
            let x = |value: f64| ((plan.fit.left + value * plan.fit.scale) / w * width) as usize;
            let y = |value: f64| ((plan.fit.top + value * plan.fit.scale) / h * height) as usize;
            let bounds = (
                x(rect.x),
                y(rect.y),
                x(rect.x + rect.width),
                y(rect.y + rect.height),
            );
            let painted = || {
                [0.35, 0.5, 0.65].into_iter().all(|part| {
                    let target = (x(rect.x + rect.width * part), y(rect.y + rect.height * 0.5));
                    stable_interior(&expected, bounds, target)
                        .is_some_and(|(x, y)| matches_pixel(root, name, &expected, x, y))
                })
            };
            // The accent in force may still be on its way to the picture; an older one may not.
            if in_force {
                support::until(painted)
            } else {
                painted()
            }
        }
        fn close(&mut self) {
            if let Some(window) = self.window.take() {
                window.invoke("close");
                support::settle();
            }
        }
    }
}

/// The colours of the Qt surfaces are the Kirigami theme's roles: no `#rrggbb` literal is
/// written anywhere in the Qt QML or the plugin's Rust, so a theme switch repaints every
/// surface without a rebuild.
#[test]
fn qt_colors_come_from_kirigami_theme_not_hex() {
    /// One directory walk over the sources under test.
    fn walk(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
        let mut out = Vec::new();
        for entry in std::fs::read_dir(dir).expect("the directory is readable") {
            let path = entry.expect("the entry is readable").path();
            if path.is_dir() {
                out.extend(walk(&path));
            } else {
                out.push(path);
            }
        }
        out
    }
    fn hex_literals(text: &str) -> usize {
        text.lines()
            .filter(|line| {
                let code = line.split("//").next().unwrap_or("");
                code.contains('#')
                    && code
                        .split(|c: char| !c.is_ascii_hexdigit() && c != '#')
                        .any(|piece| matches!(piece.len(), 4 | 7 | 9) && piece.starts_with('#'))
            })
            .count()
    }
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut found = Vec::new();
    for dir in [
        manifest.join("qml"),
        manifest.join("src"),
        manifest.join("cpp"),
    ] {
        for entry in walk(&dir) {
            if matches!(
                entry.extension().and_then(|e| e.to_str()),
                Some("qml" | "rs" | "cpp" | "h")
            ) {
                let text = std::fs::read_to_string(&entry).expect("the source is readable");
                if hex_literals(&text) > 0 {
                    found.push(entry.display().to_string());
                }
            }
        }
    }
    assert!(
        found.is_empty(),
        "these Qt sources name a colour by hex, not by theme role: {found:?}"
    );
}

#[cfg(all(target_os = "linux", tessera_qt_available))]
fn main() -> std::process::ExitCode {
    support::run_binary("provider_core_values", values::TESTS)
}

#[cfg(not(all(target_os = "linux", tessera_qt_available)))]
fn main() -> std::process::ExitCode {
    unrun::unrun_without_qt(
        "provider_core_values",
        "Qt is unavailable or the Qt tests are not supported on this platform",
    )
}

#[cfg(not(all(target_os = "linux", tessera_qt_available)))]
#[path = "support/unrun_binary.rs"]
mod unrun;
