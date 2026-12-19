// SPDX-License-Identifier: GPL-3.0-or-later
//! What the notification-area popup menu contains, decided without Win32: the entry list with
//! its command ids and check marks, the icon tooltip, and the action behind a chosen command.
//! `winui::flyout` turns a [`MenuPlan`] into the WinUI flyout and nothing else.

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::{ShortcutPart, TrayAction, TrayMenuItem};
use tessera_ui_tables::windows::{
    VK_BACK, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_F1, VK_HOME, VK_INSERT, VK_LEFT,
    VK_PAGE_DOWN, VK_PAGE_UP, VK_RETURN, VK_RIGHT, VK_SPACE, VK_TAB, VK_UP,
};

/// One popup: its entries in order.
#[derive(Debug, PartialEq)]
#[doc(hidden)]
pub struct MenuPlan<'a> {
    pub entries: Vec<MenuEntry<'a>>,
}

use tessera_ui::tray::{self as plan, Mark};

/// One popup entry. `id` is the 1-based command id of an enabled actionable entry, `0` for an
/// entry that does nothing.
#[derive(Debug, PartialEq)]
#[doc(hidden)]
pub enum MenuEntry<'a> {
    Separator,
    Command {
        label: &'a str,
        id: usize,
        grayed: bool,
        checked: bool,
        /// The text after the tab: the reason the entry needs the user when the tree gives one
        /// (its shortcut would not act then), else the shortcut in words (`Ctrl+Alt+Shift+T`).
        shortcut: Option<String>,
        /// The layout the entry stands for: its thumbnail is the menu image.
        layout: Option<LayoutId>,
        /// The mark the entry draws: a check for a checkable action or a chosen entry, a radio
        /// bullet for a member of a single-choice group.
        mark: Mark,
    },
    Popup {
        label: &'a str,
        grayed: bool,
        checked: bool,
        plan: MenuPlan<'a>,
    },
}

/// How a platform names one shortcut part (`GetKeyNameTextW`), `None` to keep the English word.
#[doc(hidden)]
pub type PartNamer<'n> = &'n dyn Fn(ShortcutPart<'_>) -> Option<String>;

/// What `GetKeyNameTextW` needs to name a shortcut part, decided without Win32.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[doc(hidden)]
pub enum KeyLookup {
    /// A key identified by its hardware scan code (the modifiers).
    Scan { scan: u32, extended: bool },
    /// A key with a fixed virtual-key code.
    Virtual { vk: u16, extended: bool },
}

/// Where `GetKeyNameTextW` finds the name of `part`; `None` for a key name that has no
/// virtual-key code here (it then keeps the accelerator's own spelling).
#[doc(hidden)]
pub fn key_lookup(part: ShortcutPart<'_>) -> Option<KeyLookup> {
    let scan = |scan, extended| Some(KeyLookup::Scan { scan, extended });
    let virtual_key = |vk, extended| Some(KeyLookup::Virtual { vk, extended });
    match part {
        ShortcutPart::Control => scan(0x1D, false),
        ShortcutPart::Alt => scan(0x38, false),
        ShortcutPart::Shift => scan(0x2A, false),
        ShortcutPart::Super => scan(0x5B, true),
        ShortcutPart::Key(key) => {
            // The key the hotkey registration binds: `RegisterHotKey` gets VK_A..VK_Z and VK_0..VK_9
            // for these (`tessera-backend-windows` `virtual_key`), so the hint names that same
            // key. Punctuation is left to the accelerator's spelling: the registration binds a
            // US-layout code there and a layout lookup (`VkKeyScanW`) can name another key.
            let mut chars = key.chars();
            if let (Some(only), None) = (chars.next(), chars.next()) {
                return only.is_ascii_alphanumeric().then(|| KeyLookup::Virtual {
                    vk: u16::from(only.to_ascii_uppercase() as u8),
                    extended: false,
                });
            }
            match key {
                "BackSpace" => virtual_key(VK_BACK as u16, false),
                "Tab" => virtual_key(VK_TAB as u16, false),
                "Return" => virtual_key(VK_RETURN as u16, false),
                "Escape" => virtual_key(VK_ESCAPE as u16, false),
                "space" => virtual_key(VK_SPACE as u16, false),
                "Page_Up" => virtual_key(VK_PAGE_UP as u16, true),
                "Page_Down" => virtual_key(VK_PAGE_DOWN as u16, true),
                "End" => virtual_key(VK_END as u16, true),
                "Home" => virtual_key(VK_HOME as u16, true),
                "Left" => virtual_key(VK_LEFT as u16, true),
                "Up" => virtual_key(VK_UP as u16, true),
                "Right" => virtual_key(VK_RIGHT as u16, true),
                "Down" => virtual_key(VK_DOWN as u16, true),
                "Insert" => virtual_key(VK_INSERT as u16, true),
                "Delete" => virtual_key(VK_DELETE as u16, true),
                _ => {
                    let number: u16 = key.strip_prefix('F')?.parse().ok()?;
                    (1..=24).contains(&number).then(|| KeyLookup::Virtual {
                        vk: (VK_F1 as u16) + number - 1,
                        extended: false,
                    })
                }
            }
        }
    }
}

/// The `lParam` of `GetKeyNameTextW`: the scan code in bits 16-23, the extended-key flag in bit 24.
#[doc(hidden)]
pub const fn key_name_lparam(scan: u32, extended: bool) -> i32 {
    ((scan << 16) | if extended { 1 << 24 } else { 0 }) as i32
}

/// Realizes the shared plan as Windows entries, with one-based command ids and native key names.
#[doc(hidden)]
pub fn plan_menu<'a>(
    items: &'a [TrayMenuItem],
    actions: &mut Vec<TrayAction>,
    localizer: &Localizer,
    names: PartNamer<'_>,
) -> MenuPlan<'a> {
    let (entries, mut planned_actions) = plan::plan_menu(items);
    let first_id = actions.len() + 1;
    actions.append(&mut planned_actions);
    realize_level(entries, first_id, localizer, names)
}

fn realize_level<'a>(
    entries: Vec<plan::MenuEntry<'a>>,
    first_id: usize,
    localizer: &Localizer,
    names: PartNamer<'_>,
) -> MenuPlan<'a> {
    let entries = entries
        .into_iter()
        .map(|entry| match entry {
            plan::MenuEntry::Separator => MenuEntry::Separator,
            plan::MenuEntry::Item {
                title,
                enabled,
                checked,
                submenu: Some(children),
                ..
            } => MenuEntry::Popup {
                label: title,
                grayed: !enabled,
                checked,
                plan: realize_level(children, first_id, localizer, names),
            },
            plan::MenuEntry::Item {
                title,
                enabled,
                checked,
                tag,
                shortcut,
                attention,
                layout,
                mark,
                ..
            } => MenuEntry::Command {
                label: title,
                id: tag.map_or(0, |tag| first_id + tag as usize),
                grayed: !enabled,
                checked,
                shortcut: attention
                    .map(str::to_owned)
                    .or_else(|| shortcut.map(|hint| hint.display_with(localizer, names))),
                layout,
                mark,
            },
        })
        .collect();
    MenuPlan { entries }
}

/// Asks the core's restore question and delivers its answer to the core's dialog state.
pub fn reset_layouts<E>(
    on_change: Box<
        dyn Fn(
            tessera_ui::preferences::PreferencesChange,
        ) -> Result<(), tessera_ui::preferences::ChangeFailure>,
    >,
    show: impl FnOnce(
        &tessera_ui::toolkit::component::TreeNode,
    ) -> Result<tessera_ui::toolkit::id::NodeId, E>,
) -> Result<
    Result<
        tessera_ui::preferences::pages::dialogs::DialogResult,
        tessera_ui::preferences::ChangeFailure,
    >,
    E,
> {
    use tessera_ui::preferences::edit::Edit;
    use tessera_ui::preferences::pages::dialogs::{DialogRequest, DialogResult, DialogsState};

    let mut state = DialogsState::new();
    state
        .open(DialogRequest::ResetLayouts)
        .expect("a new dialog state is empty");
    let question = state.tree().expect("the reset question is open").root();
    let answer = show(question)?;
    // A confirmed restore comes back as the change to send; the tray sends it itself.
    Ok(match state.on_event(&answer, Edit::Press) {
        DialogResult::Submit(change) => {
            on_change(change.clone()).map(|()| DialogResult::Submit(change))
        }
        other => Ok(other),
    })
}
