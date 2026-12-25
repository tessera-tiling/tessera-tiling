// SPDX-License-Identifier: GPL-3.0-or-later
//! Follows the keyboard layout of KWin and keeps its list of shortcuts in step with it.

use std::sync::Arc;

use futures_lite::StreamExt as _;
use futures_lite::future::block_on;
use tessera_backend::facets::{LayoutKey, entry_is_unchanged};

use crate::adapter::KWIN_WAYLAND_SLUG;
use crate::client::KWinIpcClient;
use crate::hotkeys::ListedShortcut;
use crate::service::Shared;

/// One line of `allShortcutInfos`: name, title, component, its title, context, its title, the keys
/// in force and the default ones.
type Listed = (
    String,
    String,
    String,
    String,
    String,
    String,
    Vec<i32>,
    Vec<i32>,
);

impl KWinIpcClient {
    /// Reads what the keys type now and after each change of the layout, on a thread of its own
    /// that ends with `bus`. A compositor that does not answer holds nothing.
    pub fn follow_layout(&self, bus: zbus::Connection) {
        let shared = Arc::clone(&self.shared);
        shared.state().bus = Some(bus.clone());
        std::thread::spawn(move || {
            if let Err(error) = block_on(follow(&shared, &bus)) {
                note("the keyboard layout is not followed", &error);
            }
        });
    }

    /// Takes the entries `stale` out of the shortcut list of KDE, except the ones whose keys the
    /// person changed, and gives the entries `unspelled` the keys Qt has no text for.
    pub(crate) fn tidy_shortcut_list(
        &self,
        stale: Vec<ListedShortcut>,
        unspelled: Vec<ListedShortcut>,
    ) {
        let Some(bus) = self.shared.state().bus.clone() else {
            return;
        };
        if stale.is_empty() && unspelled.is_empty() {
            return;
        }
        std::thread::spawn(move || {
            if let Err(error) = block_on(tidy(&bus, &stale, &unspelled)) {
                note("the shortcut list of KDE was not tidied", &error);
            }
        });
    }
}

impl Shared {
    pub(crate) fn use_layout(&self, layout: Vec<LayoutKey>) {
        let mut state = self.state();
        if state.layout.as_deref() != Some(&layout) {
            state.layout = Some(layout.into());
            state.layout_changed = true;
            drop(state);
            self.wake();
        }
    }
}

async fn follow(shared: &Shared, bus: &zbus::Connection) -> zbus::Result<()> {
    let layouts = zbus::Proxy::new(
        bus,
        "org.kde.keyboard",
        "/Layouts",
        "org.kde.KeyboardLayouts",
    )
    .await?;
    let mut changes = layouts.receive_all_signals().await?;
    loop {
        // KWin has no such object when there is only one layout.
        let index = layouts.call("getLayout", &()).await.unwrap_or(0);
        match crate::keymap::read(index) {
            Ok(layout) => shared.use_layout(layout),
            Err(error) => note("the keymap of KWin was not read", &error),
        }
        if changes.next().await.is_none() {
            return Ok(());
        }
    }
}

async fn tidy(
    bus: &zbus::Connection,
    stale: &[ListedShortcut],
    unspelled: &[ListedShortcut],
) -> zbus::Result<()> {
    const SERVICE: &str = "org.kde.kglobalaccel";
    let component = zbus::Proxy::new(
        bus,
        SERVICE,
        "/component/kwin",
        "org.kde.kglobalaccel.Component",
    )
    .await?;
    let shortcuts = zbus::Proxy::new(bus, SERVICE, "/kglobalaccel", "org.kde.KGlobalAccel").await?;
    let listed: Vec<Listed> = component.call("allShortcutInfos", &()).await?;
    for entry in stale {
        if listed
            .iter()
            .any(|line| line.0 == entry.name && entry_is_unchanged(&line.6, &[entry.keys]))
        {
            let _: bool = shortcuts.call("unregister", &("kwin", &entry.name)).await?;
        }
    }
    for entry in unspelled {
        // An entry Tessera just made has no key Qt knows.
        if let Some(line) = listed.iter().find(|line| line.0 == entry.name)
            && entry_is_unchanged(&known_keys(&line.6), &[])
        {
            let id = [&line.2, &line.0, &line.3, &line.1];
            let keys = [(vec![entry.keys, 0, 0, 0],)];
            let _: () = shortcuts
                .call("setForeignShortcutKeys", &(&id[..], &keys[..]))
                .await?;
        }
    }
    Ok(())
}

/// The keys of an entry, without the places Qt leaves empty or cannot read.
fn known_keys(keys: &[i32]) -> Vec<i32> {
    let known = |&keys: &i32| keys != 0 && keys != UNKNOWN_KEY;
    keys.iter().copied().filter(known).collect()
}

/// `Qt::Key_unknown`, the key of a text Qt cannot read.
const UNKNOWN_KEY: i32 = 0x01ff_ffff;

fn note(what: &str, error: &dyn std::fmt::Display) {
    tessera_backend::trace::log_event_detail(
        KWIN_WAYLAND_SLUG,
        &format_args!("{what} error={error}"),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::KWinSessionDriver;
    use std::os::unix::net::UnixStream;
    use std::sync::Mutex;
    use tessera_backend::registry::{BackendEvent, SessionDriver as _};

    #[test]
    fn a_new_layout_is_told_once_and_the_same_layout_never() {
        let client = Arc::new(KWinIpcClient::new());
        let driver = KWinSessionDriver::new(Arc::clone(&client));
        let told = |layout: &str| {
            let keys = crate::keymap::tests::system_layout(layout);
            client.shared.use_layout(keys);
            let events = driver.events().expect("events");
            events
                .iter()
                .filter(|event| matches!(event, BackendEvent::KeyboardLayoutChanged))
                .count()
        };
        assert_eq!([told("us"), told("us"), told("de")], [1, 0, 1]);
    }

    type Calls = Arc<Mutex<Vec<String>>>;

    struct Component(Vec<Listed>);

    #[zbus::interface(name = "org.kde.kglobalaccel.Component")]
    impl Component {
        #[zbus(name = "allShortcutInfos")]
        fn all_shortcut_infos(&self) -> Vec<Listed> {
            self.0.clone()
        }
    }

    struct Shortcuts(Calls);

    #[zbus::interface(name = "org.kde.KGlobalAccel")]
    impl Shortcuts {
        #[zbus(name = "unregister")]
        fn unregister(&self, component: &str, name: &str) -> bool {
            self.0.lock().unwrap().push(format!("{component} -{name}"));
            true
        }

        #[zbus(name = "setForeignShortcutKeys")]
        fn set_foreign_shortcut_keys(&self, id: Vec<String>, keys: Vec<(Vec<i32>,)>) {
            let call = format!("{} +{} {keys:?}", id[0], id[1]);
            self.0.lock().unwrap().push(call);
        }
    }

    fn entry(name: &str, keys: i32) -> ListedShortcut {
        ListedShortcut {
            name: name.to_owned(),
            keys,
        }
    }

    #[test]
    fn only_entries_the_person_left_alone_are_removed_or_given_keys() {
        let line = |name: &str, keys: &[i32]| {
            let title = String::new;
            let kwin = "kwin".to_owned();
            (
                name.to_owned(),
                title(),
                kwin,
                title(),
                title(),
                title(),
                keys.to_vec(),
                Vec::new(),
            )
        };
        let listed = vec![
            line("old", &[7]),
            line("old, changed by the person", &[8]),
            line("old, switched off by the person", &[]),
            line("dead", &[UNKNOWN_KEY]),
            line("dead, unknown with modifiers", &[0x0c00_0000 | UNKNOWN_KEY]),
            line("dead, already set", &[9]),
        ];
        let calls = Calls::default();
        let (ours, theirs) = UnixStream::pair().unwrap();
        block_on(async {
            let kde = zbus::connection::Builder::unix_stream(theirs)
                .server(zbus::Guid::generate())
                .p2p()
                .serve_at("/component/kwin", Component(listed))
                .serve_at("/kglobalaccel", Shortcuts(Arc::clone(&calls)))
                .build();
            let bus = zbus::connection::Builder::unix_stream(ours).p2p().build();
            let (_kde, bus) = futures_lite::future::try_zip(kde, bus).await.unwrap();
            let stale = [
                entry("old", 7),
                entry("old, changed by the person", 7),
                entry("old, switched off by the person", 7),
                entry("not in the list", 7),
            ];
            let unspelled = [
                entry("dead", 5),
                entry("dead, unknown with modifiers", 6),
                entry("dead, already set", 5),
            ];
            tidy(&bus, &stale, &unspelled).await.unwrap();
        });
        assert_eq!(
            *calls.lock().unwrap(),
            [
                "kwin -old",
                "kwin +dead [([5, 0, 0, 0],)]",
                "kwin +dead, unknown with modifiers [([6, 0, 0, 0],)]",
            ]
        );
    }
}
