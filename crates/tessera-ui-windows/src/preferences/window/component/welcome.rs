// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

impl PreferencesWindow {
    pub(super) fn welcome_view(
        &self,
        model: &PreferencesModel,
        context: &mut ViewContext<Self>,
    ) -> View {
        let localizer = self.app.localizer();
        let Some((body, footer)) = super::super::welcome_parts(model) else {
            return StackPanel::new().into();
        };
        context.window_title(localizer.text(tessera_i18n::ids::UI_WELCOME_TITLE));
        let room = (self.width <= 460, self.width);
        let content = render_with_focus(&body, &localizer, context, room, None, None);
        let target = self.page_item.clone();
        let primary = footer
            .children
            .iter()
            .rev()
            .find(|node| node.enabled)
            .map(|node| (node.id.clone(), &self.page_item));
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
            .content(grid)
            .on_preview_key_down(RoutedCallback::new(move |info: KeyEventInfo| {
                info.key.0 == 27 && sender.send(Message::Remote(RemoteEvent::Closed))
            }))
            .into()
    }
}
