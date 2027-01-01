// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_backend::facets::WindowInfo;

use super::wait_for;
use crate::GnomeIpcClient;

/// The window titled `title` as the extension lists it, once it appears.
pub fn window_titled(client: &mut GnomeIpcClient, title: &str) -> WindowInfo {
    wait_for(&format!("{title:?} in the snapshot"), || {
        let snapshot = client.fetch_snapshot().ok()?;
        let found = snapshot.windows.iter().find(|info| {
            client
                .window_metadata(info.window)
                .is_some_and(|m| m.title == title)
        });
        found.cloned()
    })
}

/// The window titled `title` once the Shell placed it: its frame is the same for a second.
pub fn resting(client: &mut GnomeIpcClient, title: &str) -> WindowInfo {
    let (mut last, mut same) = (None, 0);
    wait_for(&format!("{title:?} at rest"), || {
        let window = window_titled(client, title);
        same = if last == Some(window.frame) {
            same + 1
        } else {
            0
        };
        last = Some(window.frame);
        (same == 5).then_some(window)
    })
}
