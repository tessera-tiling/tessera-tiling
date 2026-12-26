// SPDX-License-Identifier: GPL-3.0-or-later
//! The shared provider contract (`tessera_ui_test_support::conformance`) against the
//! OS-neutral and model providers: the in-memory backends and the explicit `Unsupported*` providers. The Linux providers run it in
//! `provider_conformance_linux`.

/// The peer conformance and page-contract tests, run with the provider contract.
#[path = "../ui_d/conformance_peers.rs"]
mod peers;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use tessera_i18n::Localizer;
use tessera_ui::ApplicationHandle;
use tessera_ui::autostart::UnsupportedAutostartProvider;
use tessera_ui::notification::{NativeNotificationProvider, NotificationError};
use tessera_ui::preferences::pages::rules;
use tessera_ui::preferences::{OpenWindows, PreferencesModel, RulesState};
use tessera_ui::provider::priority;
use tessera_ui::toolkit::component::{NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::tray::{
    NativeTrayBackend, NativeTrayProvider, TrayAction, TrayActionCallback, TrayAvailability,
    TrayError, TrayFailure, TrayIcon, UnsupportedTrayProvider,
};
use tessera_ui_test_support::adapters::{
    InMemoryTrayBackend, in_memory_notification, unavailable_notification, unavailable_tray,
};
use tessera_ui_test_support::conformance;

/// A status bar whose "menu click" the test fires: it keeps the sink the
/// provider hands the backend, as the native hosts do.
#[derive(Clone, Default)]
struct ClickableBackend {
    inner: InMemoryTrayBackend,
    sink: Arc<Mutex<Option<TrayActionCallback>>>,
}

impl ClickableBackend {
    fn click(&self, action: TrayAction) {
        let sink = self
            .sink
            .lock()
            .unwrap()
            .clone()
            .expect("spawn set the sink");
        sink(action);
    }
}

impl NativeTrayBackend for ClickableBackend {
    fn availability(&self) -> TrayAvailability {
        NativeTrayBackend::availability(&self.inner)
    }
    fn set_action_sink(&self, on_action: TrayActionCallback) {
        *self.sink.lock().unwrap() = Some(on_action);
    }
    fn publish(&self, icon: TrayIcon, tree: &Tree, localizer: &Localizer) -> Result<(), TrayError> {
        self.inner.publish(icon, tree, localizer)
    }
    fn remove(&self) -> Result<(), TrayError> {
        self.inner.remove()
    }
}

/// The rows-actions table names every searchable row of `SECTIONS`, once.
#[test]
fn the_rows_actions_table_covers_every_section_row() {
    conformance::preference_rows_cover_the_sections();
}

/// A set of anchors with a row dropped, or one swapped for another, is caught.
#[test]
#[should_panic(expected = "anchors out of step")]
fn a_dropped_row_is_caught() {
    let expected = conformance::section_control_ids();
    let mut found = expected.clone();
    found.pop();
    conformance::anchors_match(&expected, &found);
}

#[test]
#[should_panic(expected = "anchors out of step")]
fn a_swapped_anchor_is_caught() {
    let expected = conformance::section_control_ids();
    let mut found = expected.clone();
    found[0] = found[1].clone();
    conformance::anchors_match(&expected, &found);
}

#[test]
fn the_declared_anchors_match_themselves() {
    let expected = conformance::section_control_ids();
    conformance::anchors_match(&expected, &expected);
    let searchable = conformance::searchable_anchors();
    conformance::anchors_match(&searchable, &searchable);
}

#[test]
fn unsupported_autostart_is_explicit() {
    conformance::autostart_unsupported(&UnsupportedAutostartProvider::new("freebsd"), "freebsd");
}

#[test]
fn in_memory_tray_conforms() {
    let backend = ClickableBackend::default();
    let provider = NativeTrayProvider::with_backend(Arc::new(backend.clone()));
    conformance::tray_lifecycle(&provider, Some(&|action| backend.click(action)));
}

#[test]
fn unavailable_and_unsupported_trays_refuse_explicitly() {
    let reason = TrayError::ServiceUnavailable(TrayFailure::Host("no shell".to_owned()));
    for provider in [
        &unavailable_tray(reason.clone()) as &dyn tessera_ui::TrayProvider,
        // The `Default` provider has no native host wired in.
        &NativeTrayProvider::default(),
    ] {
        assert!(matches!(
            conformance::tray_refuses(provider),
            TrayError::ServiceUnavailable(_) | TrayError::Unsupported(_)
        ));
    }
    assert_eq!(
        conformance::tray_refuses(&UnsupportedTrayProvider::new("freebsd")),
        TrayError::Unsupported("freebsd")
    );
}

#[test]
fn in_memory_notifications_conform() {
    let (provider, backend) = in_memory_notification();
    conformance::notification_delivers(&provider, &|| backend.delivered());
}

#[test]
fn unavailable_and_unsupported_notifications_refuse_explicitly() {
    let reason = NotificationError::DeliveryFailed("denied".to_owned());
    assert_eq!(
        conformance::notification_refuses(&unavailable_notification(reason.clone())),
        reason
    );
    // `Default` has no native API wired in.
    assert_eq!(
        conformance::notification_refuses(&NativeNotificationProvider::default()),
        NotificationError::UnsupportedPlatform
    );
}

/// The rank of each provider is one reading: Qt over libadwaita over plain GTK, so a session
/// that two providers serve picks the toolkit of its desktop, and the platform providers,
/// alone on their platform, never tie with a provider of another one.
#[test]
fn the_provider_priorities_order_the_toolkits_of_one_platform() {
    // A relation between constants, so the compiler can check it as well as this test.
    const { assert!(priority::QT > priority::ADWAITA) };
    const { assert!(priority::ADWAITA > priority::GTK) };
}

/// A provider draws the rules page from its tree, so the text of an empty list is the
/// tree's: a list with no rule always carries the empty block with a title and a hint, in
/// both lists. A provider that omits them has nothing to show, so the contract lives here
/// and no provider's own test repeats it.
#[test]
fn an_empty_rule_list_always_says_what_goes_in_it() {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let mut model = PreferencesModel::new(&localizer);
    model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    let state = RulesState::new(
        model.clone(),
        localizer,
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
    );
    let window = NodeId::root(Surface::Preferences).child("window");
    let content = window.child("content");
    let page = rules::page(&content, &state, &model, None, None);
    let tree = Tree::new(
        TreeNode::new(window, NodeKind::Window)
            .with_child(TreeNode::new(content.clone(), NodeKind::Page).with_child(page)),
    )
    .expect("the page ids are unique and nested");
    let page = rules::page_id(&content);
    for list in ["exceptions", "areas"] {
        let blank = page.child(list).child("list").child("empty");
        let title = blank.child("title");
        let title = tree.get(&title).unwrap_or_else(|| panic!("{title} exists"));
        assert!(title.text.is_some(), "{blank} names what the list is for");
        let hint = blank.child("hint");
        let hint = tree.get(&hint).unwrap_or_else(|| panic!("{hint} exists"));
        assert!(hint.text.is_some(), "{} says what goes in it", hint.id);
    }
}

#[test]
fn a_provider_without_a_clipboard_reports_a_typed_failure() {
    let application = ApplicationHandle::from_runtime(conformance::NoopRuntime);
    let reported = Rc::new(RefCell::new(None));
    let sink = reported.clone();
    application.copy_to_clipboard("hello", move |result| {
        *sink.borrow_mut() = Some(result);
    });
    let result = reported
        .borrow_mut()
        .take()
        .expect("a runtime without a clipboard answers the copy at once");
    let failure = result.expect_err("a copy without a clipboard is refused");
    assert_eq!(
        failure.message_id,
        tessera_i18n::ids::ERROR_UI_CLIPBOARD_FAILED
    );
    assert_eq!(failure.to_string(), "error-ui-clipboard-failed");
}

#[test]
fn each_clipboard_failure_kind_names_its_catalog_message_and_keeps_the_cause() {
    use tessera_ui::ClipboardFailure;

    for (kind, id) in [
        (
            ClipboardFailure::Refused,
            tessera_i18n::ids::ERROR_UI_CLIPBOARD_FAILED,
        ),
        (
            ClipboardFailure::NoDisplay,
            tessera_i18n::ids::ERROR_UI_CLIPBOARD_NO_DISPLAY,
        ),
        (
            ClipboardFailure::NotKept,
            tessera_i18n::ids::ERROR_UI_CLIPBOARD_NOT_KEPT,
        ),
    ] {
        let failure = kind.failure("the cause the runtime reported");
        assert_eq!(failure.message_id, id, "{kind:?}");
        assert_eq!(failure.reason, "the cause the runtime reported");
    }
}

/// The rows of the table, driven through the state the core owns for each page, report the
/// change the table says and the refusal the core declares. A library runs the same operator
/// with its own profile; it writes no driver of its own.
struct Plain;

impl tessera_ui::toolkit::profile::Profile for Plain {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = NodeKind;
    const FEW_OPTIONS: usize = 3;

    fn role(kind: NodeKind) -> NodeKind {
        kind
    }

    fn sidebar_role() -> NodeKind {
        NodeKind::Sidebar
    }
}

#[test]
fn every_row_of_the_table_is_driven_through_the_state_of_its_page() {
    struct Built<'a> {
        prefs: &'a tessera_ui::preferences::PreferencesModel,
        localizer: &'a Rc<Localizer>,
    }
    impl conformance::BuiltAnchors for Built<'_> {
        fn built_anchors(&self) -> Vec<String> {
            conformance::state_built_anchors::<Plain>(self.prefs, self.localizer)
        }
    }
    let mut prefs = tessera_ui::view_model::UiModel::for_locale("en").preferences;
    prefs.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    // The overlay switches apply only to the overlay channel and the smart margins only to the
    // window margins; a disabled control refuses input by design.
    prefs.general.notification_style = tessera_settings::NotificationStyle::Hud;
    prefs.general.window_margins = true;
    let localizer = Rc::new(Localizer::with_locale("en"));
    let mut operate = conformance::operate_through_state::<Plain>(&prefs, &localizer);
    // The rows the pages do not draw under the model the tests drive, with the code that drops
    // each; the core draws no other gap.
    conformance::provider_rows_conform(
        &localizer,
        &Built {
            prefs: &prefs,
            localizer: &localizer,
        },
        conformance::page_conditions(),
        &mut *operate,
    );
}
