// SPDX-License-Identifier: GPL-3.0-or-later
//! The item tree of a page whose layout is ready.

use std::time::{Duration, Instant};

use super::{Root, process_events};

/// How long the event loop runs between two reads: rows that wait 600 ms for their first place
/// must not pass for a page at rest.
const TURN: Duration = Duration::from_millis(700);

/// The columns of a dump that say what stands where: depth, class, name, x, y, width, height.
/// Colours can go on changing on a page that stands still.
fn places(dump: &str) -> Vec<Vec<&str>> {
    dump.lines()
        .map(|line| line.split('\t').take(7).collect())
        .collect()
}

impl Root {
    /// The [`Root::tree_dump`] of the window once two reads find every item at the same place and
    /// size. `None` when the page still moves after `limit`, or when the root is no window.
    pub fn settled_tree(self, limit: Duration) -> Option<String> {
        let until = Instant::now() + limit;
        let mut last = self.tree_dump()?;
        loop {
            process_events(TURN);
            let now = self.tree_dump()?;
            if places(&now) == places(&last) {
                return Some(now);
            }
            if Instant::now() >= until {
                return None;
            }
            last = now;
        }
    }
}
