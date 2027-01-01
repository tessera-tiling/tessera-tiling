// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_ui::preferences::pages::welcome::MARK_SIZE;
use tessera_ui::toolkit::component::Tree;
use tessera_ui::toolkit::reference::reference_symbols;
use windows_reactor::test::{
    ComponentHost, Mutation, ObjectType, PropertyId, PropertyValue, RecordingAdapter,
};
use windows_reactor::{Component, ComponentContext, ImageSource, View, ViewContext, component};

struct Page;
impl Component for Page {
    type Input = (Tree, bool);
    type Message = ();
    fn create(_: &Self::Input, _: &ComponentContext<Self>) -> Self {
        Self
    }
    fn view(&self, (tree, rtl): &Self::Input, _: &mut ViewContext<Self>) -> View {
        crate::platform::recorded_tree_in(tree.clone(), &localizer(*rtl))
    }
}

fn localizer(rtl: bool) -> Localizer {
    let direction = if rtl {
        tessera_i18n::TextDirection::Rtl
    } else {
        tessera_i18n::TextDirection::Ltr
    };
    Localizer::with_locale("en").with_text_direction(direction)
}

#[test]
fn symbol_nodes_draw_the_neutral_color_and_size() {
    use crate::platform::theme;
    at_the_scale_of_the_display(|dpi| {
        let [light, dark] = [SchemeChoice::Light, SchemeChoice::Dark].map(|choice| {
            println!("symbols drawn at dpi={dpi} scheme={choice:?}");
            theme::install(choice);
            let drawn = assert_symbols_match_the_neutral_picture();
            theme::set_contrast(Some(super::ON_BLACK));
            assert_symbols_match_the_neutral_picture();
            theme::set_contrast(None);
            drawn
        });
        assert_ne!(light, dark, "the pictures follow the scheme");
        theme::install(SchemeChoice::System);
    });
}

/// The same pictures in the contrast theme that Windows shows. It reads the theme and never turns one on or off: the
/// session that starts it does, and gives the setting back.
#[test]
#[ignore = "live: a disposable Windows session that shows a contrast theme"]
fn symbols_match_in_the_contrast_theme_of_windows() {
    use crate::platform::{accent, theme};
    use tessera_ui_platform_windows::contrast_theme;
    use tessera_ui_test_support::test_support::test_env::{exit_unrun, needs_disposable_desktop};
    const NAME: &str = "symbols_match_in_the_contrast_theme_of_windows";
    needs_disposable_desktop(NAME);
    let Some(shown) = contrast_theme() else {
        exit_unrun(NAME, "a contrast theme", "Windows shows none")
    };
    accent::install();
    assert_eq!(theme::contrast(), Some(shown), "the windows paint with it");
    at_the_scale_of_the_display(|dpi| {
        println!("symbols drawn at dpi={dpi} contrast={shown:x?}");
        let drawn = assert_symbols_match_the_neutral_picture();
        theme::set_contrast(None);
        let plain = assert_symbols_match_the_neutral_picture();
        assert_ne!(drawn, plain, "the pictures follow the contrast theme");
    });
    if contrast_theme() != Some(shown) {
        exit_unrun(
            NAME,
            "one contrast theme",
            "Windows changed it during the test",
        );
    }
}

/// Runs `check` with the DPI of the display. An unaware thread always reads 96, so the pictures would stay at 100 %.
fn at_the_scale_of_the_display(check: impl FnOnce(u32)) {
    use windows::Win32::UI::HiDpi::{
        DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem, SetThreadDpiAwarenessContext,
    };
    // SAFETY: both calls only touch the DPI context of this thread, put back below.
    let (before, dpi) = unsafe {
        let before = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        (before, GetDpiForSystem())
    };
    check(dpi);
    // SAFETY: `before` is the context this thread had.
    unsafe { SetThreadDpiAwarenessContext(before) };
}

#[test]
fn a_symbol_button_keeps_its_accessible_name() {
    let name = "Remove Firefox";
    let root = NodeId::root(Surface::Preferences);
    let node_id = root.child("remove").to_string();
    for (kind, control) in [
        (NodeKind::Button, ObjectType::Button),
        (NodeKind::Link, ObjectType::HyperlinkButton),
    ] {
        let node = TreeNode::new(root.child("remove"), kind)
            .with_symbol(Symbol::Remove)
            .with_accessible_name(TextRef::verbatim(name));
        let tree =
            Tree::new(TreeNode::new(root.clone(), NodeKind::Window).with_child(node)).unwrap();
        for rtl in [false, true] {
            let host = ComponentHost::mount(
                RecordingAdapter::new(),
                [component::<Page>("page", (tree.clone(), rtl))],
            );
            let graph = host.runtime().graph();
            let has = |object, id, text: &str| {
                let value = PropertyValue::String(text.into());
                let mut properties = graph.properties(object).unwrap().iter();
                properties.any(|p| p.id == id && p.value == value)
            };
            let named: Vec<_> = graph
                .objects()
                .filter(|&object| has(object, PropertyId::AutomationName, name))
                .map(|object| {
                    let wraps = has(object, PropertyId::AutomationId, &node_id);
                    (graph.kind(object).unwrap(), wraps)
                })
                .collect();
            // This painter puts every node in a border with its id and name, for the live tests.
            // The product draws no such border; the control has the name by itself.
            let expected = [(ObjectType::Border, true), (control, false)];
            assert_eq!(named, expected, "{kind:?} rtl={rtl}");
            assert!(
                graph
                    .objects()
                    .any(|id| graph.kind(id) == Some(ObjectType::Image)),
                "{kind:?} rtl={rtl}: the symbol is drawn"
            );
        }
    }
}

struct TitleMark;
impl Component for TitleMark {
    type Input = ();
    type Message = ();
    fn create(_: &Self::Input, _: &ComponentContext<Self>) -> Self {
        Self
    }
    fn view(&self, _: &Self::Input, _: &mut ViewContext<Self>) -> View {
        title_bar_mark_icon(&localizer(false))
            .expect("the core draws the mark")
            .into()
    }
}

#[test]
fn the_title_bar_shows_the_approved_compact_mark_at_the_scale_of_the_display() {
    use tessera_ui::preview::artwork::{Artwork, Playback};
    at_the_scale_of_the_display(|dpi| {
        let side = DesignValues::GLYPH_SIDE;
        let pixels = side * dpi / 96;
        let approved = Artwork::Brand {
            size: side,
            active: true,
        }
        .frame(is_dark(), None, None, Playback::Still)
        .and_then(|frame| frame.raster(pixels, pixels))
        .expect("the approved mark");
        let approved =
            EncodedImage::new(crate::preferences::svg::thumbnail_png(&approved).unwrap());
        let host = ComponentHost::mount(
            RecordingAdapter::new(),
            [component::<TitleMark>("mark", ())],
        );
        let graph = host.runtime().graph();
        let image = graph
            .objects()
            .find(|&id| graph.kind(id) == Some(ObjectType::Image))
            .expect("the mark is an image");
        let properties = graph.properties(image).unwrap();
        let property = |id| properties.iter().find(|p| p.id == id).map(|p| &p.value);
        assert_eq!(
            property(PropertyId::Width),
            Some(&PropertyValue::F64(f64::from(side)))
        );
        assert_eq!(
            property(PropertyId::Source),
            Some(&PropertyValue::ImageSource(ImageSource::encoded(approved)))
        );
    });
}

/// The neutral pictures the nodes were compared with, in the scheme and contrast in force.
fn assert_symbols_match_the_neutral_picture() -> Vec<Vec<u8>> {
    let mut drawn = Vec::new();
    let kinds = [
        (NodeKind::Button, false, false),
        (NodeKind::Link, false, false),
        (NodeKind::Note, false, false),
        (NodeKind::Info, false, false),
        (NodeKind::Diagram, false, false),
        (NodeKind::Card, false, false),
        (NodeKind::Banner, false, false),
        (NodeKind::Fold, false, false),
        (NodeKind::Fold, true, false),
        (NodeKind::Button, false, true),
        (NodeKind::Link, false, true),
        (NodeKind::Note, false, true),
        (NodeKind::Info, false, true),
        (NodeKind::Diagram, false, true),
        (NodeKind::Card, false, true),
        (NodeKind::Banner, false, true),
        (NodeKind::Fold, false, true),
        (NodeKind::Fold, true, true),
    ]
    .map(|(kind, open, rtl)| (kind, None, open, rtl));
    let approved = reference_symbols()
        .flat_map(|symbol| [false, true].map(|rtl| (NodeKind::Diagram, Some(symbol), false, rtl)));
    for (kind, approved, open, rtl) in kinds.into_iter().chain(approved) {
        println!("{kind:?} approved={approved:?} open={open} rtl={rtl}");
        let localizer = localizer(rtl);
        let root = NodeId::root(Surface::Preferences);
        let mut node = TreeNode::new(root.child("symbol"), kind);
        if approved.is_some() {
            node.symbol = approved;
            // The only symbol whose place names a size; the others keep that of the node.
            if approved == Some(Symbol::OwnApplication) {
                node.layout.size = MARK_SIZE;
            }
        } else {
            if kind == NodeKind::Fold {
                node.state = NodeState::Checked(open);
            } else {
                node.symbol = Some(Symbol::Copy);
                node.layout.ink = Some(Role::Danger);
            }
            node.layout.size = SizeRule::Metric(Measure::BrandMarkSize);
        }
        let tree =
            Tree::new(TreeNode::new(root, NodeKind::Window).with_child(node.clone())).unwrap();
        let resolved = resolved_nodes(tree.root(), &localizer, false);
        let contrast = crate::platform::theme::contrast();
        let scheme = if contrast.map_or_else(is_dark, |theme| theme.is_dark()) {
            ColorScheme::Dark
        } else {
            ColorScheme::Light
        };
        // SAFETY: this is a read-only query of system DPI.
        let dpi = unsafe { windows::Win32::UI::HiDpi::GetDpiForSystem() }.max(96);
        let mut node = resolved[&node.id].clone();
        if kind == NodeKind::Fold && open {
            node.surface_color = ColorSpec::role(Role::Accent);
        }
        let context = tessera_ui::preview::artwork::SymbolPictureContext::of(
            &node,
            &super::super::symbol::Palette(contrast),
            scheme,
            contrast.is_some(),
            Design::Windows,
            rtl,
            f64::from(dpi) / 96.0,
            &WinUiTranslation::default(),
        );
        let size = context.artwork.size;
        let raster = node.symbol_picture(context).unwrap().raster().unwrap();
        println!(
            "{kind:?} rtl={rtl} dpi={dpi} raster={}x{}",
            raster.width, raster.height
        );
        let expected = EncodedImage::new(crate::preferences::svg::thumbnail_png(&raster).unwrap());
        let mut adapter = RecordingAdapter::new();
        adapter.record_batches(true);
        let host = ComponentHost::mount(adapter, [component::<Page>("page", (tree, rtl))]);
        let graph = host.runtime().graph();
        let images: Vec<_> = graph
            .objects()
            .filter(|&id| graph.kind(id) == Some(ObjectType::Image))
            .collect();
        assert_eq!(images.len(), 1, "{kind:?} rtl={rtl}");
        // The picture is decoration: no name, and out of the views of UI Automation.
        assert!(
            host.runtime()
                .adapter()
                .batches()
                .iter()
                .flatten()
                .any(|change| matches!(
                    change,
                    Mutation::SetAutomationRaw { object, raw: true } if *object == images[0]
                )),
            "{kind:?} rtl={rtl}"
        );
        let properties = graph.properties(images[0]).unwrap();
        let property = |id| properties.iter().find(|p| p.id == id).map(|p| &p.value);
        assert_eq!(
            property(PropertyId::Width),
            Some(&PropertyValue::F64(size.0)),
            "{kind:?} rtl={rtl}"
        );
        assert_eq!(
            property(PropertyId::Height),
            Some(&PropertyValue::F64(size.1)),
            "{kind:?} rtl={rtl}"
        );
        assert_eq!(
            property(PropertyId::Source),
            Some(&PropertyValue::ImageSource(ImageSource::encoded(expected))),
            "{kind:?} rtl={rtl}"
        );
        drawn.push(raster.rgba);
    }
    drawn
}
