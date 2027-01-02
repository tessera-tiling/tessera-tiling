// SPDX-License-Identifier: GPL-3.0-or-later
//! The first decision is independent of the Preferences page selection.
use crate::preferences::{
    AreaInitials, PreferencesModel, layout_message,
    pages::{
        notices::{band_shape, banner_row},
        previews::{miniature_of, picture_aspect},
        rows::{KEY_CAPS, LINE_ROW, form_row, group_card, key_caps},
        shortcuts::keycap_titles_on,
    },
    shortcuts::joined,
};
use crate::preview::PreviewRect;
use crate::stacking::Presentation;
use crate::toolkit::component::{
    HeadingLevel, Level, Live, Look, Miniature, MiniaturePiece, NodeKind as Kind, NodeState,
    PreviewFrame, Symbol, TextArg, TextRef, Tree, TreeNode,
};
use crate::toolkit::design_values::DesignValues;
use crate::toolkit::id::{NodeId, Surface};
use crate::toolkit::layout::{Align, Axis, LayoutSpec, SizeRule};
use crate::toolkit::names::{Color, Measure, Spacing, Text};
use tessera_core::{actions::ids as command, layout::LayoutId};
use tessera_i18n::ids::*;

/// The keys of the command `id`, one title per key; empty when it has none.
fn keys(model: &PreferencesModel, id: &str) -> Vec<String> {
    let names = model.general.terms.modifier_names;
    let accelerators = &model.shortcuts.command_accelerators;
    accelerators.get(id).map_or_else(Vec::new, |keys| {
        keycap_titles_on(names, keys, &model.localizer())
    })
}

/// The keys of the command `id` in one word, as a menu writes them.
pub fn key(model: &PreferencesModel, id: &str) -> String {
    joined(model.general.terms.modifier_names, &keys(model, id))
}

/// The applications of the two pictures. Their names are the same in every language.
const APPS: [&str; 3] = ["Firefox", "Terminal", "Editor"];

/// Where the windows lie before Tessera arranges them, in percent of the picture: left, top,
/// width and height. Each covers the one before it and leaves its name to be read.
const SCATTER: [[f64; 4]; 3] = [
    [5.0, 5.0, 46.0, 50.0],
    [49.0, 11.0, 45.0, 52.0],
    [23.0, 42.0, 50.0, 54.0],
];

/// The windows as a person left them: one over another, in no layout.
fn scattered(model: &PreferencesModel) -> Miniature {
    let area = model.drawn.preview.area;
    let (across, down) = (
        f64::from(area.width()) / 100.0,
        f64::from(area.height()) / 100.0,
    );
    let piece = |([x, y, width, height], app): ([f64; 4], &str)| MiniaturePiece {
        window: None,
        rect: PreviewRect {
            x: x * across,
            y: y * down,
            width: width * across,
            height: height * down,
        },
        letter: app.to_owned(),
        main: false,
    };
    Miniature {
        layout: LayoutId::Floating,
        tiled: Vec::new(),
        floating: SCATTER.into_iter().zip(APPS).map(piece).collect(),
        hidden: 0,
        picture_aspect: None,
    }
}

/// The windows as the layout in use arranges them. The floating layout leaves them alone.
fn arranged(model: &PreferencesModel) -> Miniature {
    if model.selected_layout == LayoutId::Floating {
        return scattered(model);
    }
    let initials = AreaInitials {
        tiled: APPS.map(|s| s.into()).to_vec(),
        floating: Vec::new(),
    };
    miniature_of(model, model.selected_layout, &initials)
}

/// A picture over its caption. Two figures share the width of the page in equal parts.
fn figure(id: NodeId, picture: Miniature, caption: TextRef, model: &PreferencesModel) -> TreeNode {
    let frame = PreviewFrame {
        layout: Some(picture.layout),
        aspect: picture_aspect(&model.drawn),
        cap_width: None,
        spacing: None,
        layout_spacing: None,
        windows: None,
        options: None,
    };
    let drawing = TreeNode::new(id.child("preview"), Kind::Preview)
        .with_text(caption.clone())
        // The caption says what the picture shows.
        .with_decorative(true)
        .with_preview(frame)
        .with_miniature(picture);
    let caption = TreeNode::new(id.child("caption"), Kind::Note)
        .with_text(caption)
        .with_layout(LayoutSpec {
            text_align: Align::Center,
            text_align_compact: Align::Center,
            ..LayoutSpec::of(Kind::Note)
        });
    TreeNode::new(id, Kind::Group)
        .with_layout(LayoutSpec {
            gap: Some(Spacing::Tight),
            size: SizeRule::Fill,
            ..LayoutSpec::of(Kind::Group)
        })
        .with_children([drawing, caption])
}

/// The windows before and after, with an arrow from one to the other.
fn pictures(root: &NodeId, model: &PreferencesModel) -> TreeNode {
    let id = root.child("picture");
    let layout = TextArg::Text(TextRef::new(layout_message(model.selected_layout)));
    let arrow = TreeNode::new(id.child("arrow"), Kind::Info)
        .with_text(TextRef::verbatim("→"))
        .with_decorative(true)
        .with_layout(LayoutSpec {
            text: Some(Text::Title),
            ink: Some(Color::SecondaryText),
            ..LayoutSpec::of(Kind::Info)
        });
    TreeNode::new(id.clone(), Kind::Group)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Center,
            gap: Some(Spacing::Related),
            ..LayoutSpec::of(Kind::Group)
        })
        .with_children([
            figure(
                id.child("before"),
                scattered(model),
                TextRef::new(UI_WELCOME_BEFORE),
                model,
            ),
            arrow,
            figure(
                id.child("after"),
                arranged(model),
                TextRef::new(UI_WELCOME_AFTER).arg("layout", layout),
                model,
            ),
        ])
}

/// The size of the mark at the head of the page.
pub const MARK_SIZE: SizeRule = SizeRule::Metric(Measure::BrandMarkSize);

/// The icon of Tessera beside the title and the sentence that says what Tessera does.
fn head(root: &NodeId) -> TreeNode {
    let id = root.child("head");
    let mark = TreeNode::new(id.child("mark"), Kind::Diagram)
        .with_symbol(Symbol::OwnApplication)
        .with_decorative(true)
        .with_layout(LayoutSpec {
            size: MARK_SIZE,
            ..LayoutSpec::of(Kind::Diagram)
        });
    let text = id.child("text");
    let title = TreeNode::new(text.child("title"), Kind::Info)
        .with_text(TextRef::new(UI_WELCOME_TITLE))
        .with_heading(HeadingLevel::One)
        .with_layout(LayoutSpec {
            text: Some(Text::Title),
            ..LayoutSpec::of(Kind::Info)
        });
    let intro =
        TreeNode::new(text.child("intro"), Kind::Note).with_text(TextRef::new(UI_WELCOME_INTRO));
    let texts = TreeNode::new(text, Kind::Group)
        .with_layout(LayoutSpec {
            size: SizeRule::Fill,
            ..LayoutSpec::of(Kind::Group)
        })
        .with_children([title, intro]);
    TreeNode::new(id, Kind::Group)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Center,
            gap: Some(Spacing::Row),
            ..LayoutSpec::of(Kind::Group)
        })
        .with_children([mark, texts])
}

/// The card that says what is missing: its title, and under it what that means.
fn missing(id: NodeId, level: Level, lines: impl IntoIterator<Item = TextRef>) -> TreeNode {
    let mut card = banner_row(id, level, lines, None);
    band_shape(&mut card, true);
    // The parts of the page keep one distance.
    card.layout.lead = None;
    card
}

pub fn id() -> NodeId {
    NodeId::root(Surface::Secondary).child("welcome")
}

pub fn tree(model: &PreferencesModel) -> Option<TreeNode> {
    Install::default().tree(model)
}

/// The page where the system holds a permission; `asked` says that the reader asked for it and
/// it has not arrived, so the card says what to do in the settings of the system.
pub fn permission_tree(model: &PreferencesModel, asked: bool) -> Option<TreeNode> {
    build(model, asked)
}

fn build(model: &PreferencesModel, asked: bool) -> Option<TreeNode> {
    let welcome = model.welcome?;
    let root = id();
    let l = model.localizer();
    let group = root.child("keys");
    let spoken = |label: &str, cmd| TextRef::verbatim(format!("{label}   {}", key(model, cmd)));
    let caps = |id: &NodeId, cmd| {
        key_caps(id, keys(model, cmd).into_iter().map(TextRef::verbatim))
            .into_iter()
            .map(|cap| cap.with_decorative(true))
            .collect::<Vec<_>>()
    };
    let rows: Vec<_> = [
        command::CYCLE_LAYOUT,
        command::FOCUS_CW,
        command::SWAP_MAIN,
        command::TOGGLE_FLOAT,
        command::TOGGLE_TILING,
    ]
    .into_iter()
    .filter(|cmd| !keys(model, cmd).is_empty())
    .map(|cmd| {
        let label = crate::preferences::commands::command_label(cmd, &l);
        let row = group.child("card").child(cmd);
        let name = TreeNode::new(row.child("copy").child("label"), Kind::Info)
            .with_text(TextRef::verbatim(label.clone()))
            .with_decorative(true);
        let line = row.child("keys");
        let line = TreeNode::new(line.clone(), Kind::Group)
            .with_layout(KEY_CAPS)
            .with_accessible_name(spoken(&label, cmd))
            .with_children(caps(&line, cmd));
        form_row(row, [name], [line])
            .with_look(Look::ReadRow)
            .with_layout(LayoutSpec {
                size: SizeRule::Intrinsic,
                ..LINE_ROW
            })
    })
    .collect();
    let heading = if rows.len() == 5 {
        UI_WELCOME_FIVE
    } else {
        UI_SECTION_SHORTCUTS
    };
    let shortcuts =
        (!rows.is_empty()).then(|| group_card(group, Some(TextRef::new(heading)), rows));
    let mut body = TreeNode::new(root.clone(), Kind::SecondarySurface)
        .with_text(TextRef::new(UI_WELCOME_TITLE))
        .with_layout(LayoutSpec {
            pad: Some(Spacing::Page),
            gap: Some(Spacing::Related),
            ..LayoutSpec::of(Kind::SecondarySurface)
        })
        .with_child(head(&root))
        .with_child(pictures(&root, model))
        .with_children(shortcuts);
    if welcome.needs_permission {
        let detail = if asked {
            model.permission_pane.turn_on_id()
        } else {
            UI_WELCOME_MISSING_DETAIL
        };
        let lines = [UI_WELCOME_MISSING, detail].map(TextRef::new);
        body = body.with_child(
            missing(root.child("missing"), Level::Warning, lines).with_live(Live::Polite),
        );
    }
    let login = TreeNode::new(login(), Kind::Switch)
        .with_look(Look::CaptionedCheckbox)
        .with_state(NodeState::Checked(welcome.start_at_login.unwrap_or(false)))
        .with_enabled(welcome.start_at_login.is_some())
        .with_disabled_reason(
            welcome
                .start_at_login
                .is_none()
                .then(|| TextRef::new(UI_WELCOME_UNAVAILABLE)),
        )
        .with_text(TextRef::new(UI_WELCOME_LOGIN));
    let footer = TreeNode::new(footer(), Kind::Footer).with_layout(LayoutSpec {
        axis: Axis::Horizontal,
        gap: Some(Spacing::Related),
        buttons: Some(Align::End),
        ..LayoutSpec::of(Kind::Footer)
    });
    let later =
        TreeNode::new(later_button(), Kind::Button).with_text(TextRef::new(UI_WELCOME_LATER));
    let main = TreeNode::new(main_button(), Kind::Button)
        .with_prominent()
        .with_enabled(welcome.can_arrange || welcome.needs_permission)
        .with_disabled_reason(
            (!welcome.can_arrange && !welcome.needs_permission)
                .then(|| TextRef::new(UI_WELCOME_CONNECTING)),
        )
        .with_text(TextRef::new(if welcome.needs_permission {
            UI_WELCOME_PERMISSION
        } else {
            UI_WELCOME_ARRANGE
        }));
    // The line of all shortcuts stands with the answers: no screen is so low that it is cut.
    let all = (!keys(model, command::SHOW_SHORTCUTS).is_empty()).then(|| {
        let line = answers().child("all");
        let mut caps = caps(&line, command::SHOW_SHORTCUTS);
        caps[0].layout.lead = Some(Spacing::Tight);
        TreeNode::new(line.clone(), Kind::Group)
            .with_layout(LayoutSpec {
                line_gap: Some(Spacing::Stacked),
                wrap: true,
                ..KEY_CAPS
            })
            .with_accessible_name(spoken(&l.text(UI_WELCOME_ALL), command::SHOW_SHORTCUTS))
            .with_child(
                TreeNode::new(line.child("label"), Kind::Note)
                    .with_text(
                        TextRef::new(UI_FORM_LABEL)
                            .arg("label", TextArg::Text(TextRef::new(UI_WELCOME_ALL))),
                    )
                    .with_decorative(true),
            )
            .with_children(caps)
    });
    let answers = TreeNode::new(answers(), Kind::Group)
        .with_layout(LayoutSpec {
            gap: body.layout.gap,
            ..LayoutSpec::of(Kind::Group)
        })
        .with_children(
            all.into_iter()
                .chain([login, footer.with_children([later, main])]),
        );
    Some(body.with_child(answers))
}

/// The page in two parts, for a window that scrolls the content and keeps the answers in place:
/// the content, the answers, and the margin that belongs around both. The two parts stand as far
/// apart as the parts of the content.
pub fn split(mut page: TreeNode) -> Option<(TreeNode, TreeNode, Option<Spacing>)> {
    let mut answers = page.children.pop()?;
    let margin = page.layout.pad.take();
    page.kind = Kind::Group;
    answers.children.last_mut()?.kind = Kind::Group;
    Some((page, answers, margin))
}

/// The window asks a question, so it opens in front of the other windows and takes the
/// keyboard, at the start and when the person opens the application again. A refresh of an
/// open window never raises it.
pub const PRESENTATION: Presentation = Presentation::user_requested();

/// The width the window opens at, where the screen has room for it.
pub const WIDTH: u32 = 640;

/// The height that shows the whole page at [`WIDTH`]. On a lower screen the content scrolls.
pub const HEIGHT: u32 = 720;

/// The width of the screen the window leaves free: one page margin at each side.
pub const FREE_WIDTH: u32 = 2 * DesignValues::PAGE_TOP;

/// The height of the screen the window leaves free: two page margins above it and two below it.
pub const FREE_HEIGHT: u32 = 4 * DesignValues::PAGE_TOP;

/// The width from which the page takes its narrow form.
pub const COMPACT_WIDTH: u32 = 460;

mod presentation;
pub use presentation::{
    Destination, closed, confirms, default_tab, destination, footer_fitting_room, footer_gap,
    opened, stack_actions, tab_order,
};

#[derive(Debug, PartialEq)]
pub enum Action {
    Change(crate::preferences::PreferencesChange),
    /// Ask the system for the permission; the window stays open.
    AskPermission,
}

/// The primary action may be unavailable while reconnecting or awaiting login. `answers` is the
/// line of the two buttons, or the part that ends with it.
pub fn initial_focus(answers: &TreeNode) -> &NodeId {
    let footer = answers
        .children
        .last()
        .filter(|last| !last.children.is_empty())
        .unwrap_or(answers);
    footer
        .children
        .iter()
        .rev()
        .find(|button| button.enabled)
        .map_or(&footer.id, |button| &button.id)
}

/// The part that keeps its place at the foot of the window while the rest scrolls: the login
/// choice over the two buttons.
pub fn answers() -> NodeId {
    id().child("answers")
}

/// The choice to open Tessera at login.
pub fn login() -> NodeId {
    answers().child("login")
}

/// The line of the two buttons.
pub fn footer() -> NodeId {
    answers().child("footer")
}

/// The button that leaves everything as it is.
pub fn later_button() -> NodeId {
    footer().child("later")
}

/// The button that arranges the windows, or asks for what is missing first.
pub fn main_button() -> NodeId {
    footer().child("main")
}

pub fn event(
    state: crate::preferences::Welcome,
    node: &NodeId,
    input: crate::preferences::edit::Edit,
) -> Option<Action> {
    use crate::preferences::{PreferencesChange as C, WelcomePress as P, edit::Edit};
    match input {
        Edit::Toggle(value) if *node == login() && state.start_at_login.is_some() => {
            Some(Action::Change(C::SetWelcomeStartAtLogin(value)))
        }
        Edit::Press if *node == later_button() => Some(Action::Change(C::PressWelcome(P::NotNow))),
        Edit::Press if *node == main_button() && state.needs_permission => {
            Some(Action::AskPermission)
        }
        Edit::Press if *node == main_button() && state.can_arrange => {
            Some(Action::Change(C::PressWelcome(P::Arrange)))
        }
        _ => None,
    }
}

use crate::{
    IntegrationAction, IntegrationFlow, IntegrationJob, IntegrationOutcome, IntegrationResult,
};

/// Consent belongs to this window, never to the login choice.
#[derive(Default)]
pub struct Install {
    flow: IntegrationFlow,
    job: Option<IntegrationJob>,
    result: Option<IntegrationResult>,
}

impl Install {
    pub fn tree(&self, model: &PreferencesModel) -> Option<TreeNode> {
        let mut root = build(model, false)?;
        let Some(handle) = model
            .debug
            .integration
            .as_ref()
            .filter(|_| !model.debug.window_manager_reachable())
        else {
            return Some(root);
        };
        let status = handle.status();
        let footer = root.children.last_mut()?.children.last_mut()?;
        let button = footer.children.last_mut()?;
        let mut text = TextRef::new(status.reason());
        let (mut level, mut detail) = (Level::Info, None);
        let install = IntegrationAction::Install;
        let available = status.state.actions().contains(&install);
        button.enabled = available && self.job.is_none();
        if self.job.is_some() {
            text = TextRef::new(UI_INTEGRATION_WORKING);
        } else if matches!(self.result, Some(Ok(IntegrationOutcome::NextLogin)))
            || status.state == crate::IntegrationState::NextLogin
        {
            button.enabled = false;
            text = TextRef::new(UI_WELCOME_INSTALLED);
            detail = Some(UI_WELCOME_RELOGIN);
        } else if let Some(result) = &self.result {
            let (outcome, reason) =
                crate::view_model::integration_outcome(status.kind, result, &model.localizer());
            text = TextRef::verbatim(reason);
            if outcome == Level::Failure {
                button.text = Some(TextRef::new(UI_INTEGRATION_RETRY));
                level = Level::Warning;
            } else {
                button.enabled = false;
            }
        } else if available {
            level = Level::Warning;
            detail = Some(super::integration::detail(&status.state));
            button.text = Some(TextRef::new(crate::integration::action_label_id(
                install,
                &status.state,
            )));
        }
        let lines: Vec<_> = std::iter::once(text)
            .chain(detail.map(TextRef::new))
            .collect();
        button.disabled_reason = (!button.enabled).then(|| TextRef::lines(lines.iter().cloned()));
        let card = missing(id().child("integration"), level, lines).with_live(Live::Polite);
        root.children.insert(root.children.len() - 1, card);
        Some(root)
    }

    pub fn ask(&mut self, model: &PreferencesModel) -> Option<Tree> {
        if model.debug.window_manager_reachable()
            || model.welcome.is_none()
            || matches!(self.result, Some(Ok(IntegrationOutcome::NextLogin)))
        {
            return None;
        }
        let status = model.debug.integration.as_ref()?.status();
        self.flow
            .request(IntegrationAction::Install, &status.state)
            .ok()?;
        let question = Tree::whole(super::dialogs::consent(
            &id(),
            IntegrationAction::Install,
            status,
        ));
        if question.is_none() {
            self.flow.cancel();
        }
        question
    }

    pub fn answer(&mut self, model: &PreferencesModel, yes: bool) -> bool {
        let Some(handle) = model.debug.integration.as_ref().filter(|h| {
            yes && model.welcome.is_some()
                && !model.debug.window_manager_reachable()
                && h.status()
                    .state
                    .actions()
                    .contains(&IntegrationAction::Install)
        }) else {
            self.flow.cancel();
            return false;
        };
        let Some(consent) = self.flow.confirm() else {
            return false;
        };
        self.result = None;
        self.job = Some(handle.spawn(consent));
        true
    }

    /// Whether an installation runs, so [`Self::poll`] has a result to wait for.
    pub const fn is_running(&self) -> bool {
        self.job.is_some()
    }

    pub fn poll(&mut self) -> bool {
        let Some(result) = self.job.as_ref().and_then(IntegrationJob::poll) else {
            return false;
        };
        self.result = Some(result);
        self.flow.finish();
        self.job = None;
        true
    }
}
