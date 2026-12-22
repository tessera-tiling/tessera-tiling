// SPDX-License-Identifier: GPL-3.0-or-later
//! Logical pixels from the shared guide. The native viewport clips and scrolls this canvas.
use super::Panel;
use crate::toolkit::drawn::PREVIEW_AREA;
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
    pub ink: [u8; 3],
    pub size: i32,
    pub text: String,
    pub name: String,
    pub edit: bool,
}
const WHITE: [u8; 3] = [250, 250, 252];
const SOFT: [u8; 3] = [193, 193, 200];
const GROUND: [u8; 3] = [28, 28, 31];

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
                    && Cell {
                        fill: old.fill,
                        ink: old.ink,
                        ..new.clone()
                    } == *old
            })
    }

    fn label(&mut self, x: i32, y: i32, width: i32, text: &str) -> &mut Cell {
        self.cells.push(Cell {
            x,
            y,
            width,
            height: 28,
            radius: 0,
            fill: None,
            ink: WHITE,
            size: 13,
            text: text.into(),
            name: text.into(),
            edit: false,
        });
        self.cells.last_mut().expect("just inserted")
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
        let mut s = Scene {
            width: 1120,
            ..Scene::default()
        };
        s.label(24, 16, 340, &self.title).size = 20;
        if !self.toggle.is_empty() {
            let caps: i32 = self.toggle.iter().map(|k| cap_width(k) + 5).sum();
            let mut x = (896 - caps).max(370);
            for k in &self.toggle {
                x += s.cap(x, 16, k, [66, 66, 72], WHITE);
            }
            s.label(x, 16, 1096 - x, &self.toggle_hint).ink = SOFT;
        }
        let mut y = 62;
        let mut heads = true;
        for b in &self.bands {
            let down = held == b.modifiers
                || (self.held != super::Held::default() && self.held == b.chord);
            let (left, right, step) = HOLD;
            let mut x = left;
            let mut top = y;
            for key in &b.modifiers {
                if x > left && x + cap_width(key) > right {
                    x = left;
                    top += step;
                }
                x += s.cap(
                    x,
                    top,
                    key,
                    if down { self.accent } else { [67, 67, 73] },
                    if down { self.ink } else { WHITE },
                );
            }
            let hold = s.label(left, top + step, right - left, &self.hold);
            hold.height = 36;
            let least = top + step + 36 + 8;
            hold.ink = SOFT;
            hold.name = format!("{} {}", self.hold, b.modifiers.join(" "));
            for (n, card) in b.cards.iter().enumerate() {
                let x = 174 + n as i32 * 154;
                let bg = s.label(x, y, 146, "");
                bg.height = 128;
                bg.radius = 12;
                bg.fill = Some([49, 49, 54]);
                if let Some(layout) = LayoutId::ALL
                    .into_iter()
                    .find(|l| card.commands[0] == format!("select-{}-layout", l.key()))
                {
                    for (r, main) in crate::preview::tiles::hud_tiles_for(layout, 4) {
                        let sx = 134. / f64::from(PREVIEW_AREA.width());
                        let sy = 52. / f64::from(PREVIEW_AREA.height());
                        let tile = s.label(
                            x + 6 + (r.x * sx) as i32,
                            y + 5 + (r.y * sy) as i32,
                            (r.width * sx) as i32,
                            "",
                        );
                        tile.height = (r.height * sy) as i32;
                        tile.radius = 4;
                        tile.fill = Some(if main { self.accent } else { [125, 125, 133] });
                    }
                }
                s.cap(x + 7, y + 64, &card.keys[0], self.accent, self.ink);
                let label = s.label(x + 42, y + 56, 101, &card.label);
                label.name = card.accessible.clone();
                label.height = if card.active { 54 } else { 66 };
                if card.active {
                    let active = s.label(x + 42, y + 110, 101, &self.active);
                    active.ink = self.accent;
                    active.height = 18;
                }
            }
            if !b.cards.is_empty() {
                y += 140;
            }
            if b.columns.iter().any(|c| !c.is_empty()) {
                if heads {
                    for (n, h) in self.heads.iter().enumerate() {
                        s.label(174 + n as i32 * 310, y, 300, h).ink = SOFT;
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
                            x += s.cap(x, top, key, self.accent, self.ink);
                        }
                        let label = s.label(x + 3, top, 474 + n as i32 * 310 - x, &item.label);
                        label.name = item.accessible.clone();
                        label.height = 36;
                        top += 40;
                    }
                    end = end.max(top);
                }
                y = end + 16;
            }
            y = y.max(least);
        }
        let w = s.cap(24, y, "Esc", [66, 66, 72], WHITE);
        s.label(24 + w, y, 280, &self.close).ink = SOFT;
        let edit = s.label(850, y, 246, &self.change);
        edit.fill = Some([64, 64, 70]);
        edit.radius = 8;
        edit.edit = true;
        s.height = y + 46;
        let bg = s.label(0, 0, 1120, "");
        bg.radius = 22;
        bg.height = y + 46;
        bg.fill = Some(GROUND);
        s.cells.rotate_right(1);
        s
    }
}
