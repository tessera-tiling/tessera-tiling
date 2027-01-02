// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_ui::preferences::pages::settings_state::sections;
use tessera_ui::toolkit::layout::Compact;

#[test]
fn the_mouse_link_asks_the_window_for_its_section_and_asks_the_session_nothing() {
    let model = model();
    let (mut state, asked) = state_of(&model, SectionId::Mouse);
    let link = state
        .tree()
        .nodes()
        .find(|node| node.opens.is_some())
        .expect("the Mouse page links to another section")
        .id
        .clone();

    let request = state.on_event(&link, Edit::Press);

    assert!(
        request.iter().any(|effect| matches!(
            effect,
            PageEffect::Settings(SettingsRequest::OpenSection(SectionId::Shortcuts))
        )),
        "the link asks the window for its section: {request:?}"
    );
    assert!(asked.borrow().is_empty(), "the session is asked nothing");
}

#[test]
fn the_settings_sections_are_the_three_pages_in_window_order_with_what_they_follow() {
    use tessera_ui::preferences::pages::driver::Follow;
    use tessera_ui::preferences::pages::settings_state::sections;

    assert_eq!(
        sections(),
        [SectionId::Application, SectionId::Spacing, SectionId::Mouse]
    );
    let model = model();
    for (section, follows) in [
        (SectionId::Application, Follow::Nothing),
        (SectionId::Spacing, Follow::Nothing),
        (SectionId::Mouse, Follow::Session),
    ] {
        let (state, _) = state_of(&model, section);
        assert_eq!(state.follows(), follows, "{section:?}");
    }
}

#[test]
fn a_refused_number_keeps_its_draft_in_the_tree_until_escape_drops_it() {
    let model = model();
    let (mut state, asked) = state_of(&model, SectionId::Application);
    let row = state
        .tree()
        .nodes()
        .find(|node| {
            node.children
                .iter()
                .any(|child| child.kind == NodeKind::Number)
        })
        .expect("the application page has a number box")
        .id
        .clone();
    let control = row.child("control");
    let draft = |state: &SettingsState<Radios>| match &state.tree().get(&control).unwrap().state {
        NodeState::Number(number) => number.draft.clone(),
        other => panic!("a number box shows a number: {other:?}"),
    };

    state.on_event(&control, Edit::Text("abc".to_owned()));
    assert_eq!(draft(&state).as_deref(), Some("abc"));
    assert!(state.tree().get(&row.child("error")).is_some());
    assert!(asked.borrow().is_empty());

    assert_eq!(
        state.on_escape().unwrap(),
        tessera_ui::preferences::pages::state::Escape::Refresh(control.clone())
    );
    assert_eq!(draft(&state), None);
    assert!(state.tree().get(&row.child("error")).is_none());
    assert_eq!(
        state.on_escape().unwrap(),
        tessera_ui::preferences::pages::state::Escape::Pass,
        "nothing is left to drop"
    );
}

/// A node has no frame in the compact form only when the core declares it hidden there (and
/// everything under it goes with it).
fn only_hidden_nodes_lack_a_frame(tree: &Tree, frames: &[Frame]) {
    fn walk(node: &TreeNode, frames: &[Frame]) {
        match frames.iter().find(|frame| frame.id == node.id) {
            Some(_) => {}
            None => {
                assert_eq!(
                    node.layout.compact,
                    Compact::Hide,
                    "{} has no frame and is not declared hidden when compact",
                    node.id
                );
                return;
            }
        }
        // The body of a closed fold is not laid out.
        if node.kind == tessera_ui::toolkit::component::NodeKind::Fold
            && node.state != tessera_ui::toolkit::component::NodeState::Checked(true)
        {
            return;
        }
        for child in &node.children {
            walk(child, frames);
        }
    }
    walk(tree.root(), frames);
}

/// A 430 px window is compact for the core, and on it every page keeps each frame inside the
/// window and side by side with its siblings; the picture of the spacing never grows past its
/// declared `cap_width`.
#[test]
fn every_page_fits_a_compact_window() {
    let width = tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.compact_width();
    assert!(tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.is_compact(width));

    for &section in sections() {
        let tree = settings_page(section);
        let frames = frames_in_window(&tree, width);
        only_hidden_nodes_lack_a_frame(&tree, &frames);
        for frame in &frames {
            assert!(
                frame.rect.x + frame.rect.width <= width,
                "{section:?}: {} leaves the window: {:?}",
                frame.id,
                frame.rect
            );
        }
        for node in tree.nodes() {
            let shown: Vec<&Frame> = node
                .children
                .iter()
                .filter_map(|child| frames.iter().find(|frame| frame.id == child.id))
                .collect();
            for (index, first) in shown.iter().enumerate() {
                for second in &shown[index + 1..] {
                    let (a, b) = (first.rect, second.rect);
                    let apart = a.x + a.width <= b.x
                        || b.x + b.width <= a.x
                        || a.y + a.height <= b.y
                        || b.y + b.height <= a.y;
                    assert!(
                        a.width == 0 || a.height == 0 || b.width == 0 || b.height == 0 || apart,
                        "{section:?}: {} {a:?} overlaps {} {b:?}",
                        first.id,
                        second.id
                    );
                }
            }
            if let Some(cap) = node.preview.as_ref().and_then(|frame| frame.cap_width) {
                let width = frames
                    .iter()
                    .find(|frame| frame.id == node.id)
                    .map(|frame| frame.rect.width)
                    .expect("a shown preview has a frame");
                assert!(
                    f64::from(width) <= cap,
                    "{section:?}: {} is wider than its cap {cap}",
                    node.id
                );
            }
        }
    }
}

#[test]
fn application_page_draws_no_notice_preview_in_the_reference_room() {
    let tree = settings_page(SectionId::Application);
    assert!(
        tree.nodes().all(|node| node.kind != NodeKind::Preview),
        "the sample notice stays a test button, never a preview picture"
    );
    assert!(
        tree.nodes().any(|node| node.kind == NodeKind::Button
            && node.id.key("row") == Some(ControlId::TestNotification.id())),
        "the test notice button stays on the page"
    );
}

/// The first group stands where the spacing picture ends: the page opens with the
/// prototype 22 px block padding, the picture keeps its framed height, and the group
/// follows it after the section gap. Together with the prototype text metrics the group lands on 357 px wide and 340 px compact.
#[test]
fn the_first_group_stands_on_the_spacing_picture_line() {
    let tree = settings_page(SectionId::Spacing);
    // The page hangs in the production shell, as the reader opens it: the shell gives
    // the content column its padding, so the head stands below the page top.
    let mut root = shell(|_| true, SectionId::Spacing, None).root().clone();
    let content_id = content();
    fn graft(node: &mut TreeNode, content: &NodeId, page: &TreeNode) -> bool {
        if node.id == *content {
            node.children.clear();
            node.children.push(page.clone());
            return true;
        }
        node.children
            .iter_mut()
            .any(|child| graft(child, content, page))
    }
    let page = node(&tree, &spacing::page_id(&content_id)).clone();
    assert!(graft(&mut root, &content_id, &page));
    let tree = Tree::new(root).expect("the shell with the grafted page is a tree");
    let page = node(&tree, &spacing::page_id(&content()));
    let page_id = spacing::page_id(&content());
    let preview = page_id.child("spacing-preview");
    let head = page
        .children
        .iter()
        .find(|child| child.id == page_id.child("page-head"))
        .expect("the head leads the page");
    let first = page
        .children
        .iter()
        .skip_while(|child| child.id != preview)
        .skip(1)
        .find(|child| child.kind == NodeKind::Group)
        .expect("a group follows the picture");
    let frames = frames_with_picture(&tree, 1120);
    let at = |id: &NodeId| {
        frames
            .iter()
            .find(|frame| frame.id == *id)
            .unwrap_or_else(|| panic!("{id} has a frame"))
            .rect
    };
    // Room-relative, like the fixtures: the window chrome stands above the content.
    let origin = at(&content_id).y;
    assert_eq!(
        at(&head.id).y - origin,
        22,
        "the page opens with 22 px above its head"
    );
    assert_eq!(
        at(&preview).height,
        285,
        "the picture keeps its framed height"
    );
    assert_eq!(
        at(&first.id).y - (at(&preview).y + at(&preview).height),
        14,
        "the group follows the picture after the section gap"
    );
}
