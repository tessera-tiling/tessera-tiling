// SPDX-License-Identifier: GPL-3.0-or-later
//! The open tray menu against the menu of the core; each desktop supplies the real panel.

use std::sync::Arc;
use std::time::{Duration, Instant};

use tessera_backend_test_support::assert_eq;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::Design;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::tray::{tray_items, tray_menu};
use tessera_ui::tray::{TrayMenuItem, TrayMenuModel, TrayProvider};

/// An entry of an open menu: its text, whether it has the mark and whether it can be chosen.
pub type Entry = (String, bool, bool);

#[derive(Clone, Copy)]
pub enum Key {
    Down,
    Left,
    Right,
    Escape,
}

/// The panel of a desktop, used as a person uses it and read as a screen reader reads it.
pub trait Panel {
    /// The middle of each Tessera icon; `None` while the panel cannot be read.
    fn icons(&mut self) -> Option<Vec<(i32, i32)>>;
    fn click(&mut self, at: (i32, i32));
    fn menus(&mut self) -> Vec<Vec<Entry>>;
    fn press(&mut self, key: Key);
    /// The entry that took the keyboard since the last [`Panel::press`].
    fn focus(&mut self) -> Option<String>;
}

const SOON: Duration = Duration::from_secs(6);

fn until<T>(within: Duration, mut ask: impl FnMut() -> Option<T>) -> Option<T> {
    let deadline = Instant::now() + within;
    loop {
        if let Some(found) = ask() {
            return Some(found);
        }
        if Instant::now() > deadline {
            return None;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// A panel does not read out the isolates around a value.
fn plain(label: &str) -> String {
    label.replace(['\u{2068}', '\u{2069}'], "")
}

/// Waits for the open menu whose entries are those of `items`.
fn read(panel: &mut impl Panel, items: &[TrayMenuItem], what: &str) {
    let expected: Vec<Entry> = items
        .iter()
        .filter(|item| !item.is_separator())
        .map(|item| (plain(&item.label), item.checked, item.enabled))
        .collect();
    let mut last = Vec::new();
    let found = until(SOON, || {
        last = panel.menus();
        for (text, ..) in last.iter_mut().flatten() {
            *text = plain(text);
        }
        last.contains(&expected).then_some(())
    });
    assert!(
        found.is_some(),
        "{what}: the panel shows {last:#?} and the core gives {expected:#?}"
    );
}

/// Presses `key` and gives the entry that has the keyboard then; `None` when it stays where it was.
fn step(panel: &mut impl Panel, key: Key) -> Option<String> {
    panel.press(key);
    let focus = until(Duration::from_secs(2), || panel.focus());
    focus.map(|text| plain(&text))
}

/// Goes through the open menu of `items` with the keys, and into each submenu: the keyboard goes to
/// every entry that can be chosen, in the order of the core.
fn walk(panel: &mut impl Panel, items: &[TrayMenuItem], first: Option<String>) {
    let entries = items.iter().filter(|item| !item.is_separator());
    let (able, off): (Vec<_>, Vec<_>) = entries.partition(|item| item.enabled);
    let mut at = first;
    for (index, entry) in able.into_iter().enumerate() {
        if index > 0 {
            at = step(panel, Key::Down);
        }
        // Plasma stops on an entry that is off as well.
        for passed in &off {
            if at.as_deref() == Some(&*plain(&passed.label)) {
                at = step(panel, Key::Down);
            }
        }
        let text = plain(&entry.label);
        assert_eq!(at.as_ref(), Some(&text), "the next entry the keys reach");
        if entry.is_submenu() {
            // Plasma drops a Right that comes while the menu still opens.
            let inside = until(SOON, || step(panel, Key::Right));
            read(panel, entry.children(), &text);
            walk(panel, entry.children(), inside);
            step(panel, Key::Left);
        }
    }
}

/// Fails when the panel drops, renames or reorders an entry, when a check mark or a disabled entry
/// differs from the menu of the core, and when the keys cannot reach an entry.
pub fn the_open_menu_is_the_menu_of_the_core(
    panel: &mut impl Panel,
    provider: &dyn TrayProvider,
    design: Design,
) {
    let words = Arc::new(Localizer::with_locale("en"));
    let drawn = DrawnValues::for_design(design);
    let strangers = until(SOON, || panel.icons()).expect("the panel can be read");
    assert!(strangers.is_empty(), "another Tessera is in the panel");
    // The second menu has entries that are off and one that lost its mark.
    for organizes in [true, false] {
        let model = TrayMenuModel::new(
            organizes,
            LayoutId::Tall,
            vec![LayoutId::Tall, LayoutId::Wide],
        );
        let tree = tray_menu(&model);
        let items = tray_items(&tree, &words);
        let tray = provider
            .spawn(
                model.icon(),
                &tree,
                &drawn,
                Arc::clone(&words),
                Arc::new(|_| {}),
            )
            .expect("the panel takes the icon");
        let icon = until(SOON, || panel.icons()?.pop()).expect("the icon is in the panel");
        panel.click(icon);
        read(panel, &items, "the menu of the icon");
        let first = step(panel, Key::Down);
        walk(panel, &items, first);
        panel.press(Key::Escape);
        tray.shutdown().expect("the icon goes");
        assert!(
            until(SOON, || panel.icons()?.is_empty().then_some(())).is_some(),
            "the icon leaves the panel"
        );
    }
}
