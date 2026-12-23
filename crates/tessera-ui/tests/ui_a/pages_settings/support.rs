// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

/// A profile whose single choice is a radio group, whatever the number of options.
pub(crate) struct Radios;

impl Profile for Radios {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = NodeKind;
    const FEW_OPTIONS: usize = usize::MAX;

    fn role(kind: NodeKind) -> NodeKind {
        kind
    }

    fn sidebar_role() -> NodeKind {
        NodeKind::Sidebar
    }
}

pub(crate) const LINE_HEIGHT: u32 =
    tessera_ui::toolkit::design_values::DesignValues::text(Text::Body);

pub(crate) use tessera_ui_test_support::test_support::TestTable as Table;

pub(crate) fn content() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
}

pub(crate) fn localizer() -> Rc<Localizer> {
    Rc::new(Localizer::with_locale("en"))
}

/// The model the pages draw: the defaults, with tools an agent may see, an integration the
/// session offers and screen edges whose four values differ.
pub(crate) fn model() -> PreferencesModel {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    model.general.mcp_enabled = true;
    model.general.mcp_listener = McpListenerState::Running;
    model.general.mcp_mode = McpMode::Control;
    model.general.mcp_tools = [
        McpToolRow {
            name: "list_windows".to_owned(),
            mutates: false,
        },
        McpToolRow {
            name: "move_window".to_owned(),
            mutates: true,
        },
    ]
    .to_vec();
    model.general.mcp_allowed_tools =
        vec!["list_windows".to_owned(), "move_window".to_owned()].into();
    model.general.notification_style = NotificationStyle::Hud;
    model.general.screen_padding = Margins {
        top: 12,
        right: 12,
        bottom: 12,
        left: 4,
    };
    model.debug.integration = Some(handle(IntegrationState::Absent));
    model
}

/// The integration of a session that offers one, in `state`.
pub(crate) fn handle(state: IntegrationState) -> IntegrationHandle {
    IntegrationHandle::new(Arc::new(Probe(state)))
}

pub(crate) struct Probe(pub(crate) IntegrationState);

impl IntegrationProvider for Probe {
    fn status(&self) -> IntegrationStatus {
        IntegrationStatus {
            kind: IntegrationKind::new(
                tessera_i18n::ids::UI_INTEGRATION_GNOME_TITLE,
                tessera_i18n::ids::UI_INTEGRATION_GNOME_DESCRIPTION,
                tessera_i18n::ids::UI_SECTION_INTEGRATION,
            ),
            state: self.0.clone(),
            location: "/home/reader/.local/share/gnome-shell/extensions".to_owned(),
        }
    }

    fn apply(&self, _confirmed: Confirmed) -> Result<IntegrationOutcome, IntegrationError> {
        Ok(IntegrationOutcome::Removed {
            cleanup_failures: Vec::new(),
        })
    }
}

/// Every change the session was asked for, in order.
pub(crate) type Asked = Rc<RefCell<Vec<PreferencesChange>>>;

/// A state object over `model`, one page of `section`, whose session takes every change and
/// logs it.
/// A state of one page, in a rig that answers changes through the page contract.
pub(crate) fn state_of(
    model: &PreferencesModel,
    section: SectionId,
) -> (Rig<SettingsState<Radios>>, Asked) {
    state_refusing(model, section, false)
}

/// The same, with a session that refuses every change when `refuses`.
pub(crate) fn state_refusing(
    model: &PreferencesModel,
    section: SectionId,
    refuses: bool,
) -> (Rig<SettingsState<Radios>>, Asked) {
    let asked: Asked = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&asked);
    let mut ui = UiModel::for_locale("en");
    ui.preferences.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    ui.preferences = model.clone();
    let snapshot = PreferencesDraft::from_model(ui);
    let page = SettingsState::<Radios>::new(
        content(),
        section,
        localizer(),
        Box::new(move || snapshot.clone()),
    )
    .expect("the page builds");
    let state = Rig::new(page, move |change| {
        log.borrow_mut().push(change);
        if refuses {
            Err(ChangeFailure::Rejected(
                "error-ui-preferences-mcp-tools-empty".to_owned(),
            ))
        } else {
            Ok(())
        }
    });
    (state, asked)
}

/// One line per node: id, kind, the catalog id of its text and the layout it declares; then
/// the value it shows, the level it reports and whether it is editable.
pub(crate) fn outline(node: &TreeNode, depth: usize, out: &mut String) {
    use std::fmt::Write as _;
    let text = node.text.as_ref().map_or("", |text| text.id.as_str());
    writeln!(
        out,
        "{}{} {:?} {text} {:?}",
        "  ".repeat(depth),
        node.id,
        node.kind,
        node.layout
    )
    .unwrap();
    if node.state != NodeState::None {
        writeln!(out, "{}= {:?}", "  ".repeat(depth + 1), node.state).unwrap();
    }
    if node.level != Level::Info {
        writeln!(out, "{}level {:?}", "  ".repeat(depth + 1), node.level).unwrap();
    }
    if !node.enabled {
        writeln!(out, "{}disabled", "  ".repeat(depth + 1)).unwrap();
    }
    for child in &node.children {
        outline(child, depth + 1, out);
    }
}

pub(crate) fn outlined(tree: &Tree) -> String {
    let mut out = String::new();
    outline(tree.root(), 0, &mut out);
    out
}

pub(crate) fn frames_of(tree: &Tree) -> Vec<Frame> {
    frames_in(
        tree,
        Viewport {
            size: Size {
                width: 700,
                height: 2000,
            },
            compact: false,
        },
    )
}

/// The frames in a window `width` px wide, as the window the core declares would report it.
pub(crate) fn frames_in_window(tree: &Tree, width: u32) -> Vec<Frame> {
    frames_in(
        tree,
        tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.viewport(Size {
            width,
            height: 2000,
        }),
    )
}

fn frames_in(tree: &Tree, viewport: Viewport) -> Vec<Frame> {
    solve(
        tree,
        &Table,
        viewport,
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |_, limit| Size {
            width: 160.min(limit),
            height: LINE_HEIGHT,
        },
    )
}

/// The frames with the picture measured as a provider measures it: a preview keeps the
/// aspect its frame declares, capped at its width; every other leaf is a line of text.
pub(crate) fn frames_with_picture(tree: &Tree, width: u32) -> Vec<Frame> {
    solve(
        tree,
        &Table,
        tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.viewport(Size {
            width,
            height: 2000,
        }),
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |node, limit| match &node.preview {
            Some(frame) => {
                let wide = frame.cap_width.map_or(limit, |cap| limit.min(cap as u32));
                Size {
                    width: wide,
                    height: (f64::from(wide) * frame.aspect).round() as u32,
                }
            }
            None => Size {
                width: 160.min(limit),
                height: LINE_HEIGHT,
            },
        },
    )
}

pub(crate) fn node<'a>(tree: &'a Tree, id: &NodeId) -> &'a TreeNode {
    tree.get(id).unwrap_or_else(|| panic!("{id} is declared"))
}

/// The strip of a session whose integration is in `state`, with no change running.
pub(crate) fn strip(state: IntegrationState) -> IntegrationStrip {
    IntegrationStrip {
        status: Some(handle(state).status().clone()),
        running: false,
        outcome: None,
    }
}

pub(crate) fn settings_page(section: SectionId) -> Tree {
    let model = model();
    let (state, _) = state_of(&model, section);
    state.tree().clone()
}
