// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

impl PreferencesWindow {
    pub(super) fn welcome_view(
        &self,
        model: &PreferencesModel,
        context: &mut ViewContext<Self>,
    ) -> View {
        let localizer = self.app.localizer();
        use tessera_ui::preferences::welcome;
        let Some((mut body, footer, inset)) = welcome::tree(model).and_then(welcome::split) else {
            return StackPanel::new().into();
        };
        // The shortcut group supplies a title but has no heading level or frame.
        for group in &mut body.children {
            if group.kind == NodeKind::Group && group.text.is_some() {
                group.look = tessera_ui::toolkit::component::Look::Headed;
            }
        }
        let padding = inset.map_or(0, |name| Win32Translation.spacing(name));
        let width = self.width.saturating_sub(2 * padding);
        let room = (width <= 460, width);
        let content = render_with_focus(&body, &localizer, context, room, None, None);
        let target = self.page_item.clone();
        let action = welcome::initial_focus(&footer);
        let primary = Some((action.clone(), &self.page_item));
        let buttons = render_with_focus(&footer, &localizer, context, room, None, primary);
        context.use_effect("welcome-focus", 0_u64, move || {
            let _ = target.request_focus();
            None
        });
        let sender = context.sender();
        let grid = Grid::new()
            .rows([GridLength::STAR, GridLength::Auto])
            .keyed_children(vec![
                KeyedView::new(
                    "body",
                    Border::new()
                        .grid_row(0)
                        .content(ScrollViewer::new().content(content)),
                ),
                KeyedView::new("actions", Border::new().grid_row(1).content(buttons)),
            ]);
        Border::new()
            .padding(Thickness::uniform(f64::from(padding)))
            .content(grid)
            .on_preview_key_down(RoutedCallback::new(move |info: KeyEventInfo| {
                info.key.0 == 27 && sender.send(Message::Remote(RemoteEvent::Closed))
            }))
            .into()
    }
}
