// SPDX-License-Identifier: GPL-3.0-or-later
//! The shortcut guide. Providers draw the same bands and return only user input.
use crate::accent;
use crate::preferences::{
    layout_label, pages::shortcuts::keycap_titles_on, sections::describe_command_shortcuts,
    PreferencesModel,
};
use crate::toolkit::names::ColorScheme;
use tessera_i18n::Localizer;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub commands: Vec<String>,
    pub keys: Vec<String>,
    pub label: String,
    pub accessible: String,
    pub active: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Band {
    pub chord: Held,
    pub modifiers: Vec<String>,
    pub cards: Vec<Item>,
    pub columns: [Vec<Item>; 3],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Panel {
    pub held: Held,
    /// The way the language runs: where the badge starts.
    pub direction: tessera_i18n::TextDirection,
    pub title: String,
    pub toggle: Vec<String>,
    pub toggle_hint: String,
    pub hold: String,
    pub active: String,
    pub heads: [String; 3],
    pub close: String,
    pub change: String,
    pub bands: Vec<Band>,
    /// The lines, the marks and the main windows of the pictures.
    pub accent: [u8; 3],
    /// The keys to hold: their fill and the ink that is read on it.
    pub fill: [u8; 3],
    pub ink: [u8; 3],
}

mod controller;
pub use controller::Controller;
mod interaction;
pub use interaction::{
    GuideForeground, GuideForegroundStep, GuideScroll, GuideViewport, GUIDE_ABOVE_WINDOWS,
    GUIDE_FOCUS_OUTLINE, GUIDE_FOREGROUND_POLL,
};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub meta: bool,
}
pub enum PanelEvent {
    Closed,
    Change,
    Held(Held),
}
impl PanelEvent {
    /// A guide that is not yet visible does not close on a native activation change.
    pub const fn deactivated(visible: bool, active: bool) -> Option<Self> {
        if visible && !active {
            Some(Self::Closed)
        } else {
            None
        }
    }

    pub const fn edit_activation(focused: bool) -> Option<Self> {
        if focused {
            Some(Self::Change)
        } else {
            None
        }
    }

    /// The result of an ending control: shortcut change or ordinary dismissal.
    pub const fn dismissal(change: bool) -> Self {
        if change {
            Self::Change
        } else {
            Self::Closed
        }
    }

    /// What one place for the last event holds when `self` comes after `earlier`: nothing takes
    /// the place of an event that ended the panel.
    #[must_use]
    pub fn after(self, earlier: Option<Self>) -> Self {
        match earlier {
            Some(ended @ (Self::Closed | Self::Change)) => ended,
            _ => self,
        }
    }
}

pub trait PanelSurface {
    /// The work area of the screen the layout card uses, handed over once before the first
    /// `show`: the panel stands inside it ([`Scene::within`]). A toolkit that
    /// answers a window to [`placement`](Self::placement) ignores it.
    fn place_within(&mut self, _area: tessera_core::geometry::Rect) {}
    fn show(&mut self, panel: &Panel);
    fn close(&mut self);
    fn event(&mut self) -> Option<PanelEvent>;
    /// Who places the window [`show`](Self::show) opened: a toolkit that cannot place it names it
    /// here, and the composition root moves it to [`frame_in`].
    fn placement(&self) -> crate::hud::HudPlacement {
        crate::hud::HudPlacement::Surface
    }
    /// Runs `place` once the window is on the screen, where the window manager lets it move.
    fn after_map(&self, place: Box<dyn FnOnce()>) {
        place();
    }
    /// The raw accent in force where the toolkit paints. A plugin follows the system accent
    /// in its own copy of this crate. `None` keeps the accent of the program.
    fn accent(&self) -> Option<[u8; 3]> {
        crate::accent::raw_accent_in_force(true)
    }
}

impl Panel {
    pub const ROLE: crate::toolkit::component::Role = crate::toolkit::component::Role::Dialog;

    /// Resolves the panel mark and the key pair independently from the raw accent.
    pub fn paint_with(&mut self, accent: [u8; 3]) {
        self.accent =
            accent::legible_accent(accent, &[scene::GROUND, scene::CARD], ColorScheme::Dark);
        let (fill, ink) = accent::accent_fill(accent);
        if crate::wcag::contrast_ratio(fill.map(f64::from), scene::GROUND.map(f64::from)) >= 3.0 {
            (self.fill, self.ink) = (fill, ink);
        } else {
            self.fill = accent::legible_accent(fill, &[scene::GROUND], ColorScheme::Dark);
            self.ink = accent::on_accent(self.fill);
        }
    }

    pub fn build(
        model: &PreferencesModel,
        l: &Localizer,
        monitors: usize,
        areas: usize,
        layout: &str,
        accent: [u8; 3],
    ) -> Self {
        // A session can list workspaces without allowing moves between them.
        let areas = if model.general.workspace_assignments_unsupported.is_some() {
            0
        } else {
            areas
        };
        let mut panel = Self {
            held: Held::default(),
            direction: l.text_direction(),
            title: l.text("ui-panel-title"),
            toggle: vec![],
            toggle_hint: l.text("ui-panel-toggle"),
            hold: l.text("ui-panel-hold"),
            active: l.text("ui-panel-active"),
            heads: [
                l.text("ui-panel-layouts"),
                l.text("ui-panel-windows"),
                l.text(if areas > 0 {
                    "ui-panel-areas"
                } else {
                    "ui-panel-monitors"
                }),
            ],
            close: l.text("ui-panel-close"),
            change: l.text("ui-panel-change"),
            bands: vec![],
            accent,
            fill: accent,
            ink: accent,
        };
        panel.paint_with(accent);
        let rows = describe_command_shortcuts(l, model);
        let mut groups = vec![vec![], vec![], vec![], vec![]];
        for row in &rows {
            if row.accelerator.is_empty() || row.conflict.is_some() {
                continue;
            }
            let mut keys =
                keycap_titles_on(model.general.terms.modifier_names, &row.accelerator, l);
            if row.command == "show-shortcuts" {
                panel.toggle = keys;
                continue;
            }
            let Some(key) = keys.pop() else { continue };
            let index = model
                .shortcuts
                .modifier_groups
                .iter()
                .position(|group| {
                    group.as_ref().is_some_and(|mods| {
                        let accel = mods.iter().map(|m| format!("<{m}>")).collect::<String>() + "a";
                        let mut caps =
                            keycap_titles_on(model.general.terms.modifier_names, &accel, l);
                        caps.pop();
                        caps == keys
                    })
                })
                .unwrap_or(3);
            groups[index].push((keys, key, row));
        }
        for (mods, key, row) in groups.into_iter().flatten() {
            let Some(band) = panel.bands.iter_mut().find(|b| b.modifiers == mods) else {
                panel.bands.push(Band {
                    chord: crate::tray::TrayShortcut::parse(&row.accelerator).map_or_else(
                        Held::default,
                        |s| Held {
                            ctrl: s.control,
                            alt: s.alt,
                            shift: s.shift,
                            meta: s.super_key,
                        },
                    ),
                    modifiers: mods,
                    cards: vec![],
                    columns: Default::default(),
                });
                panel.bands.last_mut().unwrap().insert(
                    &key,
                    &row.command,
                    &row.label,
                    layout,
                    monitors,
                    areas,
                );
                continue;
            };
            band.insert(&key, &row.command, &row.label, layout, monitors, areas);
        }
        panel
            .bands
            .retain(|b| !b.cards.is_empty() || b.columns.iter().any(|c| !c.is_empty()));
        for b in &mut panel.bands {
            for card in &mut b.cards {
                if let Some(layout) =
                    tessera_core::actions::layout_selection_layout(&card.commands[0])
                {
                    card.label = layout_label(layout, l);
                }
            }
            for line in b.columns.iter_mut().flatten() {
                if let Some(label) = line_label(&line.commands, l) {
                    line.label = label;
                }
                if hides_middle(&line.keys) {
                    line.keys = vec![
                        line.keys[0].clone(),
                        "…".into(),
                        line.keys.last().unwrap().clone(),
                    ];
                }
            }
        }
        panel
    }
}

/// The commands of each line, with the text of the whole line. A line without one, or without
/// all its commands, has the name of its command.
const COLUMNS: [&[(&str, &str)]; 3] = [
    &[
        ("cycle-layout", ""),
        ("cycle-layout-backward", ""),
        ("shrink-main expand-main", "ui-panel-line-size"),
        ("increase-main decrease-main", "ui-panel-line-count"),
        ("display-current-layout", ""),
    ],
    &[
        ("focus-ccw focus-cw", "ui-panel-line-focus"),
        ("swap-ccw swap-cw", "ui-panel-line-swap"),
        ("focus-main", "ui-panel-line-focus-main"),
        ("swap-main", "ui-panel-line-swap-main"),
        ("toggle-float", "ui-panel-line-float"),
        ("toggle-tiling", "ui-panel-line-tiling"),
        ("reevaluate-windows", ""),
    ],
    &[
        (
            "focus-screen-ccw focus-screen-cw",
            "ui-panel-line-focus-side",
        ),
        ("focus-screen", "ui-panel-line-focus-number"),
        ("swap-screen-ccw swap-screen-cw", "ui-panel-line-move-side"),
        ("throw-screen", "ui-panel-line-move-number"),
        (
            "throw-space-left throw-space-right",
            "ui-panel-line-area-side",
        ),
        ("throw-space", "ui-panel-line-area-number"),
    ],
];

/// Whether "…" stands for the keys between the first and the last one: a person completes a run of
/// digits, but not W, E, Y. Keys that need more room than five letters are shortened too.
fn hides_middle(keys: &[String]) -> bool {
    let room: i32 = keys.iter().map(|key| scene::cap_width(key)).sum();
    keys.len() > 3 && "1234567890".contains(&keys.concat())
        || keys.len() > 2 && room > 5 * scene::cap_width("W")
}

fn line_label(commands: &[String], l: &Localizer) -> Option<String> {
    let (first, last) = (commands.first()?, commands.last()?);
    let (col, index) = position(first)?;
    let (row, text) = COLUMNS[col][index];
    if text.is_empty() || (commands.len() == 1 && first != row) {
        return None;
    }
    let mut args = tessera_i18n::FluentArgs::new();
    args.set("count", commands.len());
    for (name, id) in [("first", first), ("last", last)] {
        if let Some((_, number)) = tessera_core::actions::parse_indexed(id) {
            args.set(name, number);
        }
    }
    Some(l.text_with(text, &args))
}

fn position(id: &str) -> Option<(usize, usize)> {
    let stem = id
        .rsplit_once('-')
        .filter(|(_, n)| n.parse::<usize>().is_ok())
        .map_or(id, |(s, _)| s);
    COLUMNS.iter().enumerate().find_map(|(col, rows)| {
        rows.iter()
            .position(|(row, _)| row.split_whitespace().any(|s| s == stem))
            .map(|i| (col, i))
    })
}

impl Band {
    fn insert(
        &mut self,
        key: &str,
        id: &str,
        label: &str,
        layout: &str,
        monitors: usize,
        areas: usize,
    ) {
        let full = self
            .modifiers
            .iter()
            .map(String::as_str)
            .chain([key])
            .collect::<Vec<_>>()
            .join("+");
        let mut item = Item {
            commands: vec![id.into()],
            keys: vec![key.into()],
            label: label.into(),
            accessible: format!("{label} {full}"),
            active: false,
        };
        if let Some(selected) = tessera_core::actions::layout_selection_layout(id) {
            if self.cards.len() < 6 {
                item.active = selected.key() == layout;
                self.cards.push(item);
            }
            return;
        }
        let Some((col, index)) = position(id) else {
            return;
        };
        let count = if id.starts_with("throw-space-") {
            areas
        } else {
            monitors
        };
        if col == 2
            && (count < 2
                || id
                    .rsplit_once('-')
                    .and_then(|(_, s)| s.parse::<usize>().ok())
                    .is_some_and(|n| n > count))
        {
            return;
        }
        let lines = &mut self.columns[col];
        let pos = lines.partition_point(|i| position(&i.commands[0]) < Some((col, index)));
        if let Some(line) = lines
            .get_mut(pos)
            .filter(|line| position(&line.commands[0]) == Some((col, index)))
        {
            // The words of a pair follow the line, not the order the commands arrive in.
            let place = |id: &str| COLUMNS[col][index].0.split(' ').position(|s| s == id);
            let at = line.commands.partition_point(|c| place(c) <= place(id));
            line.accessible = if at == 0 {
                format!("{}, {}", item.accessible, line.accessible)
            } else {
                format!("{}, {}", line.accessible, item.accessible)
            };
            line.commands.insert(at, id.into());
            line.keys.insert(at, key.into());
        } else {
            lines.insert(pos, item);
        }
    }
}
mod picture;
mod scene;
pub use picture::Picture;
pub use scene::{frame_in, Cell, Contrast, Scene, LINE};
