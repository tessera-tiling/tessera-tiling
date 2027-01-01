// SPDX-License-Identifier: GPL-3.0-or-later
//! Approved optical artwork and neutral frames for renderers without SVG animation.
use super::{PreviewColor, PreviewPalette, PreviewRect};
use crate::thumbnail::Thumbnail;
use crate::toolkit::{
    app_glyph::AppGlyph,
    component::{Level, Symbol},
};
use crate::{SectionId, preferences::diagram::RowDiagram};
use resvg::{tiny_skia, usvg};
use std::borrow::Cow;
use tessera_core::layout::LayoutId;

mod consumers;
mod labels;
pub use labels::ArtworkLabel;
mod live;
mod motion;
mod node;
mod player;
pub use player::{PictureAction, PictureEvent, PicturePlayer, PictureSpec};
mod paths;
mod prepared;
pub use prepared::{PREPARED_BYTES_LIMIT, PaintedFrame, PreparedAnimation, PreparedSwap};
mod work;
pub use work::{
    PictureBudget, PictureBudgetRequest, PictureBudgetWait, PictureCancellation, PictureQueue,
    PictureReservation, picture_preparation_bytes, png_rgba_bound,
};
mod plates;
mod symbol;
pub use motion::{PASS_MS, Playback, comparison_miniatures, swap_frames};
pub use node::{ArtworkContext, PictureContext, PictureSource};
pub use symbol::{SymbolPicture, SymbolPictureContext, SymbolPictureKey, SymbolPictureSource};
#[cfg(test)]
mod tests;

#[cfg(test)]
static FILES: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/artwork.rs"));
const WIDTHS: [u32; 9] = [30, 38, 64, 83, 86, 101, 130, 160, 320];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Diagram {
    Focus,
    Warp,
    Swap,
    Resize,
    Pro,
    ProApp,
    Welcome,
    Spacing,
    SpacingSmall,
    SpacingPanel,
    SpacingPanelSmall,
    SwapNotice,
    Monitors,
}

impl Diagram {
    /// Resolve a declared diagram to approved artwork without toolkit-side matching.
    pub fn for_geometry(
        geometry: &crate::preferences::diagram::DiagramGeometry,
        compact: bool,
    ) -> Option<Self> {
        if *geometry == crate::preferences::diagram::pro_tiles() {
            return Some(if compact { Self::ProApp } else { Self::Pro });
        }
        [
            RowDiagram::PointerFollowsFocus,
            RowDiagram::FocusFollowsPointer,
            RowDiagram::SwapOnDrag,
            RowDiagram::ResizeOnDrag,
        ]
        .into_iter()
        .find(|row| row.geometry() == *geometry)
        .map(Self::from)
    }
}

impl From<RowDiagram> for Diagram {
    fn from(row: RowDiagram) -> Self {
        match row {
            RowDiagram::PointerFollowsFocus => Self::Warp,
            RowDiagram::FocusFollowsPointer => Self::Focus,
            RowDiagram::SwapOnDrag => Self::Swap,
            RowDiagram::ResizeOnDrag => Self::Resize,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Artwork {
    Layout(LayoutId, u32),
    Fullscreen,
    Diagram(Diagram),
    Icon(&'static str),
    Status(&'static str),
    Brand { size: u32, active: bool },
}

impl Artwork {
    /// Native and extension-owned symbols without a shared asset stay with their owner.
    pub fn symbol(symbol: Symbol, narrow_grip: bool) -> Option<Self> {
        use Symbol as S;
        Some(Self::Icon(match symbol {
            S::Copy => "copy",
            S::StatusUnknown | S::Level(Level::Info) => "information",
            S::StatusGranted | S::Level(Level::Success) => "ok",
            S::StatusDenied => "fail",
            S::StatusRevoked => "block",
            S::Warning | S::Level(Level::Warning) => "warning",
            S::Level(Level::Failure) => "error",
            S::Section(section) => match section {
                SectionId::Application => "application",
                SectionId::Session => "areas",
                SectionId::Layouts => "layouts",
                SectionId::Rules => "rules",
                SectionId::Spacing => "spacing",
                SectionId::Shortcuts => "shortcuts",
                SectionId::Mouse => "mouse",
                SectionId::About => "about",
                SectionId::Contributed(_) => section.id(),
            },
            S::Application(app) => match app {
                AppGlyph::Browser => "browser",
                AppGlyph::Terminal => "terminal",
                AppGlyph::Editor => "editor",
                AppGlyph::Calculator => "calculator",
                AppGlyph::Folder => "folder",
                AppGlyph::Music => "music",
                AppGlyph::Window => "window",
            },
            S::Permission => "window",
            S::Disclosure => "right",
            S::Remove => "trash",
            S::Monitor => "monitor",
            S::Plus => "plus",
            S::Edit => "edit",
            S::Target => "target",
            S::Grip if narrow_grip => "grip-narrow",
            S::Grip => "grip",
            S::MoveEarlier => "up",
            S::MoveLater => "down",
            S::Search => "search",
            S::Clear => "close",
            S::Notice => "bell",
            S::BrandMark | S::OwnApplication => {
                return Some(Self::Brand {
                    size: 64,
                    active: true,
                });
            }
            S::BenefitArrange | S::BenefitNoRecording | S::BenefitLocal | S::Regex => return None,
        }))
    }

    pub fn source(self, dark: bool) -> Option<&'static str> {
        let theme = "light";
        let key = match self {
            Self::Layout(layout, width) => {
                let optical = WIDTHS.into_iter().min_by_key(|w| w.abs_diff(width))?;
                format!(
                    "{theme}/layouts/{optical}/{}",
                    crate::preferences::layout_preview_slug(layout)
                )
            }
            Self::Fullscreen => format!("{theme}/layouts/101/fullscreen"),
            Self::Icon(id) => format!("{theme}/icons/{id}"),
            Self::Status(id) => format!("{theme}/status/{id}"),
            Self::Brand { size, active } => {
                if size > 32 {
                    format!("{theme}/brand/vitral")
                } else {
                    let state = if active { "compact" } else { "disabled" };
                    let optical = [14u32, 16, 18, 24, 32]
                        .into_iter()
                        .min_by_key(|w| w.abs_diff(size))?;
                    format!("{theme}/brand/{state}-{optical}")
                }
            }
            Self::Diagram(id) => {
                let name = match id {
                    Diagram::Focus => "focus",
                    Diagram::Warp => "warp",
                    Diagram::Swap => "swap",
                    Diagram::Resize => "resize",
                    Diagram::Pro => "pro",
                    Diagram::ProApp => "pro-app",
                    Diagram::Welcome => "welcome",
                    Diagram::Spacing => "spacing",
                    Diagram::SpacingSmall => "spacing-small",
                    Diagram::SpacingPanel => "spacing-panel",
                    Diagram::SpacingPanelSmall => "spacing-panel-small",
                    Diagram::SwapNotice => "swap-notice",
                    Diagram::Monitors => "monitors",
                };
                format!("{theme}/diagrams/{name}")
            }
        };
        plates::source(&key[6..], dark)
    }

    /// Each request is independent. Replacing an image never carries a clock or palette over.
    pub fn frame(
        self,
        dark: bool,
        palette: Option<&PreviewPalette>,
        ink: Option<PreviewColor>,
        playback: Playback,
    ) -> Option<Frame> {
        let source = self.source(dark)?;
        let playback = if self == Self::Diagram(Diagram::SwapNotice) {
            Playback::Still
        } else {
            playback
        };
        let mut svg = motion::sample(source, playback)?;
        match self {
            Self::Icon("information" | "warn" | "warning" | "ok" | "error" | "fail" | "block")
            | Self::Status(_)
            | Self::Brand { .. } => {}
            Self::Icon(_) => {
                if let Some(color) = ink {
                    svg = Cow::Owned(
                        svg.replace(if dark { "#f1f3f5" } else { "#2e3436" }, &color.hex()),
                    );
                }
            }
            _ => {
                if let Some(palette) = palette {
                    svg = Cow::Owned(live::tint(&svg, dark, palette));
                }
            }
        }
        let mut frame = Frame::still(svg);
        if let Playback::At(ms) = playback {
            let duration = motion::duration(source);
            if ms < duration {
                frame.duration_ms = duration;
            }
        }
        Some(frame)
    }
}

fn configure_font_fallbacks(db: &mut usvg::fontdb::Database) {
    use usvg::fontdb::{Family, Query};
    const PREFERRED: [&str; 4] = ["DejaVu Sans", "Noto Sans", "Liberation Sans", "Arial"];
    let family = db
        .faces()
        .filter_map(|face| face.families.first().map(|(name, _)| name))
        .min_by(|a, b| {
            let rank = |name: &str| {
                PREFERRED
                    .iter()
                    .position(|preferred| *preferred == name)
                    .unwrap_or(usize::MAX)
            };
            rank(a).cmp(&rank(b)).then_with(|| a.cmp(b))
        })
        .cloned();
    if let Some(family) = family {
        if db
            .query(&Query {
                families: &[Family::SansSerif],
                ..Default::default()
            })
            .is_none()
        {
            db.set_sans_serif_family(&family);
        }
        if db
            .query(&Query {
                families: &[Family::Serif],
                ..Default::default()
            })
            .is_none()
        {
            db.set_serif_family(&family);
        }
    }
}

/// The thread that scanned the system fonts, and the one [`load_artwork_fonts`] started.
#[cfg(test)]
pub(crate) static FONT_SCAN: std::sync::OnceLock<std::thread::ThreadId> =
    std::sync::OnceLock::new();
#[cfg(test)]
pub(crate) static FONT_PRELOAD: std::sync::Mutex<Option<std::thread::JoinHandle<()>>> =
    std::sync::Mutex::new(None);

#[cfg(debug_assertions)]
static FONT_SCAN_GATE: std::sync::Mutex<Option<std::sync::mpsc::Receiver<()>>> =
    std::sync::Mutex::new(None);

/// Holds the font scan of this process, which must not have started: a message lets it go on,
/// and a dropped sender makes it panic.
#[cfg(debug_assertions)]
#[doc(hidden)]
#[must_use]
pub fn gate_font_scan_for_test() -> std::sync::mpsc::Sender<()> {
    let (release, gate) = std::sync::mpsc::channel();
    *FONT_SCAN_GATE.lock().expect("the font scan gate") = Some(gate);
    release
}

static RASTERIZATIONS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// SVG parses and rasterizations this process has done; each one is both. Playback tests
/// read it to prove that presenting a prepared frame does no such work.
#[doc(hidden)]
#[must_use]
pub fn rasterizations() -> u64 {
    RASTERIZATIONS.load(std::sync::atomic::Ordering::Relaxed)
}

fn artwork_fonts() -> &'static usvg::FontdbResolver {
    static FONTS: std::sync::LazyLock<usvg::FontdbResolver> = std::sync::LazyLock::new(|| {
        usvg::FontdbResolver::new(|| {
            let mut db = usvg::fontdb::Database::new();
            #[cfg(test)]
            let _ = FONT_SCAN.set(std::thread::current().id());
            #[cfg(debug_assertions)]
            {
                let gate = FONT_SCAN_GATE.lock().expect("the font scan gate").take();
                if let Some(gate) = gate {
                    gate.recv().expect("the test lets the font scan go on");
                }
            }
            db.load_system_fonts();
            configure_font_fallbacks(&mut db);
            db
        })
    });
    &FONTS
}

/// Where the scan that [`load_artwork_fonts`] starts stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FontScan {
    /// Nobody scans ahead: the first picture with a letter scans by itself.
    NotStarted,
    Running,
    /// The fonts can be used.
    Ended,
    /// The fonts can never be used: a resolver whose load panicked panics at each use.
    Failed,
}

static FONT_SCAN_STATE: std::sync::Mutex<FontScan> = std::sync::Mutex::new(FontScan::NotStarted);

impl FontScan {
    fn now() -> Self {
        *FONT_SCAN_STATE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn set(self) {
        *FONT_SCAN_STATE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = self;
    }
}

/// Scans the system fonts ahead of the pictures, once, off the picture worker: the scan takes
/// hundreds of milliseconds, and the first picture with a letter would hold every one behind it.
pub(crate) fn load_artwork_fonts() {
    static LOAD: std::sync::Once = std::sync::Once::new();
    LOAD.call_once(|| scan_fonts(|scan| std::thread::Builder::new().spawn(scan)));
}

fn scan_fonts(
    spawn: impl FnOnce(Box<dyn FnOnce() + Send>) -> std::io::Result<std::thread::JoinHandle<()>>,
) {
    /// Ends the scan, also when it panics.
    struct Scan;
    impl Drop for Scan {
        fn drop(&mut self) {
            if std::thread::panicking() {
                FontScan::Failed.set();
            } else {
                FontScan::Ended.set();
            }
        }
    }
    FontScan::Running.set();
    let started = spawn(Box::new(|| {
        let _scan = Scan;
        Frame::raster_svg(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1 1"><text font-family="sans-serif" font-size="1">a</text></svg>"#,
            1,
            1,
        );
    }));
    match started {
        Ok(_scan) => {
            #[cfg(test)]
            {
                *FONT_PRELOAD.lock().expect("the preload lock") = Some(_scan);
            }
        }
        Err(error) => {
            FontScan::NotStarted.set();
            tracing::warn!(%error, "the artwork fonts are not scanned ahead");
        }
    }
}

/// Draws `svg`, centred and fitted, over what `pixels` already holds.
fn draw(svg: &str, pixels: &mut tiny_skia::Pixmap) -> Option<()> {
    RASTERIZATIONS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let resolvers = usvg::Resolvers {
        font: artwork_fonts(),
        ..Default::default()
    };
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default(), &resolvers).ok()?;
    let (width, height) = (pixels.width() as f32, pixels.height() as f32);
    let factor = (width / tree.size().width()).min(height / tree.size().height());
    let left = (width - tree.size().width() * factor) / 2.;
    let top = (height - tree.size().height() * factor) / 2.;
    let transform = tiny_skia::Transform::from_row(factor, 0., 0., factor, left, top);
    resvg::render(&tree, transform, &mut pixels.as_mut());
    Some(())
}

/// Splits a sampled live picture into its canvas and everything drawn over it.
fn split_canvas(svg: &str) -> Option<(String, String)> {
    // Only the sampled live picture writes `width` first.
    let start = svg.find(r#"<rect class="canvas" width=""#)?;
    let end = start + svg[start..].find("/>")? + 2;
    Some((
        [&svg[..end], "</g></svg>"].concat(),
        [&svg[..start], &svg[end..]].concat(),
    ))
}

const KEPT_CANVASES: usize = 4;

static CANVASES: std::sync::Mutex<Vec<(String, tiny_skia::Pixmap)>> =
    std::sync::Mutex::new(Vec::new());

/// The canvas is the same in every frame of a picture and costs an opacity layer of its whole
/// size, so the few last drawn are kept.
fn canvas_pixels(svg: String, width: u32, height: u32) -> Option<tiny_skia::Pixmap> {
    let kept = |(key, pixels): &&(String, tiny_skia::Pixmap)| {
        *key == svg && pixels.width() == width && pixels.height() == height
    };
    let lock = || {
        CANVASES
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    };
    if let Some((_, pixels)) = lock().iter().find(kept) {
        return Some(pixels.clone());
    }
    let mut pixels = tiny_skia::Pixmap::new(width, height)?;
    draw(&svg, &mut pixels)?;
    let mut canvases = lock();
    if canvases.len() == KEPT_CANVASES {
        canvases.remove(0);
    }
    canvases.push((svg, pixels.clone()));
    Some(pixels)
}

/// A complete, script-free image for the current instant.
#[derive(Debug, Clone)]
pub struct Frame {
    svg: Cow<'static, str>,
    pub view_box: (f64, f64),
    pub duration_ms: u32,
    pub loop_ms: u32,
    pub frame_ms: u32,
    /// The letters are left out because their fonts are still being read.
    pub letters_pending: bool,
}
impl Frame {
    pub(crate) fn still(svg: Cow<'static, str>) -> Self {
        let mut values = svg
            .split_once("viewBox=\"")
            .expect("approved viewBox")
            .1
            .split_once('"')
            .unwrap()
            .0
            .split_whitespace()
            .skip(2)
            .map(|n| n.parse().unwrap());
        let view_box = (values.next().unwrap(), values.next().unwrap());
        Self {
            svg,
            view_box,
            duration_ms: 0,
            loop_ms: 0,
            frame_ms: super::plan::FRAME_MS,
            letters_pending: false,
        }
    }

    /// Leaves the letters out when their fonts cannot be used now, so that no worker waits for them.
    fn without_unreadable_letters(mut self) -> Self {
        let scan = FontScan::now();
        if !matches!(scan, FontScan::Running | FontScan::Failed) || !self.svg.contains("<text ") {
            return self;
        }
        let mut pieces = self.svg.split("<text ");
        let mut svg = pieces.next().unwrap_or_default().to_owned();
        for piece in pieces {
            svg.push_str(piece.split_once("</text>").map_or("", |(_, rest)| rest));
        }
        self.svg = svg.into();
        self.letters_pending = scan == FontScan::Running;
        self
    }

    pub fn into_svg(self) -> String {
        self.svg.into_owned()
    }
    pub fn svg(&self) -> &str {
        &self.svg
    }
    /// Straight-alpha artwork, including text, in SVG document order.
    pub fn raster(&self, width: u32, height: u32) -> Option<Thumbnail> {
        Self::raster_svg(&self.svg, width, height)
    }

    /// Rasterizes an already sampled artwork SVG with the same renderer as a frame.
    pub fn raster_svg(svg: &str, width: u32, height: u32) -> Option<Thumbnail> {
        let pixels = match split_canvas(svg) {
            Some((canvas, rest)) => {
                let mut pixels = canvas_pixels(canvas, width, height)?;
                draw(&rest, &mut pixels)?;
                pixels
            }
            None => {
                let mut pixels = tiny_skia::Pixmap::new(width, height)?;
                draw(svg, &mut pixels)?;
                pixels
            }
        };
        let mut rgba = pixels.take();
        for pixel in rgba.as_chunks_mut::<4>().0 {
            let a = u16::from(pixel[3]);
            if a != 0 && a != 255 {
                for c in &mut pixel[..3] {
                    *c = ((u16::from(*c) * 255 + a / 2) / a) as u8;
                }
            }
        }
        Some(Thumbnail {
            width: width as usize,
            height: height as usize,
            rgba,
        })
    }
}
