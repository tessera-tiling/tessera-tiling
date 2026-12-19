// SPDX-License-Identifier: GPL-3.0-or-later
//! Realized keyboard and accessibility behavior of the Preferences window: native key presses go
//! through the toolkit's own input path, and what the window does with them is read back from the
//! live widgets and the platform accessibility tree (AT-SPI, AX or UI Automation). The provider
//! supplies input and observation only ([`NativeKeyboard`]); the scenario and every expected
//! value are the core's ([`assert_keyboard_conforms`]).

use std::fmt::Debug;

use tessera_i18n::Localizer;

use crate::SectionId;
use crate::preferences::chord::NamedKey;
use crate::preferences::pages::dialogs::DialogRequest;
use crate::preferences::pages::shell::{nav_item_id, shell};
use crate::preferences::pages::shell_state::OPENING_PAGE;
use crate::toolkit::id::NodeId;
use crate::toolkit::profile::{Profile, RoleSite};

/// What the platform accessibility tree exposes of one control.
#[derive(Clone, Debug, PartialEq)]
pub struct AccessibleFacts<R> {
    /// The role an assistive technology announces, in the provider's profile terms.
    pub role: R,
    /// The name an assistive technology reads.
    pub name: String,
    /// Whether the control accepts input.
    pub enabled: bool,
}

/// Native input into, and live observation of, a provider's Preferences window. The window runs
/// its own production controller: the provider only delivers native input and reads back what
/// the live widgets and the accessibility tree show.
pub trait NativeKeyboard {
    /// How the provider's profile names a native component.
    type Role: Debug + PartialEq;

    /// Opens the window as the reader asks for it (no page named).
    fn open(&mut self);
    /// Whether the window is on screen.
    fn visible(&self) -> bool;
    /// The node whose native widget holds the keyboard focus.
    fn focused(&self) -> Option<NodeId>;
    /// Whether the native question surface is open.
    fn question_open(&self) -> bool;
    /// Hands the window's controller the neutral request a control of the window makes when it
    /// asks `request`, with the focus to go back to `focus_return` after.
    fn ask(&mut self, request: DialogRequest, focus_return: Option<NodeId>);
    /// Delivers a native press of `key` to the focused widget (in the question when one is
    /// open) through the toolkit's own event path, and runs the work it queues.
    fn press(&mut self, key: NamedKey);
    /// What the platform accessibility tree exposes of the control realizing `id`; `None` when
    /// it exposes nothing.
    fn accessible(&self, id: &NodeId) -> Option<AccessibleFacts<Self::Role>>;
    /// Closes the window.
    fn close(&mut self);
}

fn check<H: NativeKeyboard>(name: &str, host: &H, ok: impl FnOnce(&H) -> bool) {
    assert!(ok(host), "keyboard conformance: step `{name}` failed");
}

/// The sidebar row of `section` as the platform accessibility tree must expose it: the core's
/// name, the role the profile gives that node, enabled.
fn assert_row_exposed<P, H>(host: &H, section: SectionId, localizer: &Localizer)
where
    P: Profile,
    P::Role: Debug + PartialEq,
    H: NativeKeyboard<Role = P::Role>,
{
    let tree = shell(|_| true, section, None);
    let id = nav_item_id(section);
    let node = tree
        .get(&id)
        .expect("the shell holds the row of every section");
    let parent = tree
        .nodes()
        .find(|candidate| candidate.children.iter().any(|child| child.id == id))
        .map(|parent| parent.kind);
    let expected = AccessibleFacts {
        role: P::role_at(&RoleSite::of_tree(node, parent)),
        name: node
            .accessible_name
            .as_ref()
            .or(node.text.as_ref())
            .expect("a section row is named")
            .resolve(localizer),
        enabled: true,
    };
    let exposed = host.accessible(&id);
    assert_eq!(
        exposed.as_ref(),
        Some(&expected),
        "keyboard conformance: the accessibility tree exposes {id:?} as {exposed:?}"
    );
}

/// Runs the keyboard scenario on `host`: focus enters the window on the opening row, which the
/// accessibility tree names as the core does; a question takes the focus; a native Escape closes
/// it and gives the focus back to the control that asked; a native Return activates the
/// question's default answer and gives the focus back too.
pub fn assert_keyboard_conforms<P, H>(host: &mut H, localizer: &Localizer)
where
    P: Profile,
    P::Role: Debug + PartialEq,
    H: NativeKeyboard<Role = P::Role>,
{
    host.open();
    let asking = nav_item_id(OPENING_PAGE);
    check("focus enters the opening row", host, |h| {
        h.visible() && h.focused() == Some(asking.clone())
    });
    assert_row_exposed::<P, H>(host, OPENING_PAGE, localizer);

    for (key, name) in [(NamedKey::Escape, "Escape"), (NamedKey::Return, "Return")] {
        host.ask(DialogRequest::ResetLayouts, Some(asking.clone()));
        check(
            &format!("the question takes the focus ({name})"),
            host,
            |h| h.question_open() && h.focused() != Some(asking.clone()),
        );
        host.press(key);
        check(
            &format!("a native {name} closes the question and restores the focus"),
            host,
            |h| !h.question_open() && h.visible() && h.focused() == Some(asking.clone()),
        );
    }
    assert_row_exposed::<P, H>(host, OPENING_PAGE, localizer);
    host.close();
}
