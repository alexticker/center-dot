//! The window fragment root navigates direct children only.
use super::{Root_Impl, unavailable};
use windows::Win32::{
    System::{Com::SAFEARRAY, Variant::VARIANT},
    UI::{Accessibility::*, Input::KeyboardAndMouse::SetFocus},
};
use windows_core::{Error, IUnknown, IUnknownImpl, Result};

impl IRawElementProviderSimple_Impl for Root_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider)
    }
    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        unsafe { UiaHostProviderFromHwnd(self.tree.window()) }
    }
    fn GetPropertyValue(&self, _: UIA_PROPERTY_ID) -> Result<VARIANT> {
        Ok(VARIANT::default())
    }
    // windows-rs writes a null interface and returns S_OK for Error::empty().
    fn GetPatternProvider(&self, _: UIA_PATTERN_ID) -> Result<IUnknown> {
        Err(Error::empty())
    }
}
impl IRawElementProviderFragment_Impl for Root_Impl {
    fn Navigate(&self, d: NavigateDirection) -> Result<IRawElementProviderFragment> {
        let data = self.tree.data.lock().unwrap();
        if data.dead {
            return Err(unavailable());
        }
        let n = match d {
            NavigateDirection_FirstChild => data.hierarchy.first_child(None),
            NavigateDirection_LastChild => data.hierarchy.last_child(None),
            _ => None,
        };
        n.map(|i| self.tree.child(data.nodes[i].id).into())
            .ok_or_else(Error::empty)
    }
    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        Ok(std::ptr::null_mut())
    }
    fn BoundingRectangle(&self) -> Result<UiaRect> {
        self.tree.bounds(None)
    }
    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        Ok(std::ptr::null_mut())
    }
    fn SetFocus(&self) -> Result<()> {
        unsafe {
            let _ = SetFocus(Some(self.tree.window()));
        }
        Ok(())
    }
    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        Ok(self.to_interface())
    }
}
impl IRawElementProviderFragmentRoot_Impl for Root_Impl {
    fn ElementProviderFromPoint(&self, x: f64, y: f64) -> Result<IRawElementProviderFragment> {
        // Native calls can re-enter the provider, so fetch bounds before locking.
        let frame = self.tree.bounds(None)?;
        let (x, y) = (x - frame.left, y - frame.top);
        let data = self.tree.data.lock().unwrap();
        if data.dead {
            return Err(unavailable());
        }
        if x >= 0.
            && x < frame.width
            && y >= 0.
            && y < frame.height
            && let Some(id) = data.at_point(x, y)
        {
            return Ok(self.tree.child(id).into());
        }
        Ok(self.to_interface())
    }
    fn GetFocus(&self) -> Result<IRawElementProviderFragment> {
        let data = self.tree.data.lock().unwrap();
        if data.dead {
            return Err(unavailable());
        }
        data.nodes
            .iter()
            .find(|n| n.focus)
            .map(|n| self.tree.child(n.id).into())
            .ok_or_else(Error::empty)
    }
}
