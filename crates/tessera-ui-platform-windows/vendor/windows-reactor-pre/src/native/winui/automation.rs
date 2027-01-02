use super::*;

/// Live-region activity collected while applying one mutation batch.
#[derive(Default)]
pub(super) struct LiveRegionBatch {
    text_changed: Vec<ObjectId>,
    became_live: Vec<ObjectId>,
}

impl WinUiAdapter {
    pub(super) fn set_automation_is_dialog(
        &self,
        object: ObjectId,
        is_dialog: bool,
    ) -> Result<(), WinUiError> {
        let element = self
            .ui_element(object)?
            .cast::<native::IDependencyObject>()?;
        static FACTORY: windows_core::imp::FactoryCache<
            native::AutomationProperties,
            IsDialogStatics,
        > = windows_core::imp::FactoryCache::new();
        FACTORY.call(|factory| {
            // SAFETY: the IID, method order and Boolean ABI are from the pinned Microsoft.UI.Xaml.winmd.
            unsafe {
                (Interface::vtable(factory).set_is_dialog)(
                    factory.as_raw(),
                    element.as_raw(),
                    u8::from(is_dialog),
                )
                .ok()
            }
        })?;
        Ok(())
    }

    pub(super) fn set_automation_raw(&self, object: ObjectId, raw: bool) -> Result<(), WinUiError> {
        let element = self
            .ui_element(object)?
            .cast::<native::IDependencyObject>()?;
        static FACTORY: windows_core::imp::FactoryCache<
            native::AutomationProperties,
            AccessibilityViewStatics,
        > = windows_core::imp::FactoryCache::new();
        FACTORY.call(|factory| {
            let vtable = Interface::vtable(factory);
            // SAFETY: the factory and element implement the public WinUI interfaces for these slots.
            unsafe {
                if raw {
                    (vtable.set_accessibility_view)(factory.as_raw(), element.as_raw(), 0).ok()
                } else {
                    let mut property = std::ptr::null_mut();
                    (vtable.accessibility_view_property)(factory.as_raw(), &mut property).ok()?;
                    let property: native::DependencyProperty =
                        windows_core::imp::Type::from_abi(property)?;
                    element.ClearValue(&property)
                }
            }
        })?;
        Ok(())
    }

    /// Tracks live settings and text changes for one `SetProperties` mutation.
    pub(super) fn record_live_regions(
        &mut self,
        batch: &mut LiveRegionBatch,
        object: ObjectId,
        set: &[Property],
        clear: &[PropertyId],
    ) {
        if clear.contains(&PropertyId::AutomationLiveSetting) {
            self.live_regions.remove(&object);
        }
        if let Some(property) = set
            .iter()
            .find(|property| property.id == PropertyId::AutomationLiveSetting)
        {
            if property.value == AutomationLiveSetting::Off.property_value() {
                self.live_regions.remove(&object);
            } else if self.live_regions.insert(object) {
                batch.became_live.push(object);
            }
        }
        // Text recorded before a region exists can only belong to a region that becomes live in
        // this batch, and those do not announce.
        if !self.live_regions.is_empty()
            && set
                .iter()
                .map(|property| property.id)
                .chain(clear.iter().copied())
                .any(|id| matches!(id, PropertyId::Text | PropertyId::AutomationName))
        {
            batch.text_changed.push(object);
        }
    }

    /// Raises `LiveRegionChanged` once for each live region whose text, or text in its content,
    /// changed in the batch. Regions that became live in the batch do not announce.
    pub(super) fn raise_live_regions(&self, batch: LiveRegionBatch) -> Result<(), WinUiError> {
        if batch.text_changed.is_empty() {
            return Ok(());
        }
        let mut visited = HashSet::new();
        let mut regions = Vec::new();
        for object in batch.text_changed {
            let mut current = Some(object);
            while let Some(object) = current {
                if !visited.insert(object) {
                    break;
                }
                if self.live_regions.contains(&object) && !batch.became_live.contains(&object) {
                    regions.push(object);
                }
                current = self.owners.get(&object).map(|(parent, _)| *parent);
            }
        }
        if regions.is_empty()
            || !native::AutomationPeer::ListenerExists(native::AutomationEvents::LiveRegionChanged)?
        {
            return Ok(());
        }
        for region in regions {
            if let Some(peer) = automation_peer(&self.ui_element(region)?)? {
                peer.RaiseAutomationEvent(native::AutomationEvents::LiveRegionChanged)?;
            }
        }
        Ok(())
    }

    pub(super) fn notify(
        &self,
        object: ObjectId,
        notification: &AutomationNotification,
    ) -> Result<(), WinUiError> {
        use AutomationNotificationKind as Kind;
        use AutomationNotificationProcessing as Processing;
        use native::AutomationNotificationKind as NativeKind;
        use native::AutomationNotificationProcessing as NativeProcessing;

        let Some(peer) = automation_peer(&self.ui_element(object)?)? else {
            return Err(
                windows_core::Error::new(native::E_FAIL, "element has no automation peer").into(),
            );
        };
        let kind = match notification.kind {
            Kind::ItemAdded => NativeKind::ItemAdded,
            Kind::ItemRemoved => NativeKind::ItemRemoved,
            Kind::ActionCompleted => NativeKind::ActionCompleted,
            Kind::ActionAborted => NativeKind::ActionAborted,
            Kind::Other => NativeKind::Other,
        };
        let processing = match notification.processing {
            Processing::ImportantAll => NativeProcessing::ImportantAll,
            Processing::ImportantMostRecent => NativeProcessing::ImportantMostRecent,
            Processing::All => NativeProcessing::All,
            Processing::MostRecent => NativeProcessing::MostRecent,
            Processing::CurrentThenMostRecent => NativeProcessing::CurrentThenMostRecent,
        };
        peer.RaiseNotificationEvent(
            kind,
            processing,
            &notification.text,
            &notification.activity_id,
        )?;
        Ok(())
    }
}

/// Returns the element's automation peer, or `None` for elements such as panels that have none.
fn automation_peer(
    element: &native::UIElement,
) -> windows_core::Result<Option<native::AutomationPeer>> {
    match native::FrameworkElementAutomationPeer::CreatePeerForElement(element) {
        Ok(peer) => Ok(Some(peer)),
        Err(error) if error.code().is_ok() => Ok(None),
        Err(error) => Err(error),
    }
}

windows_core::imp::define_interface!(
    AccessibilityViewStatics,
    AccessibilityViewStaticsVtbl,
    0xb1e3e0f3_112f_5966_87dc_7862d4ad50e5
);

#[repr(C)]
pub struct AccessibilityViewStaticsVtbl {
    base: windows_core::IInspectable_Vtbl,
    // IAutomationPropertiesStatics declares ten property/get/set triplets before AccessibilityView.
    preceding_methods: [usize; 30],
    accessibility_view_property: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut *mut core::ffi::c_void,
    ) -> windows_core::HRESULT,
    get_accessibility_view: usize,
    set_accessibility_view: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
        i32,
    ) -> windows_core::HRESULT,
}

windows_core::imp::define_interface!(
    IsDialogStatics,
    IsDialogStaticsVtbl,
    0xb1e3e0f3_112f_5966_87dc_7862d4ad50e5
);

#[repr(C)]
pub struct IsDialogStaticsVtbl {
    base: windows_core::IInspectable_Vtbl,
    preceding_methods: [usize; 78],
    set_is_dialog: unsafe extern "system" fn(
        *mut core::ffi::c_void,
        *mut core::ffi::c_void,
        u8,
    ) -> windows_core::HRESULT,
}
