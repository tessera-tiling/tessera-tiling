// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_ui::preview::artwork::{Artwork, Diagram, PaintedFrame, Playback, PreparedAnimation};
use tessera_ui::toolkit::{
    component::{Miniature, PreviewFrame},
    drawn::DrawnValues,
};

#[derive(PartialEq)]
pub(super) enum Content {
    Preview(PreviewFrame),
    Diagram(tessera_ui::preferences::diagram::DiagramGeometry, bool),
    Miniature(Miniature),
}

#[derive(PartialEq)]
pub(super) struct Key {
    pub content: Content,
    pub drawn: DrawnValues,
    pub dark: bool,
    pub high_contrast: bool,
    pub animated: bool,
    pub size: (u32, u32),
    pub logical_size: (u32, u32),
}

pub(super) enum Frames {
    Animated(PreparedAnimation),
    Still(PaintedFrame),
}
pub(super) struct PreviewCache {
    pub key: Key,
    pub frames: Frames,
}
impl PreviewCache {
    pub fn prepare(key: Key) -> Option<Self> {
        let frame = |playback| match &key.content {
            Content::Preview(frame) => frame.artwork(
                &key.drawn,
                key.dark,
                key.high_contrast,
                f64::from(key.logical_size.0),
                f64::from(key.logical_size.1),
                playback,
            ),
            Content::Miniature(mini) => mini.artwork(
                &key.drawn,
                key.dark,
                f64::from(key.logical_size.0),
                f64::from(key.logical_size.1),
            ),
            Content::Diagram(geometry, compact) => {
                Artwork::Diagram(Diagram::for_geometry(geometry, *compact)?).frame(
                    key.dark,
                    Some(tessera_ui::preview::preview_palette(&key.drawn, key.dark)),
                    None,
                    playback,
                )
            }
        };
        let frames = if key.animated {
            match PreparedAnimation::new(key.size.0, key.size.1, frame) {
                Some(prepared) => Frames::Animated(prepared),
                None => Frames::Still(frame(Playback::Still)?.paint(key.size.0, key.size.1)?),
            }
        } else {
            Frames::Still(frame(Playback::Still)?.paint(key.size.0, key.size.1)?)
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
