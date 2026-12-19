// SPDX-License-Identifier: GPL-3.0-or-later
//! The per-window reads kept between ticks, forgotten by event.

use super::*;

use tessera_core::ops::SAFETY_REFRESH;

/// What the session knows about one client between ticks.
#[derive(Clone, Debug, Default)]
struct CachedWindow {
    /// The frame that holds the client, once the tree query answered.
    parent: Option<Window>,
    /// Whether the session already selected the client's events.
    masked: bool,
    /// Only replies that succeeded: a failed read is asked again next tick.
    replies: WindowReplies,
}

/// The per-window reads kept between ticks, forgotten by event.
///
/// Pattern: none; a memo of what the server answered, like
/// [`crate::xfwm4::randr::OutputCache`], and for the same reason: a steady tick must
/// cost the same however many windows there are. An entry is valid until an
/// event that the session selected announces a change to it:
///
/// * `PropertyNotify` on the client forgets that one property;
/// * `ConfigureNotify`, `GravityNotify`, `MapNotify` and `UnmapNotify` on the
///   client or on its frame forget its size and its position;
/// * `ReparentNotify` forgets the frame, the size and the position;
/// * `DestroyNotify` forgets the whole client.
///
/// A client that leaves the client list loses its entry on the next tick, so
/// a recycled window id is never answered from the old window. The cache
/// also forgets everything once per safety interval, and whenever a tick
/// fails: a read it cannot vouch for is read again, never guessed.
#[derive(Debug)]
pub struct ReadCache {
    windows: HashMap<Window, CachedWindow>,
    refreshed: Option<Instant>,
    refresh_every: Duration,
}

impl Default for ReadCache {
    fn default() -> Self {
        Self::with_refresh(SAFETY_REFRESH)
    }
}

impl ReadCache {
    /// Whether the frame of `client` still has to be asked for.
    pub(crate) fn needs_parent(&self, client: Window) -> bool {
        self.windows
            .get(&client)
            .is_none_or(|cached| cached.parent.is_none())
    }

    /// Keeps the frame the tree query answered for `client`.
    pub(crate) fn set_parent(&mut self, client: Window, parent: Window) {
        self.windows.entry(client).or_default().parent = Some(parent);
    }

    /// Whether the session already selected the events of `client`.
    pub(crate) fn is_masked(&self, client: Window) -> bool {
        self.windows
            .get(&client)
            .is_some_and(|cached| cached.masked)
    }

    /// Records that the events of `client` are selected.
    pub(crate) fn set_masked(&mut self, client: Window) {
        self.windows.entry(client).or_default().masked = true;
    }

    /// The replies kept for `client`, if any.
    pub(crate) fn replies(&self, client: Window) -> Option<&WindowReplies> {
        self.windows.get(&client).map(|cached| &cached.replies)
    }

    /// Merges what the cache held for `client` with what this tick `read`,
    /// keeps the replies that succeeded, and returns this tick's replies
    /// with the frame of the client.
    pub(crate) fn merge(
        &mut self,
        client: Window,
        read: WindowReplies,
    ) -> (WindowReplies, Option<Window>) {
        let entry = self.windows.entry(client).or_default();
        let mut window = entry.replies.clone();
        // Reads made while no event mask is selected are answered for this
        // tick only: a change after them would never be announced, so a later
        // tick must not serve them as current.
        let subscribed = entry.masked;
        for (property, result) in read.properties {
            if subscribed && result.is_ok() {
                entry.replies.properties.insert(property, result.clone());
            }
            window.properties.insert(property, result);
        }
        if let Some(result) = read.geometry {
            if subscribed && result.is_ok() {
                entry.replies.geometry = Some(result.clone());
            }
            window.geometry = Some(result);
        }
        if let Some(result) = read.translate {
            if subscribed && result.is_ok() {
                entry.replies.translate = Some(result.clone());
            }
            window.translate = Some(result);
        }
        (window, entry.parent)
    }

    /// A cache that reads every client in full once per `refresh_every`.
    pub fn with_refresh(refresh_every: Duration) -> Self {
        Self {
            windows: HashMap::new(),
            refreshed: None,
            refresh_every,
        }
    }

    /// When the safety refresh is next due. `None` before the first tick,
    /// which reads every client in full anyway.
    pub fn next_refresh(&self) -> Option<Instant> {
        self.refreshed.map(|last| last + self.refresh_every)
    }

    /// Forgets everything: the next tick reads every client in full.
    pub fn invalidate_all(&mut self) {
        self.windows.clear();
        self.refreshed = None;
    }

    /// How many clients the cache holds.
    pub fn len(&self) -> usize {
        self.windows.len()
    }

    /// Whether the cache holds no client.
    pub fn is_empty(&self) -> bool {
        self.windows.is_empty()
    }

    /// Forgets what `event` announces as changed. Events that change nothing
    /// the cache keeps are ignored.
    pub fn observe(&mut self, event: &Event) {
        match event {
            Event::PropertyNotify(property) => {
                self.property_changed(property.window, property.atom);
            }
            Event::ConfigureNotify(configure) => self.moved(configure.window),
            Event::GravityNotify(gravity) => self.moved(gravity.window),
            Event::MapNotify(map) => self.moved(map.window),
            Event::UnmapNotify(unmap) => self.moved(unmap.window),
            Event::ReparentNotify(reparent) => self.reparented(reparent.window),
            Event::DestroyNotify(destroy) => self.destroyed(destroy.window),
            _ => {}
        }
    }

    /// The client a window belongs to: the client itself, or the frame that
    /// holds it.
    fn owner(&self, window: Window) -> Option<Window> {
        if self.windows.contains_key(&window) {
            return Some(window);
        }
        self.windows
            .iter()
            .find(|(_, cached)| cached.parent == Some(window))
            .map(|(client, _)| *client)
    }

    /// One property of a client changed or was deleted.
    pub fn property_changed(&mut self, window: Window, property: Atom) {
        if let Some(cached) = self.windows.get_mut(&window) {
            cached.replies.properties.remove(&property);
        }
    }

    /// A client or its frame was moved, resized, mapped or unmapped.
    pub fn moved(&mut self, window: Window) {
        if let Some(owner) = self.owner(window)
            && let Some(cached) = self.windows.get_mut(&owner)
        {
            cached.replies.geometry = None;
            cached.replies.translate = None;
        }
    }

    /// A client was reparented, into its frame or out of it.
    pub fn reparented(&mut self, window: Window) {
        if let Some(cached) = self.windows.get_mut(&window) {
            cached.parent = None;
            cached.replies.geometry = None;
            cached.replies.translate = None;
        }
    }

    /// A client or its frame was destroyed.
    pub fn destroyed(&mut self, window: Window) {
        if let Some(owner) = self.owner(window) {
            self.windows.remove(&owner);
        }
    }

    /// What the cache holds for one property: `Some` of the cached answer,
    /// `None` when it must be asked.
    fn property_hit(&self, window: Window, property: Atom) -> Option<Option<Property>> {
        match self.windows.get(&window)?.replies.properties.get(&property) {
            Some(Ok(value)) => Some(value.clone()),
            _ => None,
        }
    }

    /// Keeps a property a reader asked for, but only for a client the session
    /// already listens to: a change before the subscription would never be
    /// announced.
    fn remember_property(&mut self, window: Window, property: Atom, value: Option<Property>) {
        if let Some(cached) = self.windows.get_mut(&window)
            && cached.masked
        {
            cached.replies.properties.insert(property, Ok(value));
        }
    }

    fn size_hit(&self, window: Window) -> Option<(u16, u16)> {
        match self.windows.get(&window)?.replies.geometry {
            Some(Ok(size)) => Some(size),
            _ => None,
        }
    }

    fn position_hit(&self, window: Window) -> Option<(i16, i16)> {
        match self.windows.get(&window)?.replies.translate {
            Some(Ok(position)) => Some(position),
            _ => None,
        }
    }

    fn remember_size(&mut self, window: Window, size: (u16, u16)) {
        if let Some(cached) = self.windows.get_mut(&window)
            && cached.masked
        {
            cached.replies.geometry = Some(Ok(size));
        }
    }

    fn remember_position(&mut self, window: Window, position: (i16, i16)) {
        if let Some(cached) = self.windows.get_mut(&window)
            && cached.masked
        {
            cached.replies.translate = Some(Ok(position));
        }
    }

    /// Starts a tick: applies the safety refresh and forgets the clients that
    /// left the client list.
    pub(crate) fn begin_tick(&mut self, now: Instant, clients: &[Window]) {
        let due = self
            .refreshed
            .is_none_or(|last| now.saturating_duration_since(last) >= self.refresh_every);
        if due {
            self.windows.clear();
            self.refreshed = Some(now);
        }
        self.windows.retain(|window, _| clients.contains(window));
    }
}

/// Reads a client through the [`ReadCache`] outside the tick: the work area
/// reads the type and the strut of every client on every call, so the same
/// events that keep the inventory current keep these reads current.
///
/// Pattern: none; a read-through memo over a live source. A miss asks the
/// source and keeps only an answer that succeeded.
pub struct CachedReader<'a, L> {
    live: &'a L,
    cache: std::cell::RefCell<ReadCache>,
}

impl<'a, L> CachedReader<'a, L> {
    /// Reads through `cache`, asking `live` for what it does not hold.
    pub fn new(live: &'a L, cache: ReadCache) -> Self {
        Self {
            live,
            cache: std::cell::RefCell::new(cache),
        }
    }

    /// Gives the cache back, with what the reads added.
    pub fn into_cache(self) -> ReadCache {
        self.cache.into_inner()
    }
}

impl<L: ewmh::PropertySource> ewmh::PropertySource for CachedReader<'_, L> {
    fn property(&self, window: Window, property: Atom) -> Result<Option<Property>, BackendError> {
        if let Some(hit) = self.cache.borrow().property_hit(window, property) {
            return Ok(hit);
        }
        let read = self.live.property(window, property);
        if let Ok(value) = &read {
            self.cache
                .borrow_mut()
                .remember_property(window, property, value.clone());
        }
        read
    }

    fn atom_name(&self, atom: Atom) -> Result<String, BackendError> {
        self.live.atom_name(atom)
    }

    fn window_type_name(&self, atom: Atom) -> Result<String, BackendError> {
        self.live.window_type_name(atom)
    }
}

impl<L: ewmh::FrameSource> ewmh::FrameSource for CachedReader<'_, L> {
    fn geometry(&self, window: Window) -> Result<Option<(u16, u16)>, BackendError> {
        if let Some(size) = self.cache.borrow().size_hit(window) {
            return Ok(Some(size));
        }
        let Some(size) = self.live.geometry(window)? else {
            return Ok(None);
        };
        self.cache.borrow_mut().remember_size(window, size);
        Ok(Some(size))
    }

    fn translate(&self, window: Window, root: Window) -> Result<Option<(i16, i16)>, BackendError> {
        if let Some(position) = self.cache.borrow().position_hit(window) {
            return Ok(Some(position));
        }
        let Some(position) = self.live.translate(window, root)? else {
            return Ok(None);
        };
        self.cache.borrow_mut().remember_position(window, position);
        Ok(Some(position))
    }
}
