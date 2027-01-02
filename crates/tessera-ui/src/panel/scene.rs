// SPDX-License-Identifier: GPL-3.0-or-later
//! Logical pixels from the shared guide. The native viewport clips and scrolls this canvas.
use super::Panel;
use super::picture::{self, Picture};
use crate::Platform;
use crate::accent::legible_text;
use crate::hud::{BADGE, Badge, HUD_CARD, HudColor};
use crate::preview::{PicturePlan, PreviewPalette};
use crate::toolkit::appearance::EnvironmentAppearance;
use crate::toolkit::drawn::DrawnValues;
use crate::toolkit::names::ColorScheme;
use tessera_core::actions::layout_selection_layout;
use tessera_core::geometry::Rect;

#[derive(Default, Clone, Debug, PartialEq)]
pub struct Scene {
    pub width: i32,
    pub height: i32,
    pub cells: Vec<Cell>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub radius: i32,
    pub fill: Option<[u8; 3]>,
    /// The width and the colour of the outline, drawn inside the cell; `None` draws none.
    pub line: Option<(i32, [u8; 3])>,
    pub ink: [u8; 3],
    pub size: i32,
    pub text: String,
    pub name: String,
    pub edit: bool,
    /// The picture of a layout fills the cell, which has no text. It is decoration too.
    pub picture: Option<Box<Picture>>,
}
const WHITE: [u8; 3] = [250, 250, 252];
const SOFT: [u8; 3] = [193, 193, 200];
pub(super) const GROUND: [u8; 3] = [28, 28, 31];
pub(super) const CARD: [u8; 3] = [49, 49, 54];

/// The colours of the panel while the system asks for more contrast.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Contrast {
    /// The panel and every part on it.
    pub ground: [u8; 3],
    /// The texts.
    pub text: [u8; 3],
    /// The texts of less weight.
    pub soft: [u8; 3],
    /// The width of the outlines, in the colour of the texts.
    pub line: i32,
    /// The accent and the text on it, where the system has its own.
    pub accent: Option<([u8; 3], [u8; 3])>,
}

impl Contrast {
    pub const fn from_highlight(
        ground: [u8; 3],
        text: [u8; 3],
        highlight: ([u8; 3], [u8; 3]),
    ) -> Self {
        Self {
            ground,
            text,
            soft: text,
            line: 1,
            accent: Some(highlight),
        }
    }

    /// The colours of the notice card that `appearance` asks for; `None` without a request for
    /// more contrast.
    #[must_use]
    pub fn asked_by(appearance: &dyn EnvironmentAppearance) -> Option<Self> {
        if !appearance.prefers_high_contrast() {
            return None;
        }
        let card = DrawnValues::DEFAULT.for_notice(appearance).hud;
        let ground = over(card.background.resolve(true), [0; 3]);
        Some(Self {
            ground,
            text: over(card.text.resolve(true), ground),
            soft: over(card.detail.resolve(true), ground),
            line: card.border_width as i32,
            accent: None,
        })
    }
}

/// `color` as it looks on `under`.
fn over(color: HudColor, under: [u8; 3]) -> [u8; 3] {
    blend(
        [color.red, color.green, color.blue],
        color.alpha_percent.min(100),
        under,
    )
}

fn blend(mut seen: [u8; 3], percent: u8, under: [u8; 3]) -> [u8; 3] {
    let share = u32::from(percent);
    for (channel, under) in seen.iter_mut().zip(under) {
        *channel =
            ((u32::from(*channel) * share + u32::from(under) * (100 - share) + 50) / 100) as u8;
    }
    seen
}

/// What each part of the panel is painted with.
#[derive(Clone, Copy)]
struct Colors {
    ground: [u8; 3],
    text: [u8; 3],
    soft: [u8; 3],
    key: [u8; 3],
    card: [u8; 3],
    picture: PreviewPalette,
    /// Accent text on the panel, or the requested high-contrast text.
    mark: [u8; 3],
    accent: [u8; 3],
    /// The fill and the ink of the keys to hold.
    hold: ([u8; 3], [u8; 3]),
    line: Option<(i32, [u8; 3])>,
}

impl Colors {
    fn of(panel: &Panel, contrast: Option<Contrast>) -> Self {
        let Some(asked) = contrast else {
            let used = blend(panel.accent, 10, CARD);
            let mark = legible_text(panel.accent, &[GROUND, used], ColorScheme::Dark);
            return Self {
                ground: GROUND,
                text: WHITE,
                soft: SOFT,
                key: [66, 66, 72],
                card: CARD,
                picture: picture::palette(panel.accent, mark, &[CARD, used]),
                mark,
                accent: panel.accent,
                hold: (panel.fill, panel.ink),
                line: None,
            };
        };
        let hold = asked.accent.unwrap_or((panel.fill, panel.ink));
        let accent = hold.0;
        Self {
            ground: asked.ground,
            text: asked.text,
            soft: asked.soft,
            key: asked.ground,
            card: asked.ground,
            picture: picture::strong(asked.ground, asked.text, accent),
            mark: asked.text,
            accent,
            hold,
            line: Some((asked.line, asked.text)),
        }
    }
}

/// The scene while it is laid out.
struct Canvas {
    scene: Scene,
    colors: Colors,
}

/// The least space between the panel and each side of the work area.
const MARGIN: u32 = 16;
/// How far one arrow key scrolls the panel.
pub const LINE: i32 = 40;

/// The column of the keys to hold: its left side, its right side and the step of its rows.
const HOLD: (i32, i32, i32) = (24, 166, 33);
/// Where the cards and the subjects start, and how far each subject is from the next one.
const LEFT: i32 = 174;
const SUBJECT: i32 = 310;
/// The space at the right side.
const RIGHT: i32 = 24;
/// The height of the picture on a layout card.
const PICTURE: i32 = 52;
/// The space at each side of the text of the link.
const PAD: i32 = 10;

impl Cell {
    /// How many lines of text the cell has room for.
    pub fn lines(&self) -> i32 {
        (self.height / 18).max(1)
    }

    /// The shapes of the picture, without its colours.
    #[must_use]
    pub fn plan(&self) -> Option<&PicturePlan> {
        self.picture.as_deref().map(|picture| &picture.plan)
    }

    /// Whether the text stands in the middle of the width, as in a key and in the link. Every
    /// other text starts at the left side. Every text stands on the middle line of its cell.
    #[must_use]
    pub fn centers(&self) -> bool {
        self.edit || (self.fill.is_some() && !self.text.is_empty())
    }
}

pub(super) fn cap_width(key: &str) -> i32 {
    (key.chars().count() as i32 * 9 + 16).max(28)
}

/// The room a text of `size` needs on one line, with a reserve for the widest system font.
fn text_width(text: &str, size: i32) -> i32 {
    let tenths: i32 = text
        .chars()
        .map(|c| if c as u32 >= 0x2E80 { 10 } else { 6 })
        .sum();
    (tenths * size + 9) / 10
}

/// The frame of a `width` × `height` panel in the work `area`, see [`Scene::within`].
#[must_use]
pub fn frame_in(area: Rect, width: u32, height: u32) -> Option<Rect> {
    frame_with_room(area, width, height, MARGIN)
}

fn frame_with_room(area: Rect, width: u32, height: u32, vertical: u32) -> Option<Rect> {
    let width = width.min(area.width().saturating_sub(2 * MARGIN));
    let height = height.min(area.height().saturating_sub(2 * vertical));
    Rect::new(
        area.x().saturating_add_unsigned((area.width() - width) / 2),
        area.y()
            .saturating_add_unsigned((area.height() - height) / 2),
        width,
        height,
    )
}

impl Scene {
    /// The frame of the panel in the work `area`: centred, as large as the scene and never
    /// larger than the area less a margin. The content scrolls where the frame is smaller.
    #[must_use]
    pub fn within(&self, area: Rect) -> Option<Rect> {
        frame_in(area, self.width.unsigned_abs(), self.height.unsigned_abs())
    }

    /// Fit the panel and the room its badge needs, including where the frame must scroll.
    #[must_use]
    pub fn frame_with_badge(
        area: Rect,
        width: u32,
        height: u32,
        look: &crate::hud::HudCard,
    ) -> Option<Rect> {
        let frame = frame_with_room(area, width, height, MARGIN.max(look.badge_room()))?;
        let badge_reach = BADGE.start + u32::midpoint(BADGE.side, BADGE.image);
        (frame.width() >= badge_reach).then_some(frame)
    }

    /// The scene in a window that cannot have a see-through part: the badge stands inside the
    /// panel, and every part on the ground moves down by the room it takes, as in
    /// [`HudCard::without_clear_window`](crate::hud::HudCard::without_clear_window).
    #[must_use]
    pub fn without_clear_window(mut self, platform: Platform) -> Self {
        let look = HUD_CARD.without_clear_window(platform);
        let room = (look.padding_top - HUD_CARD.padding_top) as i32;
        self.height += room;
        if let Some((ground, parts)) = self.cells.split_first_mut() {
            ground.height += room;
            if look.radius == 0 {
                ground.radius = 0;
            }
            for part in parts {
                part.y += room;
            }
        }
        self
    }

    /// Whether only colours changed since `earlier`, so a toolkit keeps its widgets and with
    /// them the scroll position and the place of the screen reader.
    #[must_use]
    pub fn recolors(&self, earlier: &Self) -> bool {
        (self.width, self.height, self.cells.len())
            == (earlier.width, earlier.height, earlier.cells.len())
            && self.cells.iter().zip(&earlier.cells).all(|(new, old)| {
                new.fill.is_some() == old.fill.is_some()
                    && new.line.is_some() == old.line.is_some()
                    && new.plan() == old.plan()
                    && Cell {
                        fill: old.fill,
                        line: old.line,
                        ink: old.ink,
                        picture: old.picture.clone(),
                        ..new.clone()
                    } == *old
            })
    }
}

impl Canvas {
    fn label(&mut self, x: i32, y: i32, width: i32, text: &str) -> &mut Cell {
        self.scene.cells.push(Cell {
            x,
            y,
            width,
            height: 28,
            radius: 0,
            fill: None,
            line: None,
            ink: self.colors.text,
            size: 13,
            text: text.into(),
            name: text.into(),
            edit: false,
            picture: None,
        });
        self.scene.cells.last_mut().expect("just inserted")
    }
    fn cap(&mut self, x: i32, y: i32, key: &str, fill: [u8; 3], ink: [u8; 3]) -> i32 {
        let w = cap_width(key);
        let c = self.label(x, y, w, key);
        c.fill = Some(fill);
        c.ink = ink;
        c.radius = 8;
        c.name.clear();
        w + 5
    }
}

impl Panel {
    pub fn scene(&self, held: &[String]) -> Scene {
        self.scene_in(held, None)
    }

    /// The scene in the colours of `contrast`: every place, size and text is that of
    /// [`Self::scene`].
    pub fn scene_in(&self, held: &[String], contrast: Option<Contrast>) -> Scene {
        self.scene_with_badge(held, contrast, BADGE)
    }

    fn scene_with_badge(&self, held: &[String], contrast: Option<Contrast>, badge: Badge) -> Scene {
        // The badge overlaps by half a tile. Leave its breathing room above the title and
        // use the same half tile to set the lower inset.
        let half = (badge.side / 2) as i32;
        let top = half + badge.space as i32 + 6;
        let bottom = half + 2;
        let colors = Colors::of(self, contrast);
        // A subject without a row in any band goes with its heading.
        let subjects: Vec<usize> = (0..self.heads.len())
            .filter(|&n| self.bands.iter().any(|band| !band.columns[n].is_empty()))
            .collect();
        // More than four cards in a band need the width of three subjects.
        let least = if self.bands.iter().any(|band| band.cards.len() > 4) {
            3
        } else {
            2
        };
        let width = LEFT + 16 + SUBJECT * (subjects.len() as i32).max(least);
        let right = width - RIGHT;
        let mut s = Canvas {
            scene: Scene {
                width,
                ..Scene::default()
            },
            colors,
        };
        let title = 24;
        let caps: i32 = self.toggle.iter().map(|k| cap_width(k) + 5).sum();
        let mut x = if self.toggle.is_empty() {
            right
        } else {
            (right - text_width(&self.toggle_hint, 13) - caps)
                .max(title + text_width(&self.title, 20) + 16)
        };
        s.label(title, top, x - 16 - title, &self.title).size = 20;
        if !self.toggle.is_empty() {
            for k in &self.toggle {
                x += s.cap(x, top, k, colors.key, colors.text);
            }
            s.label(x, top, right - x, &self.toggle_hint).ink = colors.soft;
        }
        // Keep each description column aligned across bands, including paired keys.
        let key_widths = [0_usize, 1, 2].map(|column| {
            self.bands
                .iter()
                .flat_map(|band| &band.columns[column])
                .map(|item| item.keys.iter().map(|key| cap_width(key) + 5).sum::<i32>())
                .max()
                .unwrap_or_default()
        });
        let mut y = top + 46;
        let mut heads = true;
        let selected = self.bands.iter().position(|band| {
            if held.is_empty() {
                self.held != super::Held::default() && self.held == band.chord
            } else {
                held == band.modifiers
            }
        });
        for (index, b) in self.bands.iter().enumerate() {
            if index != 0 {
                let divider = s.label(HOLD.0, y - 4, s.scene.width - 2 * HOLD.0, "");
                divider.height = 1;
                divider.fill = Some(colors.key);
            }
            let start = s.scene.cells.len();
            let down = selected == Some(index);
            // Preserve system highlight pairs. In ordinary colors invert the cap on press.
            let (fill, ink) = match (contrast.is_some(), down) {
                (true, false) => (colors.ground, colors.text),
                (false, true) => (colors.hold.1, colors.hold.0),
                _ => colors.hold,
            };
            let (left, end, step) = HOLD;
            let mut x = left;
            let rows = b.columns.iter().any(|c| !c.is_empty());
            // The keys to hold stand on the line of the cards, or else of the first row.
            let mut top = match (b.cards.is_empty(), heads && rows) {
                (false, _) => y,
                (true, false) => y + 4,
                (true, true) => y + 32 + 4,
            };
            for key in &b.modifiers {
                if x > left && x + cap_width(key) > end {
                    x = left;
                    top += step;
                }
                x += s.cap(x, top, key, fill, ink);
            }
            let hold = s.label(left, top + step, end - left, &self.hold);
            hold.height = 36;
            let least = top + step + 36 + 8;
            hold.ink = colors.soft;
            hold.name = format!("{} {}", self.hold, b.modifiers.join(" "));
            // Share rounding across the gaps so the last card ends at the right margin.
            let count = b.cards.len() as i32;
            let span = right - LEFT + 8;
            let edge = |n: i32| LEFT + n * span / count;
            let place = |card: &super::Item| 7 + cap_width(&card.keys[0]) + 7;
            // The key and the texts share one line, as high as the longest name of the band.
            let line = b
                .cards
                .iter()
                .map(|card| {
                    let room = (span / count - 8 - place(card) - 4).max(1);
                    let lines = (text_width(&card.label, 13) + room - 1) / room;
                    18 * (lines.clamp(1, 3) + i32::from(card.active))
                })
                .max()
                .unwrap_or_default()
                .max(28);
            let card_height = 60 + line + 10;
            for (n, card) in b.cards.iter().enumerate() {
                let x = edge(n as i32);
                let width = edge(n as i32 + 1) - x - 8;
                let card_index = s.scene.cells.len();
                let bg = s.label(x, y, width, "");
                bg.height = card_height;
                bg.radius = 12;
                bg.fill = Some(colors.card);
                if card.active {
                    if contrast.is_none() {
                        bg.fill = Some(blend(colors.accent, 10, colors.card));
                    }
                    // The frame sits behind the card so it never shrinks its contents.
                    let mut frame = bg.clone();
                    frame.x -= 2;
                    frame.y -= 2;
                    frame.width += 4;
                    frame.height += 4;
                    frame.radius += 2;
                    frame.fill = Some(colors.accent);
                    s.scene.cells.insert(card_index, frame);
                }
                if let Some((wide, picture)) = layout_selection_layout(&card.commands[0])
                    .and_then(|layout| Picture::of(layout, PICTURE, colors.picture))
                {
                    let cell = s.label(x + (width - wide) / 2, y + 5, wide, "");
                    cell.height = PICTURE;
                    cell.picture = Some(Box::new(picture));
                }
                let key = &card.keys[0];
                s.cap(
                    x + 7,
                    y + 60 + (line - 28) / 2,
                    key,
                    colors.key,
                    colors.text,
                );
                let offset = place(card);
                let name_height = if card.active { line - 18 } else { line };
                let room = (width - offset - 4).max(1);
                let label = s.label(x + offset, y + 60, room, &card.label);
                label.name = card.accessible.clone();
                label.height = name_height;
                if card.active {
                    let active = s.label(x + offset, y + 60 + name_height, room, &self.active);
                    active.ink = colors.mark;
                    active.height = 18;
                }
            }
            if !b.cards.is_empty() {
                y += card_height + 12;
            }
            if rows {
                let start = |n: usize| LEFT + n as i32 * SUBJECT;
                if heads {
                    for (n, &subject) in subjects.iter().enumerate() {
                        s.label(start(n), y, 300, &self.heads[subject]).ink = colors.soft;
                    }
                    heads = false;
                    y += 32;
                }
                let mut end = y;
                for (n, &subject) in subjects.iter().enumerate() {
                    let mut top = y;
                    for item in &b.columns[subject] {
                        let mut x = start(n);
                        for key in &item.keys {
                            x += s.cap(x, top + 4, key, colors.key, colors.text);
                        }
                        let offset = key_widths[subject] + 3;
                        let label = s.label(start(n) + offset, top, 300 - offset, &item.label);
                        label.name = item.accessible.clone();
                        label.height = 36;
                        top += 40;
                    }
                    end = end.max(top);
                }
                y = end + 16;
            }
            if contrast.is_none() && selected.is_some() && !down {
                let dim = |rgb| blend(rgb, 32, colors.ground);
                // The keys to hold stay as they are: only what is pressed with them goes dim.
                let pressed = s.scene.cells[start..].iter_mut().filter(|c| c.x > HOLD.1);
                for cell in pressed {
                    cell.ink = dim(cell.ink);
                    cell.fill = cell.fill.map(dim);
                    if let Some(picture) = &mut cell.picture {
                        picture.palette = picture::toned(picture.palette, dim);
                    }
                }
            }
            y = y.max(least);
        }
        let w = s.cap(24, y, "Esc", colors.key, colors.text);
        s.label(24 + w, y, 280, &self.close).ink = colors.soft;
        // The text ends at the right side, so the space around it reaches past that side.
        let link = text_width(&self.change, 13) + 2 * PAD;
        let edit = s.label(right + PAD - link, y - 4, link, &self.change);
        edit.height = 36;
        edit.ink = colors.mark;
        edit.edit = true;
        let bg = s.label(0, 0, width, "");
        bg.radius = 22;
        bg.height = y + 32 + bottom;
        bg.fill = Some(colors.ground);
        let mut scene = s.scene;
        scene.height = y + 32 + bottom;
        scene.cells.rotate_right(1);
        for cell in &mut scene.cells {
            cell.line = cell.fill.and(colors.line);
        }
        scene
    }
}

#[cfg(test)]
mod tests;
