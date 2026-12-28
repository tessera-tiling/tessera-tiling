// SPDX-License-Identifier: GPL-3.0-or-later
//! The WinUI 3 realization of a neutral tree: [`WinUiProfile`] says which Fluent control
//! draws each kind of node and [`WinUiTranslation`] gives each semantic name its Fluent
//! value. Structure, order, names and text all come from `tessera-ui`; nothing here
//! declares a layout or a string. Pure, so it is tested on every host: the reactor that
//! owns the real controls lives under `native/winui/`.

use tessera_i18n::Localizer;
use tessera_ui::NativeTrayBackend;
use tessera_ui::notification::{
    NativeNotificationBackend, NotificationAvailability, NotificationError,
};
use tessera_ui::toolkit::component::{NodeKind, Tree};
use tessera_ui::toolkit::factory::{ResolvedNode, ToolkitFactory};
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::TranslationTable;
use tessera_ui::toolkit::peers::{
    BoardPeer, CardPeer, DiagramPeer, DialogPeer, ListPeer, Peer, SearchPeer, ShortcutRecorderPeer,
    ToastPeer, WindowPeer,
};
use tessera_ui::tray::{TrayActionCallback, TrayAvailability, TrayError, TrayIcon};

mod dialog;
mod services;
use crate::profile::{WinUiProfile, WinUiTranslation};
pub use dialog::*;

/// The peer of one node: the Fluent control class that draws it and the open state of a
/// window or dialog. The tray, the HUD and the notices stay Win32 until the reactor's
/// message loop serves them, so those roles answer as unavailable.
#[derive(Clone, Debug)]
pub struct WinUiPeer {
    kind: NodeKind,
    open: bool,
    accessible_name: Option<String>,
    enabled: bool,
    drawn_svg: Option<String>,
    drawn_monitors: Vec<NodeId>,
}

impl WinUiPeer {
    fn from_node(node: &ResolvedNode) -> Self {
        let mut peer = Self {
            kind: node.kind,
            open: false,
            accessible_name: None,
            enabled: node.enabled,
            drawn_svg: None,
            drawn_monitors: Vec::new(),
        };
        peer.apply_node(node, tessera_ui_platform_windows::preview_accent());
        peer
    }

    fn apply_node(&mut self, node: &ResolvedNode, accent: tessera_ui::preview::PreviewColor) {
        self.kind = node.kind;
        self.accessible_name = if node.decorative {
            None
        } else {
            node.accessible_name.clone().or_else(|| node.text.clone())
        };
        self.enabled = node.enabled;
        self.paint_with_accent(node, accent);
    }

    /// The class of the control this peer stands for.
    pub const fn control(&self) -> &'static str {
        WinUiProfile::control(self.kind)
    }

    pub const fn kind(&self) -> NodeKind {
        self.kind
    }

    pub fn accessible_name(&self) -> Option<&str> {
        self.accessible_name.as_deref()
    }

    pub const fn enabled(&self) -> bool {
        self.enabled
    }

    pub fn drawn_svg(&self) -> Option<&str> {
        self.drawn_svg.as_deref()
    }

    pub fn drawn_monitors(&self) -> &[NodeId] {
        &self.drawn_monitors
    }

    pub fn paint_with_accent(
        &mut self,
        node: &ResolvedNode,
        accent: tessera_ui::preview::PreviewColor,
    ) {
        use tessera_ui::EnvironmentAppearance as _;
        use tessera_ui::preferences::diagram::DiagramGeometry;
        use tessera_ui::toolkit::names::Measure;
        let drawn = (*node.drawn).with_accent(accent);
        let scheme =
            tessera_ui_platform_windows::WindowsEnvironmentAppearance::default().color_scheme();
        self.drawn_svg = if node.miniature.is_some() {
            let (width, height) = tessera_ui::preview::window_miniature_size(
                node.position,
                node.preview.as_ref(),
                &WinUiTranslation::default(),
            );
            let mut resolved = node.clone();
            resolved.drawn = std::rc::Rc::new(drawn);
            resolved
                .picture_artwork(tessera_ui::preview::artwork::PictureContext {
                    dark: scheme == tessera_ui::toolkit::names::ColorScheme::Dark,
                    high_contrast: false,
                    size: (width, height),
                    playback: tessera_ui::preview::artwork::Playback::Still,
                })
                .map(|frame| frame.into_svg())
        } else if let Some(frame) = &node.preview {
            let width = frame.cap_width.unwrap_or_else(|| {
                f64::from(WinUiTranslation::default().metric(Measure::PageColumnMaxWidth))
            });
            let height = width * frame.aspect;
            crate::preferences::svg::preview_svg(frame, &drawn, scheme, width, height)
        } else if let Some(geometry) = &node.diagram {
            let width = f64::from(DiagramGeometry::ROW_COLUMN_WIDTH);
            let height = width * f64::from(geometry.height) / f64::from(geometry.width);
            let mut resolved = node.clone();
            resolved.drawn = std::rc::Rc::new(drawn);
            resolved
                .picture_artwork(tessera_ui::preview::artwork::PictureContext {
                    dark: scheme == tessera_ui::toolkit::names::ColorScheme::Dark,
                    high_contrast: false,
                    size: (width, height),
                    playback: tessera_ui::preview::artwork::Playback::Still,
                })
                .map(|frame| frame.into_svg())
        } else {
            None
        };
        self.drawn_monitors = node
            .monitor_topology
            .as_ref()
            .map(|topology| {
                topology
                    .monitors
                    .iter()
                    .map(|monitor| node.id.keyed("monitor", monitor.id.to_string()))
                    .collect()
            })
            .unwrap_or_default();
    }
}

impl Peer for WinUiPeer {
    fn update(&mut self, node: &ResolvedNode) {
        self.apply_node(node, tessera_ui_platform_windows::preview_accent());
    }

    fn move_to(&mut self, _index: usize) {}

    fn remove(&mut self) {
        self.open = false;
    }
}

impl WindowPeer for WinUiPeer {
    fn present(&mut self) {
        self.open = true;
    }

    fn close(&mut self) {
        self.open = false;
    }
}

impl ListPeer for WinUiPeer {
    fn scroll_to(&mut self, _row: &NodeId) {}
}

impl CardPeer for WinUiPeer {}
impl BoardPeer for WinUiPeer {}
impl DiagramPeer for WinUiPeer {}

impl DialogPeer for WinUiPeer {
    fn present(&mut self) {
        self.open = true;
    }

    fn close(&mut self) {
        self.open = false;
    }

    fn is_open(&self) -> bool {
        self.open
    }
}

impl ToastPeer for WinUiPeer {
    fn dismiss(&mut self) {
        self.open = false;
    }
}

impl ShortcutRecorderPeer for WinUiPeer {
    fn cancel(&mut self) {}
}

impl SearchPeer for WinUiPeer {
    fn focus(&mut self) {}
}

/// The factory of the WinUI 3 provider: every kind of node becomes a [`WinUiPeer`].
#[derive(Clone, Copy, Debug, Default)]
pub struct WinUiToolkitFactory;

macro_rules! winui_methods {
    ($($method:ident => $peer:ident),* $(,)?) => {
        $(fn $method(&mut self, node: &ResolvedNode) -> Self::$peer {
            WinUiPeer::from_node(node)
        })*
    };
}

impl ToolkitFactory for WinUiToolkitFactory {
    type Control = WinUiPeer;
    type Window = WinUiPeer;
    type List = WinUiPeer;
    type Card = WinUiPeer;
    type Board = WinUiPeer;
    type Dialog = WinUiDialogPeer;
    type Toast = WinUiPeer;
    type ShortcutRecorder = WinUiPeer;
    type Search = WinUiPeer;
    type Diagram = WinUiPeer;
    type Hud = WinUiPeer;
    type Tray = WinUiPeer;
    type Notifier = WinUiPeer;

    fn dialog(&mut self, node: &ResolvedNode) -> Self::Dialog {
        WinUiDialogPeer::Dialog(WinUiPeer::from_node(node))
    }

    fn question(&mut self, node: &ResolvedNode) -> Self::Dialog {
        WinUiDialogPeer::Dialog(WinUiPeer::from_node(node))
    }

    fn sheet(&mut self, node: &ResolvedNode) -> Self::Dialog {
        WinUiDialogPeer::Sheet(WinUiSheetPeer::from_node(node))
    }

    fn secondary_surface(&mut self, node: &ResolvedNode) -> Self::Dialog {
        WinUiDialogPeer::Dialog(WinUiPeer::from_node(node))
    }

    winui_methods! {
        window => Window,
        header => Control,
        footer => Control,
        sidebar => Control,
        nav_item => Control,
        search => Search,
        page => Control,
        group => Control,
        fold => Control,
        card => Card,
        list => List,
        list_row => Control,
        chip => Control,
        diagram => Diagram,
        preview => Diagram,
        switch => Control,
        choice => Control,
        radio => Control,
        entry => Control,
        number => Control,
        color => Control,
        button => Control,
        menu_button => Control,
        link => Control,
        note => Control,
        field_button => Control,
        feedback => Control,
        info => Control,
        banner => Control,
        table => Control,
        toast => Toast,
        hud => Hud,
        tray_menu => Tray,
        menu_item => Control,
        notification => Notifier,
        shortcut_recorder => ShortcutRecorder,
        area_board => Board,
        search_popup => Search,
        text_field => Control,
        separator => Control,
    }
}

impl tessera_ui::toolkit::factory::ResponsiveFactory for WinUiToolkitFactory {
    // No stored compact mode: peers cache no compact-dependent native state (as Qt/macOS).
    // The window carries the core-resolved form per render (`WindowSpec::is_compact`) and
    // `tree` hides what the core's `shown` rule hides from that form.
    fn set_compact(&self, _compact: bool) {}

    fn show_miniatures(&self, _tree: &tessera_ui::toolkit::component::Tree) {}
}

#[cfg(test)]
mod tests;
#[cfg(windows)]
pub(crate) mod tree;

#[test]
fn broken_configuration_only_the_source_line_uses_a_fixed_pitch_font() {
    use tessera_ui::toolkit::design_values::DesignValues;
    let tree = tessera_ui_test_support::conformance::broken_configuration_tree();
    let lines = &tree.root().children[0].children;
    assert_eq!(
        lines
            .iter()
            .filter_map(|n| DesignValues::windows_banner_font(n.look))
            .collect::<Vec<_>>(),
        ["Consolas"]
    );
    assert_eq!(
        DesignValues::windows_banner_font(lines[3].look),
        Some("Consolas")
    );
}

/// Preserve the button role. A preset chip outside a segment remains a press button.
fn toggle_state(
    kind: NodeKind,
    segmented: bool,
    state: &tessera_ui::toolkit::component::NodeState,
) -> Option<bool> {
    use tessera_ui::toolkit::component::NodeState;
    match (kind, state) {
        (NodeKind::Fold, NodeState::Checked(open)) => Some(*open),
        (NodeKind::Chip, NodeState::Checked(active)) if segmented => Some(*active),
        _ => None,
    }
}
