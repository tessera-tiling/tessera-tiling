// SPDX-License-Identifier: GPL-3.0-or-later
//! Logical pixels from the shared guide. The native viewport clips and scrolls this canvas.
use super::Panel;
use crate::hud::HudColor;
use crate::toolkit::appearance::EnvironmentAppearance;
use crate::toolkit::drawn::{DrawnValues, PREVIEW_AREA};
use tessera_core::geometry::Rect;
use tessera_core::layout::LayoutId;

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
}
const WHITE: [u8; 3] = [250, 250, 252];
const SOFT: [u8; 3] = [193, 193, 200];
const GROUND: [u8; 3] = [28, 28, 31];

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
    tile: [u8; 3],
    /// Accent text on the panel, or the requested high-contrast text.
    mark: [u8; 3],
    accent: [u8; 3],
    ink: [u8; 3],
    line: Option<(i32, [u8; 3])>,
}

impl Colors {
    fn of(panel: &Panel, contrast: Option<Contrast>) -> Self {
        let Some(asked) = contrast else {
            let card = [49, 49, 54];
            return Self {
                ground: GROUND,
                text: WHITE,
                soft: SOFT,
                key: [66, 66, 72],
                card,
                tile: blend(panel.accent, 24, card),
                mark: panel.accent,
                accent: panel.accent,
                ink: panel.ink,
                line: None,
            };
        };
        let (accent, ink) = asked.accent.unwrap_or((panel.accent, panel.ink));
        Self {
            ground: asked.ground,
            text: asked.text,
            soft: asked.soft,
            key: asked.ground,
            card: asked.ground,
            tile: asked.ground,
            mark: asked.text,
            accent,
            ink,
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
const HOLD: (i32, i32, i32) = (18, 164, 33);

impl Cell {
    /// How many lines of text the cell has room for.
    pub fn lines(&self) -> i32 {
        (self.height / 18).max(1)
    }
}

fn cap_width(key: &str) -> i32 {
    (key.chars().count() as i32 * 9 + 16).max(28)
}

impl Scene {
    /// The frame of the panel in the work `area`: centred, as large as the scene and never
    /// larger than the area less a margin. The content scrolls where the frame is smaller.
    #[must_use]
    pub fn within(&self, area: Rect) -> Option<Rect> {
        let fit = |size: i32, room: u32| size.unsigned_abs().min(room.saturating_sub(2 * MARGIN));
        let (width, height) = (
            fit(self.width, area.width()),
            fit(self.height, area.height()),
        );
        Rect::new(
            area.x().saturating_add_unsigned((area.width() - width) / 2),
            area.y()
                .saturating_add_unsigned((area.height() - height) / 2),
            width,
            height,
        )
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
                    && Cell {
                        fill: old.fill,
                        line: old.line,
                        ink: old.ink,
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
        let colors = Colors::of(self, contrast);
        let mut s = Canvas {
            scene: Scene {
                width: 1120,
                ..Scene::default()
            },
            colors,
        };
        s.label(24, 16, 340, &self.title).size = 20;
        if !self.toggle.is_empty() {
            let caps: i32 = self.toggle.iter().map(|k| cap_width(k) + 5).sum();
            let mut x = (896 - caps).max(370);
            for k in &self.toggle {
                x += s.cap(x, 16, k, colors.key, colors.text);
            }
            s.label(x, 16, 1096 - x, &self.toggle_hint).ink = colors.soft;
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
        let mut y = 62;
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
                (false, true) => (colors.ink, colors.accent),
                _ => (colors.accent, colors.ink),
            };
            let (left, right, step) = HOLD;
            let mut x = left;
            let mut top = y;
            for key in &b.modifiers {
                if x > left && x + cap_width(key) > right {
                    x = left;
                    top += step;
                }
                x += s.cap(x, top, key, fill, ink);
            }
            let hold = s.label(left, top + step, right - left, &self.hold);
            hold.height = 36;
            let least = top + step + 36 + 8;
            hold.ink = colors.soft;
            hold.name = format!("{} {}", self.hold, b.modifiers.join(" "));
            // Share rounding across the gaps so the last card ends at the right margin.
            let count = b.cards.len() as i32;
            let span = s.scene.width - 24 - 174 + 8;
            let edge = |n: i32| 174 + n * span / count;
            let name_height = if count > 4 { 54 } else { 36 };
            let card_height = 60 + name_height + 18 + 10;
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
                if let Some(layout) = LayoutId::ALL
                    .into_iter()
                    .find(|l| card.commands[0] == format!("select-{}-layout", l.key()))
                {
                    for (r, main) in crate::preview::tiles::hud_tiles_for(layout, 4) {
                        let sx = f64::from(width - 12) / f64::from(PREVIEW_AREA.width());
                        let sy = 52. / f64::from(PREVIEW_AREA.height());
                        let tile = s.label(
                            x + 6 + (r.x * sx) as i32,
                            y + 5 + (r.y * sy) as i32,
                            (r.width * sx) as i32,
                            "",
                        );
                        tile.height = (r.height * sy) as i32;
                        tile.radius = 4;
                        tile.fill = Some(if main { colors.accent } else { colors.tile });
                    }
                }
                let key = &card.keys[0];
                s.cap(
                    x + 7,
                    y + 60 + (name_height - 28) / 2,
                    key,
                    colors.key,
                    colors.text,
                );
                let offset = 7 + cap_width(key) + 7;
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
            if b.columns.iter().any(|c| !c.is_empty()) {
                if heads {
                    for (n, h) in self.heads.iter().enumerate() {
                        s.label(174 + n as i32 * 310, y, 300, h).ink = colors.soft;
                    }
                    heads = false;
                    y += 32;
                }
                let mut end = y;
                for (n, col) in b.columns.iter().enumerate() {
                    let mut top = y;
                    for item in col {
                        let mut x = 174 + n as i32 * 310;
                        for key in &item.keys {
                            x += s.cap(x, top + 4, key, colors.key, colors.text);
                        }
                        let offset = key_widths[n] + 3;
                        let label = s.label(
                            174 + n as i32 * 310 + offset,
                            top,
                            300 - offset,
                            &item.label,
                        );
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
                for cell in &mut s.scene.cells[start..] {
                    cell.ink = dim(cell.ink);
                    cell.fill = cell.fill.map(dim);
                }
            }
            y = y.max(least);
        }
        let w = s.cap(24, y, "Esc", colors.key, colors.text);
        s.label(24 + w, y, 280, &self.close).ink = colors.soft;
        let edit = s.label(850, y - 4, 246, &self.change);
        edit.height = 36;
        edit.ink = colors.mark;
        edit.edit = true;
        let bg = s.label(0, 0, 1120, "");
        bg.radius = 22;
        bg.height = y + 46;
        bg.fill = Some(colors.ground);
        let mut scene = s.scene;
        scene.height = y + 46;
        scene.cells.rotate_right(1);
        for cell in &mut scene.cells {
            cell.line = cell.fill.and(colors.line);
        }
        scene
    }
}
