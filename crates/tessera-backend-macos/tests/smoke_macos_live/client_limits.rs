// SPDX-License-Identifier: GPL-3.0-or-later
//! What the client size run asks of a window, and what the answers prove. Reads nothing itself.

/// A client the run can start as an instance of its own.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Client {
    pub name: &'static str,
    pub bundle_id: &'static str,
    /// In lower case, what the names of its own files and directories contain.
    pub marker: &'static str,
}

const CLIENTS: [Client; 2] = [
    Client {
        name: "spotify",
        bundle_id: "com.spotify.client",
        marker: "spotify",
    },
    Client {
        name: "whatsapp",
        bundle_id: "net.whatsapp.WhatsApp",
        marker: "whatsapp",
    },
];

pub fn client(name: &str) -> Option<Client> {
    CLIENTS.into_iter().find(|client| client.name == name)
}

/// One request for a length on one axis.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Step {
    pub requested: u32,
    /// The length the window came to rest at; `None` when it did not come to rest in time.
    pub settled: Option<u32>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Side {
    Smallest,
    Largest,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Bound {
    /// Different requests beyond this length all came to rest at it, each time they were made.
    At(u32),
    /// Every request was met in full; this was the furthest.
    NoneUpTo(u32),
    Unproven,
}

/// The lengths below `opening` to ask for, from the largest down.
pub fn smaller(opening: u32) -> Vec<u32> {
    let mut lengths = vec![opening / 4 * 3, opening / 2, opening / 4, 64, 32];
    lengths.retain(|length| *length > 0 && *length < opening);
    lengths.sort_unstable_by(|a, b| b.cmp(a));
    lengths.dedup();
    lengths
}

/// The lengths above `opening` to ask for that fit in `room`, from the smallest up.
pub fn larger(opening: u32, room: u32) -> Vec<u32> {
    let half = opening + room.saturating_sub(opening) / 2;
    let mut lengths = vec![half, room.saturating_sub(16), room];
    lengths.retain(|length| *length > opening);
    lengths.sort_unstable();
    lengths.dedup();
    lengths
}

/// The length that lies furthest to `side`.
fn furthest(side: Side, lengths: impl Iterator<Item = u32>) -> Option<u32> {
    match side {
        Side::Smallest => lengths.min(),
        Side::Largest => lengths.max(),
    }
}

/// The limit on `side` that `steps` prove. One answer that does not fit proves nothing.
pub fn bound(side: Side, steps: &[Step]) -> Bound {
    let answers: Option<Vec<(u32, u32)>> = steps
        .iter()
        .map(|step| step.settled.map(|settled| (step.requested, settled)))
        .collect();
    let Some(answers) = answers else {
        return Bound::Unproven;
    };
    let (Some(asked), Some(limit)) = (
        furthest(side, answers.iter().map(|(requested, _)| *requested)),
        furthest(side, answers.iter().map(|(_, settled)| *settled)),
    ) else {
        return Bound::Unproven;
    };
    if answers
        .iter()
        .all(|(requested, settled)| requested == settled)
    {
        return Bound::NoneUpTo(asked);
    }
    let is_beyond = |length: u32| match side {
        Side::Smallest => length < limit,
        Side::Largest => length > limit,
    };
    let consistent = answers.iter().all(|&(requested, settled)| {
        settled
            == if is_beyond(requested) {
                limit
            } else {
                requested
            }
    });
    let mut beyond: Vec<u32> = answers
        .iter()
        .map(|(requested, _)| *requested)
        .filter(|requested| is_beyond(*requested))
        .collect();
    beyond.sort_unstable();
    beyond.dedup();
    let repeated = beyond
        .iter()
        .all(|length| answers.iter().filter(|(asked, _)| asked == length).count() >= 2);
    if consistent && repeated && beyond.len() >= 2 {
        Bound::At(limit)
    } else {
        Bound::Unproven
    }
}

/// Whether the entitlements of an app, as property list text, put it in the App Sandbox. Such an
/// app keeps its data in the container of the user whatever its environment says.
pub fn is_sandboxed(entitlements: &str) -> bool {
    entitlements
        .split_once("<key>com.apple.security.app-sandbox</key>")
        .is_some_and(|(_, value)| value.trim_start().starts_with("<true/>"))
}

/// The files in `open_files` (`lsof -Fn`), or `None` when it lists none.
pub fn open_paths(open_files: &str) -> Option<Vec<&str>> {
    let paths: Vec<&str> = open_files
        .lines()
        .filter_map(|line| line.strip_prefix('n'))
        .filter(|path| path.starts_with('/'))
        .collect();
    (!paths.is_empty()).then_some(paths)
}

/// Whether `path` is data of the client in `library`, the `Library` directory of the user.
pub fn is_personal_data(path: &str, library: &str, client: Client) -> bool {
    path.strip_prefix(library)
        .and_then(|below| below.strip_prefix('/'))
        .is_some_and(|below| below.to_lowercase().contains(client.marker))
}
