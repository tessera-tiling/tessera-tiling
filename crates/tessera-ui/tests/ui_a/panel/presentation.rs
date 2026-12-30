// SPDX-License-Identifier: GPL-3.0-or-later
use super::{Localizer, Panel, PreferencesModel, panel};
use tessera_ui::Platform;

#[test]
fn sessions_without_workspace_moves_show_only_monitors_even_with_rows() {
    let l = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&l);
    model.general.workspace_assignments_unsupported = Some("unavailable".into());
    let guide = Panel::build(&model, &l, 2, 3, "tall", [10, 132, 255]);
    assert_eq!(guide.heads[2], "Monitors");
    let commands: Vec<_> = guide
        .bands
        .iter()
        .flat_map(|b| &b.columns[2])
        .flat_map(|item| &item.commands)
        .collect();
    assert!(commands.iter().any(|id| id.as_str() == "focus-screen-cw"));
    assert!(!commands.iter().any(|id| id.starts_with("throw-space-")));
}

#[test]
fn modifiers_start_accented_and_only_the_other_band_dims() {
    let mut guide = panel("en");
    let idle = guide.scene(&[]);
    guide.held = guide.bands[0].chord;
    let lit = guide.scene(&[]);
    let modifiers: Vec<_> = idle
        .cells
        .iter()
        .zip(&lit.cells)
        .filter(|(c, _)| c.x == 24 && c.radius == 8)
        .collect();
    let (first, down) = modifiers[0];
    assert_eq!((first.fill, first.ink), (Some(guide.fill), guide.ink));
    assert_eq!((down.fill, down.ink), (Some(guide.ink), guide.fill));
    let second = guide.bands[1].columns.iter().flatten().next().unwrap();
    let index = idle
        .cells
        .iter()
        .position(|c| c.name == second.accessible)
        .unwrap();
    assert_eq!(lit.cells[index].ink, [99, 99, 102]);
    assert_eq!(lit, panel("en").scene(&guide.bands[0].modifiers));
    let press = idle
        .cells
        .iter()
        .find(|c| c.x >= 174 && c.y > 50 && c.radius == 8)
        .unwrap();
    assert_eq!(press.fill, Some([66, 66, 72]));
}

#[test]
fn cards_span_the_columns_and_stack_the_mark_under_the_name() {
    let guide = panel("en");
    let scene = guide.scene(&[]);
    let cards: Vec<_> = scene.cells.iter().filter(|c| c.radius == 12).collect();
    assert_eq!(cards[0].x, 174);
    let last = cards.last().unwrap();
    assert_eq!(last.x + last.width, scene.width - 24);
    let active = guide
        .bands
        .iter()
        .flat_map(|b| &b.cards)
        .find(|c| c.active)
        .unwrap();
    let index = scene
        .cells
        .iter()
        .position(|c| c.name == active.accessible)
        .unwrap();
    let (cap, name, mark) = (
        &scene.cells[index - 1],
        &scene.cells[index],
        &scene.cells[index + 1],
    );
    assert_eq!(
        2 * cap.y + cap.height,
        2 * name.y + name.height + mark.height
    );
    assert_eq!(mark.text, guide.active);
    assert_eq!((mark.x, mark.y), (name.x, name.y + name.height));
    assert!(mark.y + mark.height < cards[0].y + cards[0].height);
}

#[test]
fn the_pictures_follow_the_accent_and_dim_with_their_band() {
    use tessera_ui::preview::PreviewColor;
    let mut guide = panel("en");
    let palettes = |guide: &Panel| -> Vec<_> {
        let cells = guide.scene(&[]).cells;
        let pictures = cells.into_iter().filter_map(|c| c.picture);
        pictures.map(|picture| picture.palette).collect()
    };
    let blue = palettes(&guide);
    assert!(!blue.is_empty());
    guide.accent = [249, 149, 154];
    let pink = palettes(&guide);
    for (pink, blue) in pink.iter().zip(&blue) {
        assert_eq!(pink.accent.fill, PreviewColor(249, 149, 154));
        assert_ne!(pink.window, blue.window);
    }
    let other = guide.bands.iter().find(|band| band.cards.is_empty());
    guide.held = other.expect("a band without cards").chord;
    assert!(palettes(&guide).iter().all(|dim| !pink.contains(dim)));
}

#[test]
fn the_title_starts_under_the_badge_on_the_panels_edge() {
    let guide = panel("en");
    let scene = guide.scene(&[]);
    let title = scene.cells.iter().find(|c| c.text == guide.title).unwrap();
    assert_eq!((title.x, title.y), (24, 30));
}

/// WCAG 2: 3:1 for a fill against what it is drawn on, 4.5:1 for each text.
#[rstest::rstest]
#[case::blue([10, 132, 255])]
#[case::orange([255, 149, 0])]
#[case::red([220, 38, 38])]
#[case::green([52, 199, 89])]
#[case::yellow([255, 236, 0])]
#[case::white([255; 3])]
#[case::dark([40, 0, 60])]
#[case::black([0; 3])]
#[case::mid_blue([53, 132, 228])]
fn every_accent_is_seen_and_read_on_the_panel(#[case] accent: [u8; 3]) {
    let ratio = |a: [u8; 3], b: [u8; 3]| {
        tessera_ui::wcag::contrast_ratio(a.map(f64::from), b.map(f64::from))
    };
    let mut guide = panel("en");
    guide.paint_with(accent);
    let keys = tessera_ui::accent::accent_fill(accent);
    let ground = guide.scene(&[]).cells[0].fill.unwrap();
    if ratio(keys.0, ground) >= 3.0 {
        assert_eq!(
            (guide.fill, guide.ink),
            keys,
            "readable key face keeps its accent"
        );
    } else {
        let fill =
            tessera_ui::accent::legible_accent(keys.0, &[ground], tessera_ui::ColorScheme::Dark);
        assert_eq!(
            (guide.fill, guide.ink),
            (fill, tessera_ui::accent::on_accent(fill)),
            "the key uses the least adjustment"
        );
    }
    for held in [Default::default(), guide.bands[0].chord] {
        let lit = held != Default::default();
        guide.held = held;
        let scene = guide.scene(&[]);
        let ground = scene.cells[0].fill.unwrap();
        assert!(ratio(guide.accent, ground) >= 3.);
        assert!(ratio(guide.fill, ground) >= 3.);
        let frame = scene.cells.iter().find(|c| c.radius == 14).unwrap();
        assert_eq!(
            frame.fill,
            Some(guide.accent),
            "the outline keeps the accent"
        );
        let cards: Vec<_> = scene.cells.iter().filter(|c| c.radius == 12).collect();
        let used = cards.iter().find(|c| c.fill != cards[1].fill).unwrap();
        for picture in scene.cells.iter().filter_map(|c| c.picture.as_deref()) {
            let rgb = |c: tessera_ui::preview::PreviewColor| [c.0, c.1, c.2];
            let colors = picture.palette;
            let hidden = ratio(rgb(colors.window.stroke), rgb(colors.canvas));
            assert!(hidden >= 4.5, "+N has {hidden:.2}");
            for card in &cards {
                let card = card.fill.unwrap();
                let (main, outline) = (rgb(colors.accent.fill), rgb(colors.window.stroke));
                assert!(
                    ratio(main, card) >= 3.,
                    "main tile on card: {main:?} on {card:?}"
                );
                assert!(ratio(outline, card) >= 3.);
            }
        }
        for cell in &scene.cells {
            // The band that is not held is dim on purpose.
            if cell.text.is_empty() || (lit && cell.y > used.y + used.height && !cell.edit) {
                continue;
            }
            let on = if cell.text == guide.active {
                used.fill
            } else {
                cell.fill
            };
            let found = ratio(cell.ink, on.unwrap_or(ground));
            assert!(found >= 4.5, "{:?} has {found:.2}", cell.text);
        }
    }
}

/// The headings of the subjects with a row, and the width of the panel.
#[rstest::rstest]
#[case::one_monitor(1, 1, &["Layouts", "Windows"], 810)]
#[case::one_monitor_with_workspaces(1, 3, &["Layouts", "Windows", "Monitors and workspaces"], 1120)]
#[case::two_monitors(2, 1, &["Layouts", "Windows", "Monitors and workspaces"], 1120)]
fn a_subject_without_a_row_goes_with_its_heading(
    #[case] monitors: usize,
    #[case] areas: usize,
    #[case] wanted: &[&str],
    #[case] width: i32,
) {
    let l = Localizer::with_locale("en");
    let model = PreferencesModel::new(&l);
    let guide = Panel::build(&model, &l, monitors, areas, "tall", [10, 132, 255]);
    let scene = guide.scene(&[]);
    let shown: Vec<_> = scene
        .cells
        .iter()
        .filter(|c| guide.heads.contains(&c.text))
        .map(|c| c.text.as_str())
        .collect();
    assert_eq!(shown, wanted);
    assert_eq!(scene.width, width);
    for cell in &scene.cells {
        assert!(cell.x >= 0 && cell.x + cell.width <= width, "{cell:?}");
    }
}

#[test]
fn the_keys_to_hold_stand_on_the_line_of_the_cards_or_of_the_first_row() {
    let mut guide = panel("en");
    let first_keys = |guide: &Panel| {
        let cells = guide.scene(&[]).cells;
        let of = |x: std::ops::Range<i32>, from: i32| {
            let key =
                |c: &&tessera_ui::panel::Cell| c.radius == 8 && x.contains(&c.x) && c.y > from;
            cells.iter().find(key).unwrap().y
        };
        (of(24..25, 50), of(174..175, 50))
    };
    guide.bands.remove(0);
    let (hold, row) = first_keys(&guide);
    assert_eq!(hold, row, "below the headings");
    let full = panel("en").scene(&[]);
    let card = full.cells.iter().find(|c| c.radius == 12).unwrap();
    let hold = full
        .cells
        .iter()
        .find(|c| c.x == 24 && c.radius == 8)
        .unwrap();
    assert_eq!(hold.y, card.y);
}

#[test]
fn edit_action_has_room_for_button_chrome_and_descenders() {
    let scene = panel("en").scene(&[]);
    let edit = scene.cells.iter().find(|c| c.edit).unwrap();
    let esc = scene.cells.iter().find(|c| c.text == "Esc").unwrap();
    assert_eq!(edit.height, 36);
    assert_eq!((edit.fill, edit.centers()), (None, true));
    assert!(edit.width < 200, "as wide as its text: {}", edit.width);
    assert_eq!(edit.x + edit.width, scene.width - 14);
    assert_eq!(edit.y + edit.height / 2, esc.y + esc.height / 2);
}

#[test]
fn a_window_without_a_clear_part_gives_the_badge_its_room_inside_the_panel() {
    let plain = panel("en").scene(&[]);
    let inside = plain.clone().without_clear_window(Platform::Linux);
    let room = inside.height - plain.height;
    let look = tessera_ui::hud::HUD_CARD;
    let more = look.without_clear_window(Platform::Linux).padding_top - look.padding_top;
    assert_eq!(room, more as i32);
    assert_eq!(inside.cells[0].height, inside.height);
    assert_eq!((inside.cells[0].y, inside.cells[0].radius), (0, 0));
    let cut = plain.clone().without_clear_window(Platform::Windows);
    assert_eq!(cut.cells[0].radius, plain.cells[0].radius);
    for (new, old) in inside.cells.iter().zip(&plain.cells).skip(1) {
        assert_eq!((new.y, new.height), (old.y + room, old.height));
    }
}
