//! Single-selection containers and the items that belong to them.
use super::{Child_Impl, Container, Kind, Request, invalid, unavailable};
use windows::Win32::{
    Foundation::E_OUTOFMEMORY,
    System::{
        Com::SAFEARRAY,
        Ole::{SafeArrayCreateVector, SafeArrayDestroy, SafeArrayPutElement},
        Variant::VT_UNKNOWN,
    },
    UI::Accessibility::*,
};
use windows_core::{BOOL, Error, HRESULT, Interface, Result};

fn operation_error() -> Error {
    Error::from_hresult(HRESULT(UIA_E_INVALIDOPERATION as i32))
}

impl ISelectionItemProvider_Impl for Child_Impl {
    fn Select(&self) -> Result<()> {
        self.queue(Request::Activate)
    }
    fn AddToSelection(&self) -> Result<()> {
        {
            let data = self.tree.data.lock().unwrap();
            let i = data.index(self.id).ok_or_else(unavailable)?;
            if data.nodes[i].kind.selected().ok_or_else(invalid)? {
                return Ok(());
            }
            if let Some(owner) = data.hierarchy.selection_container(i)
                && data.hierarchy.selection(owner).next().is_some()
            {
                return Err(operation_error());
            }
        }
        self.Select()
    }
    fn RemoveFromSelection(&self) -> Result<()> {
        self.node()?;
        Err(operation_error())
    }
    fn IsSelected(&self) -> Result<BOOL> {
        self.node()?
            .kind
            .selected()
            .map(Into::into)
            .ok_or_else(invalid)
    }
    fn SelectionContainer(&self) -> Result<IRawElementProviderSimple> {
        let data = self.tree.data.lock().unwrap();
        let i = data.index(self.id).ok_or_else(unavailable)?;
        let parent = data
            .hierarchy
            .selection_container(i)
            .ok_or_else(Error::empty)?;
        Ok(self.tree.child(data.nodes[parent].id).into())
    }
}

impl ISelectionProvider_Impl for Child_Impl {
    fn GetSelection(&self) -> Result<*mut SAFEARRAY> {
        let ids: Vec<_> = {
            let data = self.tree.data.lock().unwrap();
            let i = data.index(self.id).ok_or_else(unavailable)?;
            if !data.nodes[i].kind.owns_selection() {
                return Err(invalid());
            }
            data.hierarchy
                .selection(i)
                .map(|child| data.nodes[child].id)
                .collect()
        };
        // For VT_UNKNOWN the input is the interface pointer itself.
        // SafeArrayPutElement retains its own reference for the caller.
        unsafe {
            let array = SafeArrayCreateVector(VT_UNKNOWN, 0, ids.len() as u32);
            if array.is_null() {
                return Err(Error::from_hresult(E_OUTOFMEMORY));
            }
            for (i, id) in ids.into_iter().enumerate() {
                let provider: IRawElementProviderSimple = self.tree.child(id).into();
                if let Err(error) = SafeArrayPutElement(array, &(i as i32), provider.as_raw()) {
                    let _ = SafeArrayDestroy(array);
                    return Err(error);
                }
            }
            Ok(array)
        }
    }
    fn CanSelectMultiple(&self) -> Result<BOOL> {
        self.node()?;
        Ok(false.into())
    }
    fn IsSelectionRequired(&self) -> Result<BOOL> {
        Ok(matches!(
            self.node()?.kind,
            Kind::Container(Container::Tab) | Kind::Combo(_)
        )
        .into())
    }
}

impl ISelectionProvider2_Impl for Child_Impl {
    fn FirstSelectedItem(&self) -> Result<IRawElementProviderSimple> {
        self.selection_endpoint(false)
    }
    fn LastSelectedItem(&self) -> Result<IRawElementProviderSimple> {
        self.selection_endpoint(true)
    }
    fn CurrentSelectedItem(&self) -> Result<IRawElementProviderSimple> {
        // These containers are single-selection. Focus may be on a different
        // member while navigating a toolbar or dropdown with the keyboard.
        self.selection_endpoint(false)
    }
    fn ItemCount(&self) -> Result<i32> {
        let data = self.tree.data.lock().unwrap();
        let owner = data.index(self.id).ok_or_else(unavailable)?;
        Ok(data.hierarchy.selection(owner).count() as i32)
    }
}

impl Child_Impl {
    fn selection_endpoint(&self, last: bool) -> Result<IRawElementProviderSimple> {
        let data = self.tree.data.lock().unwrap();
        let owner = data.index(self.id).ok_or_else(unavailable)?;
        let mut members = data.hierarchy.selection(owner);
        let index = if last {
            members.next_back()
        } else {
            members.next()
        }
        .ok_or_else(Error::empty)?;
        Ok(self.tree.child(data.nodes[index].id).into())
    }
}
