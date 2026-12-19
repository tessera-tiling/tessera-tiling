// SPDX-License-Identifier: GPL-3.0-or-later
/// `tree_node` as the realizer would hand it over, with no parent, under the text "title".
#[allow(dead_code)]
fn resolved(tree_node: &TreeNode) -> ResolvedNode {
    let mut node = ResolvedNode::of(
        tree_node,
        None,
        0,
        Position::Container(container_hints(tree_node, false, &DrawnValues::DEFAULT)),
        &Localizer::with_locale("en"),
        Rc::new(DrawnValues::DEFAULT),
    );
    node.text = Some("title".to_owned());
    node
}

/// The rows of the page that holds `id`, with the state that decides the input of its
/// controls; `refuse` makes the session refuse every change.
#[allow(dead_code)]
fn rows_state(id: &str, refuse: bool) -> Rig<RowsState<AppKitProfile>> {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let draft = PreferencesDraft::for_locale("en");
    let section = draft
        .pages(&localizer)
        .into_iter()
        .find(|page| page.controls.iter().any(|control| control.id == id))
        .expect("a page has the control")
        .section;
    let parent = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content");
    let page = RowsState::new(
        parent,
        section,
        localizer,
        Box::new(|| PreferencesDraft::for_locale("en")),
    )
    .expect("the page has rows");
    let mut state = Rig::over(page, move |_| {
        if refuse {
            Err(ChangeFailure::Rejected("refused".to_owned()))
        } else {
            Ok(())
        }
    });
    // The groups start closed and a closed one realizes no peer: the number rows below
    // are read, so the state opens every fold the way a press on its arrow does.
    let folds: Vec<NodeId> = state
        .tree()
        .nodes()
        .filter(|node| node.kind == NodeKind::Fold)
        .map(|node| node.id.clone())
        .collect();
    for fold in folds {
        state
            .on_control(&fold, Edit::Toggle(true))
            .expect("a fold opens");
    }
    state
}

/// A realizer whose peers report to the returned list.
#[allow(dead_code)]
fn listening(mtm: MainThreadMarker) -> (Realizer<AppKitFactory>, Rc<RefCell<Vec<UiEvent>>>) {
    let heard = Rc::new(RefCell::new(Vec::new()));
    let sink = Rc::clone(&heard);
    let realizer = Realizer::new(AppKitFactory::new(
        mtm,
        Arc::new(UnsupportedOpener),
        Rc::new(move |event| sink.borrow_mut().push(event)),
    ));
    (realizer, heard)
}

/// The number node of the control `id` in `tree`.
#[allow(dead_code)]
fn number_node<'a>(tree: &'a Tree, id: &str) -> &'a TreeNode {
    tree.nodes()
        .find(|node| node.kind == NodeKind::Number && node.id.key("row") == Some(id))
        .expect("the control is a number")
}

/// The id of the refusal line under the row of the control `id`.
#[allow(dead_code)]
fn refusal_id(tree: &Tree, id: &str) -> NodeId {
    tree.nodes()
        .find(|node| node.kind == NodeKind::ListRow && node.id.key("row") == Some(id))
        .expect("the control has a row")
        .id
        .child("error")
}

/// The knob and the box of the number peer `id`.
#[allow(dead_code)]
fn knob_and_box(
    realizer: &Realizer<AppKitFactory>,
    id: &NodeId,
) -> (Retained<NSSlider>, Retained<NSTextField>) {
    let object = record(realizer, id).object.expect("a number has a knob");
    let slider = object
        .downcast::<NSSlider>()
        .expect("the number is a slider");
    // SAFETY: reading the superview of a live view on the main thread is valid.
    let stack = unsafe { slider.superview() }
        .and_then(|view| view.downcast::<NSStackView>().ok())
        .expect("the knob and the box share a stack");
    let field = stack
        .arrangedSubviews()
        .iter()
        .find_map(|view| view.downcast::<NSTextField>().ok())
        .expect("a box beside the knob");
    (slider, field)
}

/// The user ends an edit in the box: its action is sent.
#[allow(dead_code)]
fn type_in(field: &NSTextField, text: &str) {
    field.setStringValue(&NSString::from_str(text));
    // SAFETY: the action and the target are the ones the control holds, on the main thread.
    unsafe { field.sendAction_to(field.action(), field.target().as_deref()) };
}

/// The image the last peer made shows.
#[allow(dead_code)]
fn shown_image(factory: &AppKitFactory) -> Retained<NSImage> {
    let peers = factory.peers();
    let object = peers.last().and_then(|record| record.object.as_ref());
    let view = object
        .and_then(|object| object.downcast_ref::<NSImageView>())
        .expect("an image view");
    view.image().expect("the node has a picture")
}

/// A named case that runs on the main thread.
type Case = (&'static str, fn(MainThreadMarker));
