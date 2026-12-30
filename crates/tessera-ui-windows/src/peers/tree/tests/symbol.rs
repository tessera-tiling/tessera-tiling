// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_ui::toolkit::component::Tree;
use windows_reactor::test::{
    ComponentHost, ObjectType, PropertyId, PropertyValue, RecordingAdapter,
};
use windows_reactor::{Component, ComponentContext, ImageSource, View, ViewContext, component};

struct Page;
impl Component for Page {
    type Input = Tree;
    type Message = ();
    fn create(_: &Tree, _: &ComponentContext<Self>) -> Self {
        Self
    }
    fn view(&self, tree: &Tree, _: &mut ViewContext<Self>) -> View {
        crate::platform::recorded_tree(tree.clone())
    }
}

#[test]
fn symbol_nodes_draw_the_neutral_color_and_size() {
    let localizer = Localizer::with_locale("en");
    for (kind, open) in [
        (NodeKind::Button, false),
        (NodeKind::Link, false),
        (NodeKind::Note, false),
        (NodeKind::Info, false),
        (NodeKind::Diagram, false),
        (NodeKind::Card, false),
        (NodeKind::Banner, false),
        (NodeKind::Fold, false),
        (NodeKind::Fold, true),
    ] {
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
            false,
            f64::from(dpi) / 96.0,
            &WinUiTranslation::default(),
        );
        let size = context.artwork.size;
        let raster = node.symbol_picture(context).unwrap().raster().unwrap();
        let expected = EncodedImage::new(crate::preferences::svg::thumbnail_png(&raster).unwrap());
        let host = ComponentHost::mount(RecordingAdapter::new(), [component::<Page>("page", tree)]);
        let graph = host.runtime().graph();
        let images: Vec<_> = graph
            .objects()
            .filter(|&id| graph.kind(id) == Some(ObjectType::Image))
            .collect();
        assert_eq!(images.len(), 1, "{kind:?}");
        let properties = graph.properties(images[0]).unwrap();
        let property = |id| properties.iter().find(|p| p.id == id).map(|p| &p.value);
        assert_eq!(
            property(PropertyId::Width),
            Some(&PropertyValue::F64(size.0)),
            "{kind:?}"
        );
        assert_eq!(
            property(PropertyId::Height),
            Some(&PropertyValue::F64(size.1)),
            "{kind:?}"
        );
        assert_eq!(
            property(PropertyId::Source),
            Some(&PropertyValue::ImageSource(ImageSource::encoded(expected))),
            "{kind:?}"
        );
    }
}
