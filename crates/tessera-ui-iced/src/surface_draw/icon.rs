// SPDX-License-Identifier: GPL-3.0-or-later
//! The shipped icon of a section, drawn on a canvas in the text colour of its row. An SVG renderer
//! would add 27 packages for one icon.

use iced::widget::canvas::{self, Canvas, Frame, Path};
use iced::{Element, Point, Rectangle, Renderer, Theme, mouse};

use super::BODY;

/// What stands before the label of a navigation row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum TabIcon {
    Glyph(&'static str),
    Svg(&'static [u8]),
}

/// The last raster drawn: its key, the image, and its logical width and height.
type Painted = (
    tessera_ui::preview::artwork::SymbolPictureKey,
    iced::widget::image::Handle,
    f32,
    f32,
);

#[derive(Clone, Debug)]
pub(crate) struct NeutralSymbol {
    source: tessera_ui::preview::artwork::SymbolPictureSource,
    design: tessera_ui::Design,
    rtl: bool,
    /// The logical width it takes.
    pub(super) width: f32,
    key: tessera_ui::preview::artwork::SymbolPictureKey,
    cache: std::sync::Arc<std::sync::Mutex<Option<Painted>>>,
}

#[cfg(test)]
thread_local! {
    /// Stands for the session's contrast setting, which a test cannot change.
    pub(crate) static HIGH_CONTRAST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn high_contrast() -> bool {
    #[cfg(test)]
    if HIGH_CONTRAST.get() {
        return true;
    }
    crate::platform::prefers_high_contrast()
}

/// The roles as the active theme resolves them.
pub(super) struct Palette;
impl tessera_ui::toolkit::names::ThemePalette for Palette {
    fn color(
        &self,
        role: tessera_ui::toolkit::names::Color,
        scheme: tessera_ui::toolkit::names::ColorScheme,
    ) -> tessera_ui::hud::HudColor {
        let [red, green, blue, _] = super::role(role, scheme.is_dark()).into_rgba8();
        tessera_ui::hud::HudColor {
            red,
            green,
            blue,
            alpha_percent: 100,
        }
    }
}

impl NeutralSymbol {
    pub(crate) fn new(
        node: &tessera_ui::toolkit::factory::ResolvedNode,
        design: tessera_ui::Design,
        rtl: bool,
    ) -> Option<Self> {
        let mut node = std::borrow::Cow::Borrowed(node);
        let drawn = node.symbol.map(|symbol| symbol.without_native_icons());
        if drawn != node.symbol {
            node.to_mut().symbol = drawn;
        }
        let source = tessera_ui::preview::artwork::SymbolPictureSource::of(&node);
        let picture = source.picture(
            &Palette,
            tessera_ui::toolkit::names::ColorScheme::Light,
            false,
            design,
            rtl,
            1.0,
            &tessera_ui_tables::iced::IcedTable,
        )?;
        Some(Self {
            source,
            design,
            rtl,
            width: picture.size().0 as f32,
            key: picture.key,
            cache: Default::default(),
        })
    }

    pub(crate) fn element<M: 'static>(&self, dark: bool, scale: f32) -> Element<'static, M> {
        self.element_with_opacity(dark, scale, 1.0)
    }

    pub(crate) fn element_with_opacity<M: 'static>(
        &self,
        dark: bool,
        scale: f32,
        opacity: f32,
    ) -> Element<'static, M> {
        let scheme = if dark {
            tessera_ui::toolkit::names::ColorScheme::Dark
        } else {
            tessera_ui::toolkit::names::ColorScheme::Light
        };
        let Some(picture) = self.source.picture(
            &Palette,
            scheme,
            high_contrast(),
            self.design,
            self.rtl,
            f64::from(scale),
            &tessera_ui_tables::iced::IcedTable,
        ) else {
            return iced::widget::Space::new().into();
        };
        let mut cache = self.cache.lock().unwrap();
        if cache.as_ref().is_none_or(|(key, ..)| *key != picture.key) {
            let Some(pixels) = picture.raster() else {
                return iced::widget::Space::new().into();
            };
            let width = pixels.width as f32 / scale;
            let height = pixels.height as f32 / scale;
            let image = iced::widget::image::Handle::from_rgba(
                pixels.width as u32,
                pixels.height as u32,
                pixels.rgba,
            );
            *cache = Some((picture.key, image, width, height));
        }
        let (_, image, width, height) = cache.as_ref().unwrap();
        iced::widget::image(image.clone())
            .width(*width)
            .height(*height)
            .opacity(opacity)
            .into()
    }
}

impl PartialEq for NeutralSymbol {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}

/// The side of the grid that the shipped icons are drawn on.
const GRID: f32 = 24.0;
/// The straight pieces of one arc: under a tenth of a pixel from the curve at the size of an icon.
const PIECES: u8 = 12;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Move(Point),
    Line(Point),
    Close,
}

/// The outline of the one path in `svg`; `None` for a command that no shipped icon uses.
/// shortcut: reads absolute M, L, Z and circular A of at most half a turn, separated by spaces;
/// take an SVG renderer when an icon needs more.
fn outline(svg: &[u8]) -> Option<Vec<Step>> {
    let data = std::str::from_utf8(svg).ok()?.split_once(" d=\"")?.1;
    let mut words = data.split_once('"')?.0.split_ascii_whitespace();
    let mut steps = Vec::new();
    let mut at = Point::ORIGIN;
    while let Some(command) = words.next() {
        let mut number = || words.next()?.parse::<f32>().ok();
        match command {
            "M" => {
                at = Point::new(number()?, number()?);
                steps.push(Step::Move(at));
            }
            "L" => {
                at = Point::new(number()?, number()?);
                steps.push(Step::Line(at));
            }
            "A" => {
                let radius = number()?;
                if number()? != radius || number()? != 0.0 || number()? != 0.0 {
                    return None;
                }
                let clockwise = number()? != 0.0;
                let end = Point::new(number()?, number()?);
                steps.extend(arc(at, end, radius, clockwise));
                at = end;
            }
            "Z" => steps.push(Step::Close),
            _ => return None,
        }
    }
    (!steps.is_empty()).then_some(steps)
}

/// The arc of at most half a turn from `from` to `to`, as straight pieces.
fn arc(from: Point, to: Point, radius: f32, clockwise: bool) -> impl Iterator<Item = Step> {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let chord = dx.hypot(dy);
    let side = if clockwise { 1.0 } else { -1.0 };
    let rise = side * (radius * radius - chord * chord / 4.0).max(0.0).sqrt() / chord;
    let center = Point::new(
        (from.x + to.x) / 2.0 - dy * rise,
        (from.y + to.y) / 2.0 + dx * rise,
    );
    let start = (from.y - center.y).atan2(from.x - center.x);
    let turn = side * 2.0 * (chord / (2.0 * radius)).min(1.0).asin();
    (1..=PIECES).map(move |piece| {
        let angle = start + turn * f32::from(piece) / f32::from(PIECES);
        Step::Line(Point::new(
            center.x + radius * angle.cos(),
            center.y + radius * angle.sin(),
        ))
    })
}

/// `svg` in the text colour of the navigation row it stands in, as large as the text.
pub(super) fn drawn<M: 'static>(
    svg: &'static [u8],
    open: bool,
    dark: bool,
    ink: Option<iced::Color>,
) -> Element<'static, M> {
    Canvas::new(SectionIcon {
        svg,
        open,
        dark,
        ink,
    })
    .width(BODY)
    .height(BODY)
    .into()
}

struct SectionIcon {
    ink: Option<iced::Color>,
    svg: &'static [u8],
    open: bool,
    dark: bool,
}

impl<Message> canvas::Program<Message> for SectionIcon {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        if let Some(steps) = outline(self.svg) {
            let path = Path::new(|path| {
                for step in steps {
                    match step {
                        Step::Move(to) => path.move_to(to),
                        Step::Line(to) => path.line_to(to),
                        Step::Close => path.close(),
                    }
                }
            });
            let row = super::tab_style(
                theme,
                iced::widget::button::Status::Active,
                self.open,
                self.dark,
            );
            frame.scale(bounds.width / GRID);
            frame.fill(&path, self.ink.unwrap_or(row.text_color));
        }
        vec![frame.into_geometry()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn points(d: &str) -> Vec<Point> {
        outline(format!("<svg><path d=\"{d}\"/></svg>").as_bytes())
            .expect("a known path")
            .into_iter()
            .filter_map(|step| match step {
                Step::Move(at) | Step::Line(at) => Some(at),
                Step::Close => None,
            })
            .collect()
    }

    /// The middle of the arc tells the side it bends to: y grows downwards.
    #[rstest::rstest]
    #[case::half_turn_clockwise("M 0 0 A 2 2 0 0 1 4 0", Point::new(2.0, -2.0), Point::new(4.0, 0.0))]
    #[case::half_turn_back("M 0 0 A 2 2 0 0 0 4 0", Point::new(2.0, 2.0), Point::new(4.0, 0.0))]
    #[case::corner(
        "M 0 0 A 1 1 0 0 1 1 1",
        Point::new(0.707, 0.293),
        Point::new(1.0, 1.0)
    )]
    fn an_arc_bends_to_its_side_and_ends_at_its_end(
        #[case] d: &str,
        #[case] middle: Point,
        #[case] end: Point,
    ) {
        let points = points(d);
        let near = |a: Point, b: Point| a.distance(b) < 0.01;
        assert!(near(points[usize::from(PIECES) / 2], middle), "{points:?}");
        assert!(near(points[usize::from(PIECES)], end), "{points:?}");
    }

    #[rstest::rstest]
    #[case::curve("M 0 0 C 1 1 2 2 3 3")]
    #[case::large_arc("M 0 0 A 2 2 0 1 1 1 0")]
    #[case::cut_short("M 0")]
    #[case::empty("")]
    fn an_unknown_path_draws_nothing(#[case] d: &str) {
        assert_eq!(outline(format!("<path d=\"{d}\"/>").as_bytes()), None);
    }
}
