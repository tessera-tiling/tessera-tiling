// SPDX-License-Identifier: GPL-3.0-or-later
//! The panel indicator of the GNOME extension as a tray provider: it is chosen only while the
//! extension announces it and confirms the first publication, it declines with `Unsupported`
//! in every other case (the caller's own StatusNotifierItem tray shows instead), it renders the
//! neutral menu model (the same entries, localized, with their shortcut hints and layout
//! thumbnails) and it hands the picked entry back as the action the model carries.
#![cfg(target_os = "linux")]

use std::sync::{Arc, Mutex};

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::tray::{tooltip_text, tray_items, tray_menu};
use tessera_ui::tray::{
    ActivationSink, IndicatorKind, IndicatorLimits, ShellChannelError, ShellIndicatorChannel,
    TrayAction, TrayActionCallback, TrayError, TrayHandle, TrayMenuModel, TrayProvider,
    TrayShortcut,
};
use tessera_ui_platform_freedesktop::gnome::{
    GnomeIndicatorProvider, IndicatorItem, IndicatorPublish,
};
use tessera_ui_test_support::assert_eq;

#[derive(Default)]
struct PanelLog {
    published: Vec<IndicatorPublish>,
    removals: usize,
    sink: Option<ActivationSink>,
}

struct FakePanel {
    available: bool,
    refuse: Mutex<bool>,
    log: Mutex<PanelLog>,
}

impl FakePanel {
    fn new(available: bool) -> Arc<Self> {
        Arc::new(Self {
            available,
            refuse: Mutex::new(false),
            log: Mutex::default(),
        })
    }

    fn pick(&self, publish_seq: u64, id: u32) {
        let sink = self.log.lock().unwrap().sink.clone().expect("a sink");
        sink(publish_seq, id);
    }
}

impl ShellIndicatorChannel for FakePanel {
    fn available(&self) -> bool {
        self.available
    }
    fn limits(&self) -> IndicatorLimits {
        IndicatorLimits {
            max_items: 64,
            max_depth: 2,
            max_text: 256,
            image_width: 30,
            image_height: 19,
        }
    }
    fn set_sink(&self, sink: ActivationSink) {
        self.log.lock().unwrap().sink = Some(sink);
    }
    fn clear_sink(&self) {
        self.log.lock().unwrap().sink = None;
    }
    fn publish(&self, payload: &[u8]) -> Result<(), ShellChannelError> {
        if *self.refuse.lock().unwrap() {
            return Err(ShellChannelError::Refused("no".to_owned()));
        }
        let indicator = serde_json::from_slice(payload).expect("the payload is an indicator");
        self.log.lock().unwrap().published.push(indicator);
        Ok(())
    }
    fn remove(&self) -> Result<(), ShellChannelError> {
        self.log.lock().unwrap().removals += 1;
        Ok(())
    }
}

fn model() -> TrayMenuModel {
    TrayMenuModel::new(
        true,
        LayoutId::Tall,
        vec![LayoutId::Tall, LayoutId::Wide, LayoutId::Grid],
    )
    .with_toggle_shortcut(TrayShortcut::parse("<Super><Alt>t"))
}

fn localizer() -> Arc<Localizer> {
    Arc::new(Localizer::with_locale("en"))
}

struct Fixture {
    panel: Arc<FakePanel>,
    provider: GnomeIndicatorProvider<FakePanel>,
    actions: Arc<Mutex<Vec<TrayAction>>>,
    on_action: TrayActionCallback,
}

fn fixture(available: bool) -> Fixture {
    let panel = FakePanel::new(available);
    let provider = GnomeIndicatorProvider::new(Arc::clone(&panel));
    let actions = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&actions);
    let on_action: TrayActionCallback = Arc::new(move |action| sink.lock().unwrap().push(action));
    Fixture {
        panel,
        provider,
        actions,
        on_action,
    }
}

fn spawn(f: &Fixture) -> Result<Box<dyn TrayHandle>, TrayError> {
    f.provider.spawn(
        model().icon(),
        &tray_menu(&model()),
        &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
        localizer(),
        Arc::clone(&f.on_action),
    )
}

fn find<'a>(items: &'a [IndicatorItem], label: &str) -> &'a IndicatorItem {
    items
        .iter()
        .find(|item| item.label == label)
        .unwrap_or_else(|| panic!("no entry {label:?} in {items:#?}"))
}

#[test]
fn without_the_extension_indicator_spawn_declines_and_publishes_nothing() {
    let f = fixture(false);
    assert!(matches!(
        spawn(&f),
        Err(TrayError::Unsupported("gnome-indicator"))
    ));
    assert!(f.panel.log.lock().unwrap().published.is_empty());
}

#[test]
fn with_the_indicator_confirmed_spawn_publishes_the_indicator() {
    let f = fixture(true);
    let _handle = spawn(&f).unwrap();
    assert_eq!(f.panel.log.lock().unwrap().published.len(), 1);
}

#[test]
fn a_refused_indicator_is_taken_off_the_panel_and_declines() {
    let f = fixture(true);
    *f.panel.refuse.lock().unwrap() = true;
    assert!(matches!(
        spawn(&f),
        Err(TrayError::Unsupported("gnome-indicator"))
    ));
    assert_eq!(f.panel.log.lock().unwrap().removals, 1, "never both icons");
    assert!(f.panel.log.lock().unwrap().sink.is_none());
}

#[test]
fn a_failed_first_publication_starts_the_fallback_tray() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tessera_ui::toolkit::{component::Tree, drawn::DrawnValues};
    use tessera_ui::tray::{NoopTrayHandle, spawn_offered_or};

    struct Fallback(AtomicUsize);
    impl TrayProvider for Fallback {
        fn spawn(
            &self,
            _: tessera_ui::tray::TrayIcon,
            _: &Tree,
            _: &DrawnValues,
            _: Arc<Localizer>,
            _: TrayActionCallback,
        ) -> Result<Box<dyn TrayHandle>, TrayError> {
            self.0.fetch_add(1, Ordering::Relaxed);
            Ok(Box::new(NoopTrayHandle))
        }
    }
    let fixture = fixture(true);
    *fixture.panel.refuse.lock().unwrap() = true;
    let fallback = Fallback(AtomicUsize::new(0));
    let model = model();
    let tray = spawn_offered_or(
        Some(&fixture.provider),
        &fallback,
        model.icon(),
        &tray_menu(&model),
        &DrawnValues::DEFAULT,
        localizer(),
        Arc::clone(&fixture.on_action),
    );
    assert!(tray.is_ok(), "the fallback tray starts");
    assert_eq!(fallback.0.load(Ordering::Relaxed), 1);
    assert_eq!(fixture.panel.log.lock().unwrap().removals, 1);
}

#[test]
fn the_indicator_renders_the_neutral_model_localized() {
    let f = fixture(true);
    let _handle = spawn(&f).unwrap();
    let log = f.panel.log.lock().unwrap();
    let published = &log.published[0];
    let l = Localizer::with_locale("en");
    let model = model();
    assert_eq!(published.tooltip, tooltip_text(&tray_menu(&model), &l));
    assert!(published.organizing);
    let thumbnail = tessera_ui::thumbnail::layout_thumbnail(
        LayoutId::Tall,
        &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
    )
    .unwrap();
    let thumbnail_len = thumbnail.rgba.len();
    assert_eq!(
        published.icon_rgba, thumbnail.rgba,
        "the panel icon is the layout thumbnail"
    );

    // Every entry of the neutral model is there, in order, under its localized label.
    let neutral = tray_items(&tray_menu(&model), &l);
    let labels: Vec<&str> = published
        .items
        .iter()
        .filter(|item| item.kind != IndicatorKind::Separator)
        .map(|item| item.label.as_str())
        .collect();
    let expected: Vec<&str> = neutral
        .iter()
        .filter(|item| !item.is_separator)
        .map(|item| item.label.as_str())
        .collect();
    assert_eq!(labels, expected);

    let toggle = published
        .items
        .iter()
        .find(|item| item.kind == IndicatorKind::Check)
        .expect("organize windows is a check entry");
    assert!(toggle.checked);
    assert_eq!(toggle.shortcut.as_deref(), Some("Alt+Super+T"));

    let layouts = published
        .items
        .iter()
        .find(|item| item.kind == IndicatorKind::Submenu)
        .expect("the layout submenu");
    let choices: Vec<_> = layouts
        .children
        .iter()
        .filter(|item| item.kind == IndicatorKind::Radio)
        .collect();
    assert_eq!(choices.len(), 3, "one choice per layout of the cycle");
    let selected: Vec<_> = choices
        .iter()
        .filter(|item| item.checked)
        .map(|item| item.label.as_str())
        .collect();
    assert_eq!(selected, ["Main on left"]);
    assert!(
        choices
            .iter()
            .all(|c| c.thumbnail_rgba.len() == thumbnail_len),
        "layout thumbnails beside the choices"
    );
    assert!(
        published.items[0].kind == IndicatorKind::Header,
        "the state line is not clickable"
    );
    // Ids are unique, so an activation names one entry.
    let mut ids = Vec::new();
    fn collect(items: &[IndicatorItem], ids: &mut Vec<u32>) {
        for item in items {
            ids.push(item.id);
            collect(&item.children, ids);
        }
    }
    collect(&published.items, &mut ids);
    let mut sorted = ids.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), ids.len());
    let _ = find(&published.items, &neutral[0].label);
}

#[test]
fn an_activation_runs_the_action_of_the_entry_and_stale_ones_nothing() {
    let f = fixture(true);
    let handle = spawn(&f).unwrap();
    let toggle_id = {
        let log = f.panel.log.lock().unwrap();
        log.published[0]
            .items
            .iter()
            .find(|item| item.kind == IndicatorKind::Check)
            .unwrap()
            .id
    };
    f.panel.pick(1, toggle_id);
    assert_eq!(*f.actions.lock().unwrap(), vec![TrayAction::ToggleTiling]);

    let separator = f.panel.log.lock().unwrap().published[0]
        .items
        .iter()
        .find(|item| item.kind == IndicatorKind::Separator)
        .map(|item| item.id);
    if let Some(separator) = separator {
        f.panel.pick(1, separator);
    }
    f.panel.pick(1, 9999); // an entry nobody drew
    assert_eq!(
        f.actions.lock().unwrap().len(),
        1,
        "separators and unknown entries run nothing"
    );

    handle
        .update(
            model().icon(),
            &tray_menu(&model()),
            &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
        )
        .unwrap(); // publication 2
    f.panel.pick(1, toggle_id); // drawn from the old menu
    assert_eq!(
        f.actions.lock().unwrap().len(),
        1,
        "a stale publication runs nothing"
    );
    f.panel.pick(2, toggle_id);
    assert_eq!(f.actions.lock().unwrap().len(), 2);
}

/// The submenus of the indicator hold what the tree gives them, in order, and a pick inside one
/// runs that entry's action; picking the submenu itself runs nothing.
#[test]
fn the_submenu_entries_are_published_and_picked_like_the_top_level_ones() {
    let f = fixture(true);
    let _handle = spawn(&f).unwrap();
    let l = Localizer::with_locale("en");
    let neutral = tray_items(&tray_menu(&model()), &l);
    let items = f.panel.log.lock().unwrap().published[0].items.clone();
    let submenus: Vec<&IndicatorItem> = items
        .iter()
        .filter(|item| item.kind == IndicatorKind::Submenu)
        .collect();
    let declared: Vec<_> = neutral
        .iter()
        .filter(|item| !item.submenu.is_empty())
        .collect();
    assert_eq!(submenus.len(), 2, "layouts and help");
    assert_eq!(submenus.len(), declared.len());

    let mut picks = 0;
    for (shown, declared) in submenus.iter().zip(&declared) {
        assert_eq!(shown.label, declared.label);
        let children: Vec<&str> = shown
            .children
            .iter()
            .filter(|child| child.kind != IndicatorKind::Separator)
            .map(|child| child.label.as_str())
            .collect();
        let expected: Vec<&str> = declared
            .submenu
            .iter()
            .filter(|child| !child.is_separator)
            .map(|child| child.label.as_str())
            .collect();
        assert_eq!(
            children, expected,
            "{} keeps the tree's entries",
            shown.label
        );

        f.panel.pick(1, shown.id);
        assert_eq!(
            f.actions.lock().unwrap().len(),
            picks,
            "opening {} runs nothing",
            shown.label
        );
        for (child, entry) in shown
            .children
            .iter()
            .filter(|child| child.kind != IndicatorKind::Separator)
            .zip(declared.submenu.iter().filter(|entry| !entry.is_separator))
        {
            f.panel.pick(1, child.id);
            picks += 1;
            assert_eq!(
                f.actions.lock().unwrap().last(),
                entry.action.as_ref(),
                "{:?} runs the action of the tree",
                child.label
            );
        }
    }
    assert_eq!(f.actions.lock().unwrap().len(), picks);
    assert!(picks >= 7, "three layouts and four help entries: {picks}");
}

#[test]
fn updates_republish_and_a_lost_extension_is_a_typed_error() {
    let f = fixture(true);
    let handle = spawn(&f).unwrap();
    let off = TrayMenuModel::new(false, LayoutId::Tall, vec![LayoutId::Tall]);
    handle
        .update(
            off.icon(),
            &tray_menu(&off),
            &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
        )
        .unwrap();
    {
        let log = f.panel.log.lock().unwrap();
        assert_eq!(log.published.len(), 2);
        assert_eq!(log.published[1].seq, log.published[0].seq + 1);
        assert!(!log.published[1].organizing);
        assert_eq!(
            log.published[1].icon_rgba, log.published[0].icon_rgba,
            "pausing retains the whole layout thumbnail"
        );
    }
    handle
        .update(
            model().icon(),
            &tray_menu(&model()),
            &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
        )
        .unwrap();
    {
        let log = f.panel.log.lock().unwrap();
        assert_eq!(log.published.len(), 3);
        assert_eq!(log.published[2].seq, log.published[1].seq + 1);
        assert!(log.published[2].organizing);
        assert_eq!(
            log.published[2].icon_rgba, log.published[0].icon_rgba,
            "resuming restores the same thumbnail"
        );
    }
    handle
        .set_localizer(Arc::new(Localizer::with_locale("pt-BR")))
        .unwrap();
    assert_eq!(f.panel.log.lock().unwrap().published.len(), 4);
    *f.panel.refuse.lock().unwrap() = true;
    assert!(matches!(
        handle.update(
            model().icon(),
            &tray_menu(&model()),
            &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
        ),
        Err(TrayError::ServiceUnavailable(_))
    ));
}

#[test]
fn shutting_down_takes_the_icon_away_and_stops_listening() {
    let f = fixture(true);
    let handle = spawn(&f).unwrap();
    handle.shutdown().unwrap();
    let log = f.panel.log.lock().unwrap();
    assert_eq!(log.removals, 1);
    assert!(log.sink.is_none());
}
