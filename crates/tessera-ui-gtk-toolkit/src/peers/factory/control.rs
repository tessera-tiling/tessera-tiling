// SPDX-License-Identifier: GPL-3.0-or-later
//! What every control gets: its core properties, relations, notes, tooltips, presses, grips, pictures, the application mark, default buttons and the reporter of its events.

use super::*;

mod mark;

impl GtkFactory {
    /// The text of a control that has no caption beside it: its tooltip, and its accessible name
    /// unless the title of the row of a group already names it.
    pub(super) fn tooltip_sink(&self, node: &ResolvedNode, control: &gtk4::Widget) -> TextSink {
        let titled = node
            .parent
            .as_ref()
            .is_some_and(|parent| self.titles.contains_key(parent));
        if titled {
            TextSink::Related(control.clone())
        } else {
            TextSink::Tooltip(control.clone())
        }
    }

    /// A button that reports `Edit::Press` when the user activates it.
    pub(super) fn pressable(&self, node: &ResolvedNode, link: bool) -> Built {
        let disclosure = link && node.symbol == Some(Symbol::Disclosure);
        let mut built = button(link, disclosure);
        if node.kind == NodeKind::Button {
            built.root.add_css_class("tessera-plain-button");
            if node.id.surface() == TreeSurface::Hud {
                let least = px(self.table.metric(Measure::MinTarget));
                built.root.set_size_request(least, least);
            }
        }
        if node.look == Look::AddRow {
            built.root.add_css_class("tessera-add-row");
        }
        if node.prominent {
            built.root.add_css_class("suggested-action");
        }
        // No bezel, with a text as with a glyph alone (`.btn.ghost`).
        if node.look == Look::Borderless {
            built.root.add_css_class("flat");
            if container(node).flush {
                built.root.add_css_class("tessera-flush-button");
            }
        }
        if (!link || disclosure)
            && let Some((area, current)) = self.symbol_widget(node)
            && let Some(button) = built.root.downcast_ref::<gtk4::Button>()
        {
            if disclosure {
                if let Some(content) = button.child().and_downcast::<gtk4::Box>() {
                    if let Some(arrow) = content.last_child() {
                        content.remove(&arrow);
                    }
                    content.append(&area);
                }
            } else if !link && node.text.as_deref().is_none_or(str::is_empty) {
                button.set_child(Some(&area));
                button.set_size_request(ICON_BUTTON_SIDE, ICON_BUTTON_SIDE);
                built.root.add_css_class("tessera-icon-button");
            } else if !link {
                attach_button_glyph(button, area.upcast_ref(), node.look == Look::AddRow);
            }
            built.symbol = Some((area, current));
        } else if node.text.as_deref().is_none_or(str::is_empty)
            && let Some(glyph) = icon_glyph(node.symbol)
            && let Some(button) = built.root.downcast_ref::<gtk4::Button>()
        {
            button.set_child(Some(&glyph));
            button.set_size_request(ICON_BUTTON_SIDE, ICON_BUTTON_SIDE);
            built.root.add_css_class("tessera-icon-button");
        } else if !link
            && node.text.as_deref().is_some_and(|t| !t.is_empty())
            && let Some(glyph) = icon_glyph(node.symbol)
            && let Some(button) = built.root.downcast_ref::<gtk4::Button>()
        {
            attach_button_glyph(button, &glyph, node.look == Look::AddRow);
        }
        if let TextSink::Button(button) = &built.text {
            let send = self.reporter(node);
            button.connect_clicked(move |_| send(Edit::Press));
        }
        built
    }

    /// Puts the widget in its parent and wraps it in a core.
    pub(super) fn core(&mut self, node: &ResolvedNode, built: Built) -> Core {
        self.style.sync(&node.drawn);
        let parent = self.parent_host(node);
        if let Some(host) = &built.host {
            host.set_table(self.table.clone());
            self.registry
                .borrow_mut()
                .insert(node.id.clone(), Rc::clone(host));
        }
        if let Some(parent) = &parent {
            // The controls of a row keep their own size at the start of their line.
            if node
                .parent
                .as_ref()
                .and_then(|parent| self.widgets.get(parent))
                .is_some_and(|widget| widget.has_css_class("tessera-controls-wrap"))
            {
                built.root.set_halign(gtk4::Align::Start);
            }
            parent.add(node, &built.root, built.placed);
        }
        if matches!(built.text, TextSink::Row(..))
            && let Some(line) = built.root.downcast_ref::<gtk4::Box>()
            && !line.has_css_class("tessera-knob-line")
            // A stepper is as narrow as its buttons: its label and it share one line (`.prev-bar`).
            && !node.stepper
        {
            stack_line(line, self.compact.get());
            self.lines.borrow_mut().push(line.downgrade());
        }
        let native = built.native.unwrap_or_else(|| built.root.clone());
        self.widgets.insert(node.id.clone(), native);
        self.controls.insert(node.id.clone(), built.control.clone());
        self.relate();
        if let Some(surface) = self.defaults.remove(&node.id).and_then(|s| s.upgrade()) {
            make_default(&surface, &built.control);
        }
        self.record(node, Some(built.control.type_().name()));
        Core {
            id: node.id.clone(),
            widget: built.root,
            text: built.text,
            own: built.host,
            parent,
            registry: Rc::clone(&self.registry),
            style: Rc::clone(&self.style),
            text_class: None,
            quiet: Rc::clone(&self.quiet),
            guard: self.guard(node),
            placeholder: built.placeholder,
            table: self.table.clone(),
            described: Cell::new(false),
            control: built.control,
            symbol: built.symbol,
            design: self.design,
        }
    }

    /// Points every control described by notes at the notes whose widgets are in the window
    /// now; a control whose notes are not all there yet keeps waiting for the rest. A look may
    /// have taken a note's place with a row of its own (or never parented the note's box): a
    /// relation to a widget outside the window reads memory the window no longer owns, so such
    /// a widget is no target, and the control waits for one in the window.
    pub(crate) fn relate(&mut self) {
        let widgets = &self.widgets;
        let carried = &self.carried;
        self.described.retain_mut(|(control, notes)| {
            notes.retain(|id| !carried.contains(id));
            let built: Vec<&gtk4::Widget> = notes
                .iter()
                .filter_map(|id| widgets.get(id))
                .filter(|note| note.root().is_some())
                .collect();
            let targets: Vec<&gtk4::Accessible> = built
                .iter()
                .map(|note| note.upcast_ref::<gtk4::Accessible>())
                .collect();
            if !targets.is_empty() {
                control.update_relation(&[gtk4::accessible::Relation::DescribedBy(&targets)]);
            }
            built.len() < notes.len()
        });
    }

    /// Notes a look speaks through its own row need no relation: the row says their text
    /// itself (its accessible description), so controls described only by them stop waiting
    /// and controls described by them among others wait only for the rest.
    pub fn carry_notes(&mut self, notes: &[NodeId]) {
        self.carried.extend(notes.iter().cloned());
        self.described.retain_mut(|(control, pending)| {
            pending.retain(|id| !self.carried.contains(id));
            if pending.is_empty() {
                control.reset_relation(gtk4::AccessibleRelation::DescribedBy);
                false
            } else {
                true
            }
        });
        self.relate();
    }

    pub(super) fn control(&mut self, node: &ResolvedNode, built: Built) -> GtkControl {
        name_anchor(node, &built);
        // A row title names its control through `LabelledBy` (and `Core::update` keeps a name the
        // core declares apart from it). Under a related title the control carries a declared name
        // alone, once the mnemonic link below has set its relation.
        let declared = node
            .accessible_name
            .as_deref()
            .filter(|name| !name.is_empty());
        let title = match &built.text {
            TextSink::Related(_) => node
                .parent
                .as_ref()
                .and_then(|parent| self.titles.get(parent))
                .and_then(WeakRef::upgrade)
                .map(|title| title.text().to_string())
                .filter(|title| !title.is_empty()),
            _ => None,
        };
        let apart = declared.filter(|name| title.as_deref() != Some(*name));
        if let (Some(name), None, false) =
            (declared, &title, matches!(built.text, TextSink::Row(..)))
        {
            name_control(&built.control, name);
        }
        // GTK reads a `DescribedBy` relation in place of the `Description` property: a control
        // with a description of its own (a box's unit, then its notes) is described by the
        // property alone, which `Core::update` sets.
        if !node.described_by.is_empty() && !node.own_description {
            // The notes may stand after the control in the tree: the relation is made as soon as
            // their widgets exist ([`Self::relate`]), never from what a widget shows.
            self.described
                .push((built.control.clone(), node.described_by.clone()));
        }
        if matches!(built.text, TextSink::Related(_))
            && let Some(title) = node
                .parent
                .as_ref()
                .and_then(|parent| self.titles.get(parent))
                .and_then(WeakRef::upgrade)
            // A title with no text names nothing: it is no mnemonic target.
            && !title.text().is_empty()
        {
            // The title is the one accessible name of the control: the link is a relation.
            title.set_mnemonic_widget(Some(&built.control));
            // The label's mnemonic link names the control by relation: a declared name replaces it.
            if let Some(name) = apart {
                name_control(&built.control, name);
            } else if let Some(inner) = crate::preferences::widgets::colour_button(&built.control) {
                // A colour picker's inner button is the focus stop: the title names it too.
                inner.update_relation(&[gtk4::accessible::Relation::LabelledBy(&[
                    title.upcast_ref()
                ])]);
            }
        }
        let core = self.core(node, built);
        finished(GtkControl { core }, node)
    }

    /// The peer of `node` over `widget`, a widget a look built and wires itself (a libadwaita
    /// row): the peer places it as the tree says and reads and shows no value of it, so the
    /// look keeps its own signals. A factory of another look answers `Self::Control` with it
    /// and keeps `GtkControl`. `placed` is `false` where the widget already sits where its
    /// parent wants it (a control inside the row that holds it).
    ///
    /// A [`NodeKind::ListRow`] over a `GtkListBoxRow` goes straight into the rows of its list:
    /// no row is made around it and no title is added to it.
    pub fn adopted_control(
        &mut self,
        node: &ResolvedNode,
        widget: &impl IsA<gtk4::Widget>,
        placed: bool,
    ) -> GtkControl {
        let mut built = Built::new(widget, TextSink::Kept);
        built.placed = placed;
        self.control(node, built)
    }

    /// Like [`Self::adopted_control`], for a row that must sit in a list (a libadwaita row
    /// warns outside one): the parent holds a list of that one row, and [`Self::native`]
    /// still answers the row.
    pub fn adopted_control_in_list(
        &mut self,
        node: &ResolvedNode,
        row: &gtk4::ListBoxRow,
    ) -> GtkControl {
        let holder = gtk4::ListBox::builder()
            .selection_mode(gtk4::SelectionMode::None)
            .focusable(false)
            .build();
        holder.append(row);
        let mut built = Built::new(row, TextSink::Kept);
        built.root = holder.upcast();
        built.native = Some(row.clone().upcast());
        self.control(node, built)
    }

    /// A dialog-like peer over the surface of its own node.
    pub(super) fn dialog_of(&mut self, node: &ResolvedNode, built: Built) -> GtkDialog {
        let surface = built.host.as_ref().and_then(|host| host.surface.clone());
        let core = self.core(node, built);
        finished(GtkDialog { core, surface }, node)
    }

    pub(super) fn search_of(&mut self, node: &ResolvedNode, built: Built) -> GtkSearch {
        let field = self
            .parent_host(node)
            .and_then(|parent| parent.anchor())
            .unwrap_or_else(|| built.control.clone());
        let core = self.core(node, built);
        finished(GtkSearch { core, field }, node)
    }

    /// The picture of `area`, in the form the window is in; the factory moves it as the window
    /// changes form.
    pub(super) fn picture(&self, area: &gtk4::DrawingArea) -> Picture {
        let picture = Picture::new(area.clone());
        picture.set_compact(self.compact.get());
        self.pictures.borrow_mut().push(picture.downgrade());
        picture
    }

    pub(super) fn diagram_of(
        &mut self,
        node: &ResolvedNode,
        area: gtk4::DrawingArea,
        text: TextSink,
        size: fn(&DrawnValues) -> (i32, i32),
        paint: Option<Painter>,
        picture: Option<Picture>,
    ) -> GtkDiagram {
        if let Some(paint) = paint {
            area.connect_scale_factor_notify(|area| area.queue_draw());
            let shown: Rc<RefCell<Option<Miniature>>> = Rc::default();
            self.miniatures
                .borrow_mut()
                .insert(node.id.clone(), (area.downgrade(), Rc::clone(&shown)));
            area.set_draw_func(move |area, cr, width, height| {
                if let Some(miniature) = shown.borrow().as_ref() {
                    paint(area, cr, f64::from(width), f64::from(height), miniature);
                }
            });
        }
        let mut built = Built::new(&area, text);
        // The parent aligns what it holds across its axis; a picture that the core caps keeps
        // its width and its place in a holder of its own, which takes that alignment.
        if picture.is_some() && node.kind == NodeKind::Preview {
            let holder = flow(gtk4::Orientation::Horizontal);
            holder.append(&area);
            let layout: crate::preferences::pictures::picture::ColumnLayout =
                gtk4::glib::Object::new();
            // The core says whether a picture narrower than its room sits in the middle.
            layout.set_start(!child(node).centered);
            holder.set_layout_manager(Some(layout));
            built.root = holder.upcast();
            built.native = Some(area.clone().upcast());
        } else if picture.is_some() && node.kind == NodeKind::Diagram {
            // A row diagram keeps the core size: a size request is only a minimum, so the
            // drawing takes the start of its slot and no free width.
            area.set_halign(gtk4::Align::Start);
            area.set_valign(gtk4::Align::Center);
        }
        let core = self.core(node, built);
        finished(
            GtkDiagram {
                core,
                area,
                size,
                picture,
                symbol_node: None,
            },
            node,
        )
    }

    pub(super) fn container(&mut self, node: &ResolvedNode, built: Built) -> (Core, gtk4::Widget) {
        let control = built.control.clone();
        (self.core(node, built), control)
    }

    /// Realizes what the core declares for the window of a dialog or a question
    /// (`ResolvedNode::dialog`): modal, resizable, the size it opens at and Escape, which only
    /// presses the button the core names. The window closes when the core answers that press.
    pub(super) fn behave(&mut self, built: &Built, node: &ResolvedNode) {
        let (Some(window), Some(declared)) =
            (built.control.downcast_ref::<gtk4::Window>(), &node.dialog)
        else {
            return;
        };
        window.set_modal(declared.modal);
        window.set_resizable(declared.resizable);
        // The width and least height the node declares, kept inside the visible area.
        let size = dialog_size_within(&node.layout, &self.table, Some(self.visible_area(node)));
        window.set_default_size(px(size.width), -1);
        window.set_height_request(match declared.height {
            DialogHeight::Content => -1,
            DialogHeight::Least(_) => px(size.height),
        });
        self.default_button(window.upcast_ref(), node);
        let Some(button) = declared.escape.clone() else {
            return;
        };
        let (sink, quiet) = (Rc::clone(&self.sink), Rc::clone(&self.quiet));
        let escape = gtk4::EventControllerKey::new();
        escape.set_propagation_phase(gtk4::PropagationPhase::Capture);
        escape.connect_key_pressed(move |_, key, _, _| {
            if key != gtk4::gdk::Key::Escape {
                return gtk4::glib::Propagation::Proceed;
            }
            if !quiet.get() {
                sink(UiEvent::Control {
                    node: button.clone(),
                    input: Edit::Press,
                });
            }
            gtk4::glib::Propagation::Stop
        });
        window.add_controller(escape);
    }

    /// Sends what the control of `node` read, unless a peer is writing a value the tree holds.
    /// A look that wires the widget it adopted for a control node reports through it.
    pub fn reporter(&self, node: &ResolvedNode) -> impl Fn(Edit) + 'static {
        let (sink, quiet, guard, id) = (
            Rc::clone(&self.sink),
            Rc::clone(&self.quiet),
            (node.kind != NodeKind::MenuButton).then(|| self.guard(node)),
            node.id.clone(),
        );
        move |input| {
            if quiet.get() {
                return;
            }
            if let Some(guard) = &guard {
                if guard.is_shown(&input) {
                    return;
                }
                guard.remember(&input);
            }
            sink(UiEvent::Control {
                node: id.clone(),
                input,
            });
        }
    }

    /// The guard of the control node, shared by its peer and its reporters.
    pub(super) fn guard(&self, node: &ResolvedNode) -> ValueGuard {
        self.guards
            .borrow_mut()
            .entry(node.id.clone())
            .or_default()
            .clone()
    }
}
