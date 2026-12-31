// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_ui::toolkit::component::Tree;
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
    use windows::Win32::UI::HiDpi::{
        DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem, SetThreadDpiAwarenessContext,
    };
    // An unaware thread always reads 96 DPI, so the pictures would stay at 100 % on any display.
    // SAFETY: both calls only touch the DPI context of this thread, put back below.
    let (before, dpi) = unsafe {
        let before = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        (before, GetDpiForSystem())
    };
    println!("symbols drawn at dpi={dpi}");
    for high_contrast in [None, Some(super::ON_BLACK)] {
        crate::platform::theme::set_contrast(high_contrast);
        assert_symbols_match_the_neutral_picture();
    }
    crate::platform::theme::set_contrast(None);
    // SAFETY: `before` is the context this thread had.
    unsafe { SetThreadDpiAwarenessContext(before) };
}

fn assert_symbols_match_the_neutral_picture() {
    for (kind, open, rtl) in [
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
    ] {
        let localizer = localizer(rtl);
        let root = NodeId::root(Surface::Preferences);
        let mut node = TreeNode::new(root.child("symbol"), kind);
        if kind == NodeKind::Fold {
            node.state = NodeState::Checked(open);
        } else {
            node.symbol = Some(Symbol::Copy);
            node.layout.ink = Some(Role::Danger);
        }
        node.layout.size = SizeRule::Metric(Measure::BrandMarkSize);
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
    }
}
