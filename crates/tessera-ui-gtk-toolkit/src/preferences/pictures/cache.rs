// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_ui::preferences::diagram::DiagramGeometry;
use tessera_ui::preview::artwork::{PaintedFrame, PictureContext, Playback, PreparedAnimation};
use tessera_ui::toolkit::{
    component::{Miniature, MonitorTopology, PreviewFrame},
    drawn::DrawnValues,
    factory::ResolvedNode,
    id::NodeId,
};

struct Key {
    id: NodeId,
    preview: Option<PreviewFrame>,
    miniature: Option<Miniature>,
    diagram: Option<DiagramGeometry>,
    topology: Option<MonitorTopology>,
    compact: bool,
    drawn: DrawnValues,
    context: PictureContext,
    size: (u32, u32),
    animated: bool,
}
impl Key {
    fn matches(
        &self,
        node: &ResolvedNode,
        compact: bool,
        context: PictureContext,
        size: (u32, u32),
        animated: bool,
    ) -> bool {
        self.id == node.id
            && self.preview == node.preview
            && self.miniature == node.miniature
            && self.diagram == node.diagram
            && self.topology == node.monitor_topology
            && self.compact == compact
            && self.drawn == *node.drawn
            && self.context == context
            && self.size == size
            && self.animated == animated
    }
}

enum Frames {
    Animated(PreparedAnimation),
    Still(PaintedFrame),
}
pub(super) struct PreviewCache {
    key: Key,
    frames: Frames,
}
impl PreviewCache {
    pub fn is_animation_fallback(&self) -> bool {
        self.key.animated && matches!(self.frames, Frames::Still(_))
    }
    pub fn matches(
        &self,
        node: &ResolvedNode,
        compact: bool,
        context: PictureContext,
        size: (u32, u32),
        animated: bool,
    ) -> bool {
        self.key.matches(node, compact, context, size, animated)
    }
    pub fn prepare(
        node: &ResolvedNode,
        compact: bool,
        context: PictureContext,
        size: (u32, u32),
        animated: bool,
    ) -> Option<Self> {
        let mut node = node.clone();
        node.compact = compact;
        let frame = |playback| {
            node.picture_artwork(PictureContext {
                playback,
                ..context
            })
        };
        let frames = if animated {
            match PreparedAnimation::new(size.0, size.1, frame) {
                Some(prepared) => Frames::Animated(prepared),
                None => Frames::Still(frame(Playback::Still)?.paint(size.0, size.1)?),
            }
        } else {
            Frames::Still(frame(Playback::Still)?.paint(size.0, size.1)?)
        };
        let key = Key {
            id: node.id.clone(),
            preview: node.preview,
            miniature: node.miniature.clone(),
            diagram: node.diagram.clone(),
            topology: node.monitor_topology.clone(),
            compact,
            drawn: *node.drawn,
            context,
            size,
            animated,
        };
        Some(Self { key, frames })
    }
    pub fn at(&self, time_ms: u32) -> &PaintedFrame {
        match &self.frames {
            Frames::Animated(frames) => frames.at(time_ms),
            Frames::Still(frame) => frame,
        }
    }
}
