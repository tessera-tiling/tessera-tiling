use super::*;

impl WinUiAdapter {
    pub(super) fn answer_item_focus(
        &mut self,
        object: ObjectId,
        completion: Callback<Result<bool, FocusError>>,
    ) -> Result<(), WinUiError> {
        let Some(&(list, RelationId::Items)) = self.owners.get(&object) else {
            completion.call(Ok(false));
            return Ok(());
        };
        let Some(Handle::Data(item)) = self.handles.get(&object) else {
            return Err(WinUiError::InvalidObject(object));
        };
        let content = item
            .Lookup(&self.data_content_key)?
            .cast::<native::DependencyObject>()?;
        let list = self.ui_element(list)?.cast::<native::DependencyObject>()?;
        let states = Rc::clone(&self.pending_focus_states);
        let done = completion.clone();
        // A list move can rebuild the container, and a closing menu restores its own focus.
        // Resolve the container after those native changes, not when the reference is published.
        let task = native::DispatcherQueueHandler::new(local::task(move || {
            let result = item_container(&list, &content, None).map_or(Ok(false), |container| {
                super::adapter::programmatic_focus(&container, &states, object)
                    .map_err(|error| integration_error(error.into()))
            });
            done.call(result);
        }));
        if !native::DispatcherQueue::GetForCurrentThread()?
            .TryEnqueueWithPriority(native::DispatcherQueuePriority::Low, &task)?
        {
            completion.call(Ok(false));
        }
        Ok(())
    }
}

fn item_container(
    node: &native::DependencyObject,
    content: &native::DependencyObject,
    container: Option<&native::UIElement>,
) -> Option<native::UIElement> {
    if node == content {
        return container.cloned();
    }
    let item = node
        .cast::<native::ListViewItem>()
        .ok()
        .and_then(|item| item.cast::<native::UIElement>().ok());
    let container = item.as_ref().or(container);
    let count = native::VisualTreeHelper::GetChildrenCount(node).ok()?;
    (0..count).find_map(|at| {
        let child = native::VisualTreeHelper::GetChild(node, at).ok()?;
        item_container(&child, content, container)
    })
}
