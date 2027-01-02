// SPDX-License-Identifier: GPL-3.0-or-later
//! The AppKit rows against the shared rows-actions table (`tessera_ui_test_support::conformance`).
//! The table runs through the state each page owns (`operate_through_state`) under the
//! AppKit profile. Peers of the window report what the reader did to that state.
//! Rows the window has no control for are declared, not silent.

#![cfg(target_os = "macos")]
use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::preferences::OpenWindows;
use tessera_ui::preferences::edit::{ControlId, Edit};
use tessera_ui::preferences::pages::areas_state::AreasPageState;
use tessera_ui::preferences::pages::driver::PageEffect;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::view_model::UiModel;
use tessera_ui_macos::AppKitProfile;
use tessera_ui_test_support::conformance::{
    RowInput, operate_through_state, provider_rows_conform,
};

const AUTO_BACK_AND_FORTH: &str = "session.workspace-auto-back-and-forth";

fn preferences_content() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
}

fn operate_workspace_switch(
    prefs: &tessera_ui::preferences::PreferencesModel,
    anchor: &str,
    input: RowInput<'_>,
) -> Option<
    Result<tessera_ui::preferences::PreferencesChange, tessera_ui::preferences::ChangeFailure>,
> {
    if anchor != AUTO_BACK_AND_FORTH {
        return None;
    }
    let RowInput::Toggle(on) = input else {
        return None;
    };
    let mut snapshot = prefs.clone();
    snapshot.general.workspace_auto_back_and_forth = !on;
    let mut state = AreasPageState::new(
        preferences_content(),
        Box::new(move || (snapshot.clone(), OpenWindows::default())),
    );
    let control = state
        .tree()
        .nodes()
        .find(|node| node.anchor.as_deref() == Some(ControlId::WorkspaceAutoBackAndForth.id()))?
        .id
        .clone();
    state
        .on_event(&control, Edit::Toggle(on))
        .into_iter()
        .find_map(|effect| {
            if let PageEffect::Submit(change) = effect {
                Some(Ok(change))
            } else {
                None
            }
        })
}

/// The provider's built controls: the anchors of the real control tree the AppKit profile
/// builds for the model the tests drive.
struct Built<'a> {
    prefs: &'a tessera_ui::preferences::PreferencesModel,
    localizer: &'a std::rc::Rc<Localizer>,
}
impl tessera_ui_test_support::conformance::BuiltAnchors for Built<'_> {
    fn built_anchors(&self) -> Vec<String> {
        tessera_ui_test_support::conformance::state_built_anchors::<AppKitProfile>(
            self.prefs,
            self.localizer,
        )
    }
}

/// The rows the AppKit window leaves out beyond the conditions every page has, each with the
/// reason. Empty while the shared conditions name every gap; `shortcuts.command` needs no
/// entry — the tree of the Shortcuts page declares the per-command shortcut anchors, which
/// cover the row (`is_shortcut_anchor`). `rules.area-order` and `shortcuts.modifier-group` are
/// persisted rows without a `drive`: the table skips them.
const WINDOW_EXEMPTS: &[(&str, &str)] = &[];

/// The AppKit profile conforms to the shared rows-actions table.
/// Every row is operated through the state of its page.
/// A refusal the core declares shows under the row of the tree.
#[test]
fn appkit_rows_conform_to_the_shared_table() {
    let mut prefs = UiModel::for_locale("en").preferences;
    prefs.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    // Overlay switches apply only to the overlay channel. Smart margins apply only when
    // window margins are on. A disabled control refuses input by design.
    prefs.general.notification_style = tessera_settings::NotificationStyle::Hud;
    prefs.general.window_margins = true;
    let localizer = Rc::new(Localizer::with_locale("en"));
    let mut appkit_operate = operate_through_state::<AppKitProfile>(&prefs, &localizer);
    let mut operate = |anchor: &str, input: RowInput<'_>| {
        operate_workspace_switch(&prefs, anchor, input).or_else(|| appkit_operate(anchor, input))
    };
    // The rows the pages do not draw under the model the tests drive (the shared conditions)
    // and those the AppKit window leaves out, with the code that drops each.
    let exempt: Vec<(&str, &str)> = tessera_ui_test_support::conformance::page_conditions()
        .iter()
        .copied()
        .chain(WINDOW_EXEMPTS.iter().copied())
        .collect();
    provider_rows_conform(
        &localizer,
        &Built {
            prefs: &prefs,
            localizer: &localizer,
        },
        &exempt,
        &mut operate,
    );
}
