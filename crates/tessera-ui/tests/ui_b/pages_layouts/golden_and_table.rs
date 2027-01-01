// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn the_layouts_golden_covers_the_cycle_the_add_and_the_table() {
    let names = [
        "the cycle",
        "another layout shown",
        "one layout per area",
        "one layout per monitor",
        "every layout in the cycle",
    ];
    let mut golden = String::new();
    for (name, page) in names.into_iter().zip(every_scene()) {
        writeln!(golden, "# {name}").unwrap();
        outline(&page, 0, &mut golden);
    }
    insta::assert_snapshot!("layouts", golden);
}

#[test]
fn boxed_layouts_are_flush_with_their_neighboring_cards() {
    let model = model();
    let page = page(&content(), &state(&model), &model);
    let split = find(&page, &page.id.child("split"));
    let cycle = find(split, &split.id.child("cycle"));
    let gallery = find(cycle, &layouts::gallery_id(&page.id));
    let group = find(&page, &page.id.child("where"));
    let table = find(group, &group.id.child("table"));
    for node in [gallery, table] {
        assert_eq!(
            tessera_ui::toolkit::layout::margin_of(node, &model.drawn),
            0
        );
    }
}

#[test]
fn the_table_has_one_row_per_area_and_one_cell_per_monitor() {
    let plain = model();
    let areas = per_area();
    let monitors = per_monitor();

    let rows_of = |page: &TreeNode| {
        let table = find(
            find(page, &page.id.child("where")),
            &page.id.child("where").child("table"),
        );
        assert_eq!(table.kind, NodeKind::Table);
        table.clone()
    };

    let one = rows_of(&page(&content(), &state(&plain), &plain));
    let ids: Vec<String> = one.children.iter().map(|row| row.id.to_string()).collect();
    assert_eq!(
        ids,
        ["preferences/window/content/page:layouts/where/table/row:tiling.layout"],
        "without areas of their own the table has one row, which changes the layout in use"
    );
    assert_eq!(one.children[0].children.len(), 1, "one column of monitors");

    let areas = rows_of(&page(&content(), &state(&areas), &areas));
    let ids: Vec<String> = areas
        .children
        .iter()
        .map(|row| row.id.to_string())
        .collect();
    assert_eq!(
        ids,
        [
            "preferences/window/content/page:layouts/where/table/row:workspaces.row.0",
            "preferences/window/content/page:layouts/where/table/row:workspaces.row.1"
        ]
    );

    let monitors = rows_of(&page(&content(), &state(&monitors), &monitors));
    let head = &monitors.children[0];
    use tessera_ui::toolkit::layout::Weight;
    for column in &head.children {
        assert_eq!(column.layout.weight, Weight::Semibold, "{}", column.id);
    }
    for row in &monitors.children[1..] {
        assert_eq!(row.layout.weight, Weight::Bold, "{}", row.id);
    }
    assert_eq!(
        head.children
            .iter()
            .map(|column| column.id.key("column").expect("a monitor").to_owned())
            .collect::<Vec<_>>(),
        ["Left", "Right"],
        "the columns are named only when there are several"
    );
    let second = &monitors.children[2];
    let chosen: Vec<&str> = second
        .children
        .iter()
        .map(|line| {
            let cell = line.children.last().expect("the choice ends its line");
            cell.options[cell.selected.expect("a layout is chosen")]
                .key
                .as_str()
        })
        .collect();
    assert_eq!(
        chosen,
        ["layout-wide", "layout-maximized"],
        "a cell saved for one monitor wins over the layout of its area"
    );
}

#[test]
fn a_switch_the_session_cannot_back_is_left_out_and_the_table_stays() {
    let mut closed = per_monitor();
    closed.general.unavailable.insert(
        "workspaces.per-workspace-layouts".to_owned(),
        "why".to_owned(),
    );

    let page = page(&content(), &state(&closed), &closed);

    let group = find(&page, &page.id.child("where"));
    let kinds: Vec<NodeKind> = group.children.iter().map(|node| node.kind).collect();
    assert_eq!(
        kinds,
        [NodeKind::Card, NodeKind::Table],
        "the switches are one card, above the table"
    );
    let form = &group.children[0];
    assert_eq!(form.children.len(), 1, "only the monitor switch is left");
    assert_eq!(form.children[0].id.key("row"), Some("session.arrangement"));
}

#[test]
fn the_layouts_page_text_is_in_every_shipped_catalog() {
    let mut ids = BTreeMap::new();
    for scene in every_scene() {
        texts(&scene, &mut ids);
    }
    assert!(ids.contains_key("ui-layouts-where-title") && ids.contains_key("ui-layouts-in-use"));

    tessera_ui_test_support::test_support::catalog::assert_every_text_is_in_every_shipped_catalog(
        &ids,
    );
}

#[test]
fn the_page_realizes_one_peer_per_node_in_every_language() {
    for scene in every_scene() {
        let tree = tree_of(scene);
        for locale in shipped_locales() {
            let mut realizer = Realizer::new(RecordingFactory::default());

            realizer
                .realize(
                    &tree,
                    &DrawnValues::DEFAULT,
                    &Localizer::with_locale(locale),
                    Placement::Containers,
                )
                .expect("the page realizes");

            let created: Vec<(NodeId, NodeKind)> = realizer
                .factory()
                .calls()
                .into_iter()
                .filter_map(|call| match call {
                    Call::Create { id, kind, .. } => Some((id, kind)),
                    _ => None,
                })
                .collect();
            // The wide form shows no node that only the compact form has.
            let declared: Vec<(NodeId, NodeKind)> = tree
                .realized_nodes(false)
                .map(|node| (node.id.clone(), node.kind))
                .collect();
            assert_eq!(created, declared);
        }
    }
}

#[test]
fn a_refusal_stands_in_a_line_under_the_gallery_and_one_under_the_table() {
    let model = model();
    let reasons = Refusals {
        gallery: Some(
            TextRef::new(tessera_i18n::ids::UI_LAYOUTS_CHANGE_REFUSED)
                .arg("reason", TextArg::Data("no".to_owned())),
        ),
        table: Some(
            TextRef::new(tessera_i18n::ids::UI_LAYOUTS_CHANGE_REFUSED)
                .arg("reason", TextArg::Data("nope".to_owned())),
        ),
        ..Refusals::default()
    };
    let tree = tree_of(layouts::page(
        &content(),
        &state(&model),
        &model,
        &reasons,
        Vec::new(),
    ));
    let page = layouts::page_id(&content());

    let under_gallery = tree.get(&page.child("error")).expect("the line");
    let under_table = tree
        .get(&page.child("where").child("error"))
        .expect("the line");
    for (line, reason) in [(under_gallery, "no"), (under_table, "nope")] {
        assert_eq!(line.kind, NodeKind::Feedback);
        assert_eq!(
            line.text.as_ref().expect("a text"),
            &TextRef::new(tessera_i18n::ids::UI_LAYOUTS_CHANGE_REFUSED)
                .arg("reason", TextArg::Data(reason.to_owned()))
        );
    }

    let none = tree_of(page_without_refusal(&model));
    assert!(none.nodes().all(|node| node.kind != NodeKind::Feedback));
}
