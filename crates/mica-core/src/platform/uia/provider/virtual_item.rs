//! A non-materialized row owns no UI objects. Each call checks the list
//! identity and membership revision before forwarding to a live row.
use super::{Child, Child_Impl, Tree, invalid, unavailable};
use windows::Win32::{
    Foundation::{LPARAM, WPARAM},
    Graphics::Gdi::UpdateWindow,
    System::{
        Com::SAFEARRAY,
        Variant::{VARIANT, VT_BSTR},
    },
    UI::{
        Accessibility::*,
        WindowsAndMessaging::{SMTO_ABORTIFHUNG, SendMessageTimeoutW},
    },
};
use windows_core::{Error, IUnknown, IUnknownImpl, Interface, Ref, Result, implement};

/// UIA set positions are one-based, even for a row not yet realized.
pub(super) fn position(id: UIA_PROPERTY_ID, index: usize, len: usize) -> VARIANT {
    let value = if id == UIA_PositionInSetPropertyId {
        index.saturating_add(1)
    } else {
        len
    };
    i32::try_from(value).unwrap_or(-1).into()
}

#[implement(
    IRawElementProviderSimple,
    IRawElementProviderFragment,
    IVirtualizedItemProvider
)]
struct Row {
    tree: Tree,
    owner: i32,
    revision: u64,
    index: usize,
}

impl Row {
    fn fragment(&self) -> Result<IRawElementProviderFragment> {
        self.live()?.ok_or_else(unavailable)?.cast()
    }

    fn live(&self) -> Result<Option<IRawElementProviderSimple>> {
        let data = self.tree.data.lock().unwrap();
        data.realization(self.owner, self.index, self.revision)
            .ok_or_else(unavailable)?;
        let owner = data.index(self.owner).ok_or_else(unavailable)?;
        Ok(data
            .nodes
            .iter()
            .find(|n| n.parent == Some(owner) && n.item == Some(self.index))
            .map(|n| self.tree.child(n.id).into()))
    }
}

impl IItemContainerProvider_Impl for Child_Impl {
    fn FindItemByProperty(
        &self,
        start: Ref<IRawElementProviderSimple>,
        property: UIA_PROPERTY_ID,
        value: &VARIANT,
    ) -> Result<IRawElementProviderSimple> {
        let (count, revision) = self.node()?.collection.ok_or_else(invalid)?;
        let first = if let Some(item) = start.as_ref() {
            let previous = if let Ok(row) = item.cast_object_ref::<Row>() {
                if row.owner != self.id
                    || !row.tree.same_instance(&self.tree)
                    || row.revision != revision
                {
                    return Err(unavailable());
                }
                row.index
            } else {
                let child = item.cast_object_ref::<Child>()?;
                if !child.tree.same_instance(&self.tree) {
                    return Err(invalid());
                }
                let data = self.tree.data.lock().unwrap();
                let n = &data.nodes[data.index(child.id).ok_or_else(unavailable)?];
                if n.parent != data.index(self.id) {
                    return Err(invalid());
                }
                n.item.ok_or_else(invalid)?
            };
            previous.saturating_add(1)
        } else {
            0
        };
        let index = match property {
            UIA_PROPERTY_ID(0) => first,
            UIA_AutomationIdPropertyId if value.vt() == VT_BSTR => {
                // The discriminant is VT_BSTR. Borrow for the duration of this call.
                let key =
                    unsafe { String::from_utf16(&value.Anonymous.Anonymous.Anonymous.bstrVal) }
                        .map_err(|_| invalid())?;
                key.strip_prefix("item/")
                    .and_then(|s| s.parse::<usize>().ok())
                    .ok_or_else(Error::empty)?
            }
            _ => return Err(invalid()),
        };
        if index < first || index >= count {
            return Err(Error::empty());
        }
        let row = Row {
            tree: self.tree.clone(),
            owner: self.id,
            revision,
            index,
        };
        Ok(row.live()?.unwrap_or_else(|| row.into()))
    }
}
impl IRawElementProviderSimple_Impl for Row_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider)
    }
    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        Err(Error::empty())
    }
    fn GetPatternProvider(&self, id: UIA_PATTERN_ID) -> Result<IUnknown> {
        let item = self.live()?;
        if id == UIA_VirtualizedItemPatternId {
            let this: IVirtualizedItemProvider = self.to_interface();
            return this.cast();
        }
        unsafe { item.ok_or_else(unavailable)?.GetPatternProvider(id) }
    }
    fn GetPropertyValue(&self, id: UIA_PROPERTY_ID) -> Result<VARIANT> {
        if let Some(item) = self.live()? {
            return unsafe { item.GetPropertyValue(id) };
        }
        match id {
            UIA_PositionInSetPropertyId | UIA_SizeOfSetPropertyId => {
                let data = self.tree.data.lock().unwrap();
                let owner = data.index(self.owner).ok_or_else(unavailable)?;
                let (len, revision) = data.nodes[owner].collection.ok_or_else(unavailable)?;
                if revision != self.revision || self.index >= len {
                    return Err(unavailable());
                }
                Ok(position(id, self.index, len))
            }
            UIA_AutomationIdPropertyId => Ok(format!("item/{}", self.index).as_str().into()),
            UIA_IsOffscreenPropertyId => Ok(true.into()),
            _ => Err(unavailable()),
        }
    }
}
impl IRawElementProviderFragment_Impl for Row_Impl {
    fn Navigate(&self, direction: NavigateDirection) -> Result<IRawElementProviderFragment> {
        if direction == NavigateDirection_Parent {
            self.live()?;
            return Ok(self.tree.child(self.owner).into());
        }
        unsafe { self.fragment()?.Navigate(direction) }
    }
    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        unsafe { self.fragment()?.GetRuntimeId() }
    }
    fn BoundingRectangle(&self) -> Result<UiaRect> {
        unsafe { self.fragment()?.BoundingRectangle() }
    }
    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        Ok(std::ptr::null_mut())
    }
    fn SetFocus(&self) -> Result<()> {
        unsafe { self.fragment()?.SetFocus() }
    }
    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        self.live()?;
        Ok(self.tree.root().into())
    }
}
impl IVirtualizedItemProvider_Impl for Row_Impl {
    fn Realize(&self) -> Result<()> {
        if self.live()?.is_some() {
            return Ok(());
        }
        let hwnd = self.tree.window();
        let request = (self.owner, self.index, self.revision);
        self.tree
            .data
            .lock()
            .unwrap()
            .realizations
            .push_back(request);
        // A synchronous Realize must not return success with a placeholder.
        // Drop the provider lock before asking the owning thread to scroll.
        unsafe {
            let sent = SendMessageTimeoutW(
                hwnd,
                super::super::REALIZE,
                WPARAM(0),
                LPARAM(0),
                SMTO_ABORTIFHUNG,
                2000,
                None,
            );
            if sent.0 != 0 {
                let _ = UpdateWindow(hwnd);
            }
        }
        let mut data = self.tree.data.lock().unwrap();
        if let Some(i) = data.realizations.iter().position(|r| *r == request) {
            data.realizations.remove(i);
        }
        drop(data);
        self.live()?.map(|_| ()).ok_or_else(unavailable)
    }
}
