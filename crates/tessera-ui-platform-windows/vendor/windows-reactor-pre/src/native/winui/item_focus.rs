use super::*;

/// The property of a data item that holds the content of its row.
pub(super) const DATA_CONTENT: &str = "Content";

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

/// The place of the item that the key went to, or that holds the control it went to, in the
/// ListView of a Border's StackPanel child.
pub(super) fn focused_item(
    border: &native::Border,
    args: &native::KeyRoutedEventArgs,
) -> Option<usize> {
    let source = args.cast::<native::RoutedEventArgs>().ok()?;
    let source = source.OriginalSource().ok()?;
    let source = source.cast::<native::DependencyObject>().ok()?;
    let is_row = source.cast::<native::ListViewItem>().is_ok();
    let panel = border.Child().ok()?.cast::<native::IPanel>().ok()?;
    let children = panel.Children().ok()?;
    let list = (0..children.Size().ok()?)
        .find_map(|at| children.GetAt(at).ok()?.cast::<native::ListView>().ok())?;
    let items = list.cast::<native::IItemsControl>().ok()?.Items().ok()?;
    let key = HSTRING::from(DATA_CONTENT);
    let shows = |at| {
        let item = items.GetAt(at).ok()?;
        let item = item.cast::<IMap<HSTRING, IInspectable>>().ok()?;
        let content = item.Lookup(&key).ok()?;
        let content = content.cast::<native::DependencyObject>().ok()?;
        Some(holds(&content, &source) || is_row && holds(&source, &content))
    };
    (0..items.Size().ok()?)
        .find(|at| shows(*at) == Some(true))
        .and_then(|at| usize::try_from(at).ok())
}

/// Whether `target` is `node` or stands under it.
fn holds(node: &native::DependencyObject, target: &native::DependencyObject) -> bool {
    node == target
        || (0..native::VisualTreeHelper::GetChildrenCount(node).unwrap_or_default()).any(|at| {
            native::VisualTreeHelper::GetChild(node, at).is_ok_and(|child| holds(&child, target))
        })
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
