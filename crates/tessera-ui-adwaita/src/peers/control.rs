// SPDX-License-Identifier: GPL-3.0-or-later
//! The control peer: what a realized row or widget keeps, its links, parts and held values.

use super::*;

/// A control peer: the GTK one, and for a kind libadwaita has a row for the row it adopted,
/// which shows the value of the node.
pub struct AdwControl {
    pub(super) gtk: GtkControl,
    pub(super) row: Option<Row>,
    /// The toast this control is the button of.
    pub(super) notice: Option<(Shared, Adw)>,
    /// The row this node tells its text to, in place of the `ListRow` that holds it.
    pub(super) link: Option<(Rc<Link>, Part)>,
    /// An inline unit/info label moved into an `AdwActionRow` suffix box.
    pub(super) suffix: Option<gtk4::Label>,
    /// The libadwaita row an option radio sits in, in place of the radio in its group.
    pub(super) radio: Option<RadioRow>,
}

/// What a `ListRow` of a list tells the libadwaita row of its control: the row is the row of the
/// list, so its title is the text of the `ListRow` and its subtitle the text of the `Note`.
pub(super) struct Link {
    pub(super) adw: Adw,
    /// The row, once it has taken the place of the `ListRow`.
    pub(super) row: RefCell<Option<glib::WeakRef<gtk4::Widget>>>,
    pub(super) title: RefCell<String>,
    pub(super) subtitle: RefCell<String>,
    /// Children placed before the row title (`LayoutSpec::before_title`), attached as prefixes
    /// when a libadwaita action row takes the place of the `ListRow`.
    pub(super) prefixes: RefCell<Vec<glib::WeakRef<gtk4::Widget>>>,
    /// Children kept inline with the row control (`LayoutSpec::keeps_with_previous`), attached
    /// as suffixes when a libadwaita action row takes the place of the `ListRow`.
    pub(super) suffixes: RefCell<Vec<glib::WeakRef<gtk4::Widget>>>,
    /// The line whose text holder was hidden when the control took over the row.
    pub(super) line: glib::WeakRef<gtk4::Widget>,
    /// The plain `ListRow` note and its widget, hidden while an `Adw*Row` carries the subtitle.
    pub(super) note: RefCell<Option<(NodeId, glib::WeakRef<gtk4::Widget>)>>,
    /// The notes whose text the row carries as its subtitle: the row speaks them itself.
    pub(super) subtitle_notes: RefCell<Vec<NodeId>>,
    /// The description the core gives the row's control (a box's unit, its notes, why it is
    /// off): the row speaks it in place of its subtitle alone.
    pub(super) description: RefCell<Option<String>>,
}

impl Link {
    pub(super) fn new(adw: Adw) -> Self {
        Self {
            adw,
            row: RefCell::default(),
            title: RefCell::default(),
            subtitle: RefCell::default(),
            prefixes: RefCell::default(),
            suffixes: RefCell::default(),
            line: glib::WeakRef::new(),
            note: RefCell::default(),
            subtitle_notes: RefCell::default(),
            description: RefCell::default(),
        }
    }

    /// Records the description of the row's control `node`.
    pub(super) fn describe(&self, node: &ResolvedNode) {
        self.description.borrow_mut().clone_from(&node.description);
    }

    /// Says the description of the control, or else the subtitle `row` shows. GTK would read a
    /// relation to the plain note in its place.
    pub(super) fn speak(&self, row: &gtk4::Widget) {
        row.reset_relation(gtk4::AccessibleRelation::DescribedBy);
        let description = self.description.borrow().clone().or_else(|| {
            row.find_property("subtitle")
                .map(|_| self.subtitle.borrow().clone())
        });
        match description.filter(|text| !text.is_empty()) {
            Some(text) => row.update_property(&[gtk4::accessible::Property::Description(&text)]),
            None => row.reset_property(gtk4::AccessibleProperty::Description),
        }
    }

    /// The widget of the plain note, while the row has one.
    pub(super) fn plain_note(&self) -> Option<(NodeId, gtk4::Widget)> {
        let note = self.note.borrow();
        let (id, widget) = note.as_ref()?;
        Some((id.clone(), widget.upgrade()?))
    }

    pub(super) fn show(&self) {
        let row = self.row.borrow().as_ref().and_then(glib::WeakRef::upgrade);
        if let Some(row) = row {
            row.set_property("title", self.title.borrow().as_str());
            // An entry row has a title only: its description stays in the plain note.
            let carries_subtitle = row.find_property("subtitle").is_some();
            if carries_subtitle {
                row.set_property("subtitle", self.subtitle.borrow().as_str());
            }
            self.speak(&row);
            if let Some((_, note)) = self.plain_note() {
                note.set_visible(!carries_subtitle);
                if !carries_subtitle {
                    // A wrap limit can add a box. Stop at the row line so a hidden
                    // card or page stays hidden.
                    if let Some(line) = self.line.upgrade()
                        && note.is_ancestor(&line)
                    {
                        for holder in std::iter::successors(note.parent(), |w| w.parent())
                            .take_while(|holder| holder != &line)
                        {
                            holder.set_visible(true);
                        }
                    }
                    // The holder shows the plain row's title above the note: a row drawn in
                    // that plain row draws no title of its own and keeps it as its name.
                    if std::iter::successors(note.parent(), |w| w.parent())
                        .any(|holder| row.is_ancestor(&holder))
                    {
                        let title = self.title.borrow();
                        row.set_property("title", "");
                        row.update_property(&[gtk4::accessible::Property::Label(title.as_str())]);
                    }
                }
            }
            self.prefixes.borrow_mut().retain(|prefix| {
                prefix.upgrade().is_some_and(|prefix| {
                    if !prefix.is_ancestor(&row) {
                        if let Some(parent) = prefix.parent().and_downcast::<gtk4::Box>() {
                            parent.remove(&prefix);
                        }
                        self.adw.add(AddFunction::ActionRowAddPrefix, &row, &prefix);
                    }
                    true
                })
            });
            fit_prefixes(&row);
            let suffix_function = if glib::Type::from_name("AdwActionRow")
                .is_some_and(|t| row.type_().is_a(t))
            {
                Some(AddFunction::ActionRowAddSuffix)
            } else if glib::Type::from_name("AdwEntryRow").is_some_and(|t| row.type_().is_a(t)) {
                Some(AddFunction::EntryRowAddSuffix)
            } else {
                None
            };
            if let Some(function) = suffix_function {
                self.suffixes.borrow_mut().retain(|suffix| {
                    suffix.upgrade().is_some_and(|suffix| {
                        if !suffix.is_ancestor(&row) {
                            if let Some(parent) = suffix.parent().and_downcast::<gtk4::Box>() {
                                parent.remove(&suffix);
                            }
                            self.adw.add(function, &row, &suffix);
                        }
                        true
                    })
                });
            }
        }
    }
}

/// What a node tells the row of its link.
#[derive(Clone, Copy)]
pub(super) enum Part {
    Title,
    Subtitle,
    /// The row itself: its own value writes must not undo the text the link shows.
    Row,
}

impl Part {
    pub(super) fn tell(self, link: &Link, node: &ResolvedNode) {
        let text = node.text.clone().unwrap_or_default();
        match self {
            Self::Title => *link.title.borrow_mut() = text,
            Self::Subtitle => {
                *link.subtitle.borrow_mut() = text;
                link.subtitle_notes.borrow_mut().push(node.id.clone());
            }
            Self::Row => link.describe(node),
        }
        link.show();
    }
}

/// A libadwaita row and the handler that reports the user's input on it.
pub(super) struct Row {
    pub(super) widget: gtk4::Widget,
    pub(super) input: Option<glib::SignalHandlerId>,
    /// How many entries the row lists before the options of its choice ([`show`]).
    pub(super) offset: Rc<Cell<usize>>,
    /// The value the row holds, for a row that reports one.
    pub(super) held: Option<Rc<Held>>,
    /// The slider of a number row, and the handler that carries what the reader does with it to
    /// the row.
    pub(super) knob: Option<(gtk4::Scale, glib::SignalHandlerId)>,
}

/// The value a row last showed or reported, to tell a write of the tree from an input of the
/// user. A write made from inside a notify handler raises its own notify after the block on
/// the handler is released, so the block alone lets that echo through as a change the user
/// never made: the handler reports only a value other than the one held.
pub(super) struct Held {
    pub(super) last: Cell<u32>,
    pub(super) read: fn(&gtk4::Widget) -> u32,
}

impl Held {
    pub(super) fn of(row: &gtk4::Widget, read: fn(&gtk4::Widget) -> u32) -> Rc<Self> {
        Rc::new(Self {
            last: Cell::new(read(row)),
            read,
        })
    }

    /// The row holds the value the tree wrote.
    pub(super) fn written(&self, row: &gtk4::Widget) {
        self.last.set((self.read)(row));
    }

    /// Whether the row's value is a new one, the user's.
    pub(super) fn is_new(&self, row: &gtk4::Widget) -> bool {
        let now = (self.read)(row);
        self.last.replace(now) != now
    }
}

/// The libadwaita row of an option radio: it holds the radio as its prefix, in a list of its own
/// standing where the radio stood in its group.
pub(super) struct RadioRow {
    pub(super) adw: Adw,
    pub(super) row: gtk4::Widget,
    pub(super) holder: gtk4::Widget,
    pub(super) check: gtk4::Widget,
}

impl RadioRow {
    /// The row takes the place of the radio in its group, and the radio becomes its prefix.
    pub(super) fn adopt(&self) {
        if let Some(flow) = self.check.parent().and_downcast::<gtk4::Box>() {
            flow.insert_child_after(&self.holder, Some(&self.check));
            flow.remove(&self.check);
        }
        self.adw
            .add(AddFunction::ActionRowAddPrefix, &self.row, &self.check);
    }

    /// The radio goes back where the group put it, for the tree to move or remove it there.
    pub(super) fn release(&self) {
        let Some(flow) = self.holder.parent().and_downcast::<gtk4::Box>() else {
            return;
        };
        if let Some(prefixes) = self.check.parent().and_downcast::<gtk4::Box>() {
            prefixes.remove(&self.check);
        }
        flow.insert_child_after(&self.check, Some(&self.holder));
        flow.remove(&self.holder);
    }
}

impl From<GtkControl> for AdwControl {
    fn from(gtk: GtkControl) -> Self {
        Self {
            gtk,
            row: None,
            notice: None,
            link: None,
            suffix: None,
            radio: None,
        }
    }
}

impl Peer for AdwControl {
    fn update(&mut self, node: &ResolvedNode) {
        self.gtk.update(node);
        if let Some(label) = &self.suffix {
            label.set_label(node.text.as_deref().unwrap_or_default());
        }
        if let Some((notice, adw)) = &self.notice {
            if let Some((label, _, _)) = &mut notice.borrow_mut().action {
                *label = node.text.clone().unwrap_or_default();
            }
            queue(notice, adw);
        }
        if let Some(Row {
            widget,
            input,
            offset,
            held,
            knob,
        }) = &self.row
        {
            // The tree set this value, not the user: the write reports nothing.
            if let Some(input) = input {
                widget.block_signal(input);
            }
            if let Some((knob, id)) = knob {
                knob.block_signal(id);
            }
            offset.set(show(widget, node));
            if let Some(held) = held {
                held.written(widget);
            }
            if let Some((knob, id)) = knob {
                knob.unblock_signal(id);
            }
            if let Some(input) = input {
                widget.unblock_signal(input);
            }
        }
        if let Some((link, part)) = &self.link {
            part.tell(link, node);
        }
    }

    fn move_to(&mut self, index: usize) {
        // The tree moves the radio where it stands in its group: the row steps aside first.
        if let Some(radio) = &self.radio {
            radio.release();
        }
        self.gtk.move_to(index);
        if let Some(radio) = &self.radio {
            radio.adopt();
        }
    }

    fn remove(&mut self) {
        if let Some(label) = self.suffix.take()
            && let Some(parent) = label.parent().and_downcast::<gtk4::Box>()
        {
            parent.remove(&label);
        }
        // The row drew the note as its subtitle: with no note it draws none.
        if let Some((link, Part::Subtitle)) = &self.link {
            link.note.take();
            link.subtitle.borrow_mut().clear();
            link.show();
        }
        if let Some((notice, adw)) = &self.notice {
            notice.borrow_mut().action = None;
            queue(notice, adw);
        }
        if let Some(radio) = self.radio.take() {
            radio.release();
        }
        self.gtk.remove();
    }

    fn announce(&mut self, text: &str, live: Live) {
        if let Some(root) = self
            .row
            .as_ref()
            .and_then(|row| row.widget.root())
            .or_else(|| {
                self.link
                    .as_ref()
                    .and_then(|(link, _)| link.row.borrow().as_ref()?.upgrade()?.root())
            })
        {
            ScreenReaderAnnouncer::announce(&GtkScreenReaderAnnouncer::new(&root), text, live);
            return;
        }
        self.gtk.announce(text, live);
    }
}
