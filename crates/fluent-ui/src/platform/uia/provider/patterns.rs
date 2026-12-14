//! Interaction patterns post validated requests to the owning UI thread.
use super::{Child_Impl, Kind, Request, invalid};
use windows::Win32::UI::Accessibility::*;
use windows_core::{BOOL, BSTR, PCWSTR, Result};

impl IScrollItemProvider_Impl for Child_Impl {
    fn ScrollIntoView(&self) -> Result<()> {
        self.queue(Request::Scroll)
    }
}
impl IInvokeProvider_Impl for Child_Impl {
    fn Invoke(&self) -> Result<()> {
        self.queue(Request::Activate)
    }
}
impl IExpandCollapseProvider_Impl for Child_Impl {
    fn Expand(&self) -> Result<()> {
        self.enqueue(Request::Activate, Some(true))
    }
    fn Collapse(&self) -> Result<()> {
        self.enqueue(Request::Activate, Some(false))
    }
    fn ExpandCollapseState(&self) -> Result<ExpandCollapseState> {
        self.node()?.expansion_state().ok_or_else(invalid)
    }
}
impl IToggleProvider_Impl for Child_Impl {
    fn Toggle(&self) -> Result<()> {
        self.queue(Request::Activate)
    }
    fn ToggleState(&self) -> Result<ToggleState> {
        match self.node()?.kind {
            Kind::Mixed => Ok(ToggleState_Indeterminate),
            Kind::Toggle(v) | Kind::ToggleButton(v) => Ok(ToggleState(v as i32)),
            _ => Err(invalid()),
        }
    }
}
impl IRangeValueProvider_Impl for Child_Impl {
    fn SetValue(&self, val: f64) -> Result<()> {
        if matches!(self.node()?.kind, Kind::Progress(..)) {
            return Err(invalid());
        }
        let (lo, hi, _) = self.range()?;
        if !(lo as f64..=hi as f64).contains(&val) {
            return Err(invalid());
        }
        self.queue(Request::Set(val.round() as i32))
    }
    fn Value(&self) -> Result<f64> {
        Ok(self.range()?.2 as f64)
    }
    fn IsReadOnly(&self) -> Result<BOOL> {
        Ok(matches!(self.node()?.kind, Kind::Progress(..)).into())
    }
    fn Maximum(&self) -> Result<f64> {
        Ok(self.range()?.1 as f64)
    }
    fn Minimum(&self) -> Result<f64> {
        Ok(self.range()?.0 as f64)
    }
    fn LargeChange(&self) -> Result<f64> {
        let (lo, hi, _) = self.range()?;
        Ok(f64::from(crate::primitives::range_step(lo, hi)))
    }
    fn SmallChange(&self) -> Result<f64> {
        self.range()?;
        Ok(1.)
    }
}
impl IValueProvider_Impl for Child_Impl {
    fn SetValue(&self, val: &PCWSTR) -> Result<()> {
        if val.is_null() {
            return Err(invalid());
        }
        let text = unsafe { val.to_string() }.map_err(|_| invalid())?;
        let n = self.node()?;
        let (lo, hi) = match n.kind {
            Kind::Search(_) | Kind::Text(_) if n.accepts_text(&text) => {
                return self.queue(Request::Text(text));
            }
            Kind::Edit(lo, hi, _) => (lo, hi),
            _ => return Err(invalid()),
        };
        let v = text.trim().parse::<i32>().map_err(|_| invalid())?;
        if !(lo..=hi).contains(&v) {
            return Err(invalid());
        }
        self.queue(Request::Set(v))
    }
    fn Value(&self) -> Result<BSTR> {
        match self.node()?.kind {
            Kind::Edit(_, _, s) | Kind::Search(s) | Kind::Text(s) => Ok(s.as_str().into()),
            _ => Err(invalid()),
        }
    }
    fn IsReadOnly(&self) -> Result<BOOL> {
        Ok(self
            .node()?
            .editor
            .is_some_and(|e| e.policy.read_only)
            .into())
    }
}
