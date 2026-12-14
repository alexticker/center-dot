//! COM fragment providers. Keep the two windows-rs implement macros in this
//! module so their generated implementation types are private to the provider.
#![allow(non_snake_case, non_upper_case_globals)]
mod patterns;
mod root;
mod selection;
mod text;
mod virtual_item;

use super::{ACTION, Container, Kind, Node, Request, Tree};
use windows::Win32::{
    Foundation::*,
    Graphics::{Direct2D::Common::D2D_RECT_F, Gdi::ClientToScreen},
    System::{
        Com::SAFEARRAY,
        Ole::{SafeArrayCreateVector, SafeArrayDestroy, SafeArrayPutElement},
        Variant::{VARIANT, VT_I4},
    },
    UI::{
        Accessibility::*,
        Input::KeyboardAndMouse::IsWindowEnabled,
        WindowsAndMessaging::{GetClientRect, IsIconic, IsWindowVisible, PostMessageW},
    },
};
use windows_core::{Error, HRESULT, IUnknown, IUnknownImpl, Interface, Result, implement};

fn unavailable() -> Error {
    Error::from_hresult(HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32))
}
fn invalid() -> Error {
    Error::from_hresult(E_INVALIDARG)
}
pub(super) fn doubles(values: &[f64]) -> Result<*mut SAFEARRAY> {
    unsafe {
        let data = SafeArrayCreateVector(
            windows::Win32::System::Variant::VT_R8,
            0,
            values.len() as u32,
        );
        if data.is_null() {
            return Err(Error::from_hresult(E_OUTOFMEMORY));
        }
        for (i, v) in values.iter().enumerate() {
            if let Err(e) = SafeArrayPutElement(data, &(i as i32), std::ptr::from_ref(v).cast()) {
                let _ = SafeArrayDestroy(data);
                return Err(e);
            }
        }
        Ok(data)
    }
}
impl Tree {
    fn same_instance(&self, other: &Self) -> bool {
        // The window manager may reuse an HWND after the old tree was retired.
        std::sync::Arc::ptr_eq(&self.data, &other.data)
    }
    pub(super) fn root(&self) -> Root {
        Root { tree: self.clone() }
    }
    pub(super) fn child(&self, id: i32) -> Child {
        Child {
            tree: self.clone(),
            id,
        }
    }
    pub(super) fn bounds(&self, rect: Option<D2D_RECT_F>) -> Result<UiaRect> {
        let h = self.window();
        let mut area = RECT::default();
        let mut origin = POINT::default();
        unsafe {
            GetClientRect(h, &mut area)?;
            ClientToScreen(h, &mut origin).ok()?;
            if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() {
                return Ok(UiaRect::default());
            }
        }
        let (left, top, right, bottom) = if let Some(r) = rect {
            (
                r.left.max(0.),
                r.top.max(0.),
                r.right.min(area.right as f32),
                r.bottom.min(area.bottom as f32),
            )
        } else {
            (0., 0., area.right as f32, area.bottom as f32)
        };
        if right <= left || bottom <= top {
            return Ok(UiaRect::default());
        }
        Ok(UiaRect {
            left: origin.x as f64 + left as f64,
            top: origin.y as f64 + top as f64,
            width: (right - left) as f64,
            height: (bottom - top) as f64,
        })
    }
}

#[implement(
    IRawElementProviderSimple,
    IRawElementProviderFragment,
    IRawElementProviderFragmentRoot
)]
pub(super) struct Root {
    tree: Tree,
}
#[implement(
    IRawElementProviderSimple,
    IRawElementProviderFragment,
    IInvokeProvider,
    IToggleProvider,
    IRangeValueProvider,
    IValueProvider,
    IScrollItemProvider,
    IExpandCollapseProvider,
    ISelectionProvider2,
    ITextProvider2,
    IItemContainerProvider,
    ISelectionItemProvider
)]
pub(super) struct Child {
    tree: Tree,
    id: i32,
}

impl Child_Impl {
    fn node(&self) -> Result<Node> {
        let data = self.tree.data.lock().unwrap();
        let i = data.index(self.id).ok_or_else(unavailable)?;
        Ok(data.nodes[i].clone())
    }
    fn queue(&self, req: Request) -> Result<()> {
        self.enqueue(req, None)
    }
    fn enqueue(&self, req: Request, expand: Option<bool>) -> Result<()> {
        let target = if expand.is_some() {
            let node = self.node()?;
            if matches!(node.kind, Kind::TreeItem(_)) {
                node.arrow
                    .ok_or_else(|| Error::from_hresult(HRESULT(UIA_E_INVALIDOPERATION as i32)))?
                    .0
            } else {
                self.id
            }
        } else {
            self.id
        };
        let h = self.tree.window();
        if !unsafe { IsWindowVisible(h).as_bool() && IsWindowEnabled(h).as_bool() } {
            return Err(unavailable());
        }
        let mut data = self.tree.data.lock().unwrap();
        let i = data.index(target).ok_or_else(unavailable)?;
        if !data.nodes[i].accepts(&req) {
            return Err(unavailable());
        }
        data.pending.push_back((target, req, expand));
        if let Err(e) = unsafe { PostMessageW(Some(h), ACTION, WPARAM(0), LPARAM(0)) } {
            data.pending.pop_back();
            return Err(e);
        }
        Ok(())
    }
    fn range(&self) -> Result<(i32, i32, i32)> {
        match self.node()?.kind {
            Kind::Slider(a, b, v) | Kind::Progress(a, b, v) => Ok((a, b, v)),
            _ => Err(invalid()),
        }
    }
}
impl IRawElementProviderSimple_Impl for Child_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider)
    }
    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        Err(Error::empty())
    }
    fn GetPatternProvider(&self, id: UIA_PATTERN_ID) -> Result<IUnknown> {
        let node = self.node()?;
        let kind = node.kind;
        let this: IRawElementProviderSimple = self.to_interface();
        match (id, kind) {
            (UIA_TextPatternId | UIA_TextPattern2Id, _) if node.editor.is_some() => this.cast(),
            (UIA_ItemContainerPatternId, _) if node.collection.is_some() => this.cast(),
            (
                UIA_InvokePatternId,
                Kind::Button | Kind::Link | Kind::ToggleButton(_) | Kind::Menu | Kind::Choice(_),
            ) => this.cast(),
            (UIA_SelectionItemPatternId, k) if k.selected().is_some() => this.cast(),
            (UIA_SelectionPatternId | UIA_SelectionPattern2Id, k) if k.owns_selection() => {
                this.cast()
            }
            (UIA_ScrollItemPatternId, Kind::Container(_)) => Err(Error::empty()),
            (
                UIA_ExpandCollapsePatternId,
                Kind::Expander(_) | Kind::Combo(_) | Kind::TreeItem(_),
            )
            | (UIA_TogglePatternId, Kind::Mixed | Kind::Toggle(_) | Kind::ToggleButton(_))
            | (UIA_RangeValuePatternId, Kind::Slider(..) | Kind::Progress(..))
            | (UIA_ValuePatternId, Kind::Edit(..) | Kind::Search(_) | Kind::Text(_))
            | (UIA_ScrollItemPatternId, _) => this.cast(),
            _ => Err(Error::empty()),
        }
    }
    fn GetPropertyValue(&self, id: UIA_PROPERTY_ID) -> Result<VARIANT> {
        if matches!(id, UIA_PositionInSetPropertyId | UIA_SizeOfSetPropertyId) {
            let data = self.tree.data.lock().unwrap();
            let item = &data.nodes[data.index(self.id).ok_or_else(unavailable)?];
            if let (Some(index), Some(parent)) = (item.item, item.parent)
                && let Some((len, _)) = data.nodes.get(parent).and_then(|n| n.collection)
            {
                return Ok(virtual_item::position(id, index, len));
            }
            return Ok(VARIANT::default());
        }
        let n = self.node()?;
        Ok(match id {
            UIA_IsSelectionPatternAvailablePropertyId
            | UIA_IsSelectionPattern2AvailablePropertyId => n.kind.owns_selection().into(),
            UIA_IsSelectionItemPatternAvailablePropertyId => n.kind.selected().is_some().into(),
            UIA_SelectionItemIsSelectedPropertyId => {
                n.kind.selected().map(VARIANT::from).unwrap_or_default()
            }
            UIA_IsTextPatternAvailablePropertyId | UIA_IsTextPattern2AvailablePropertyId => {
                n.editor.is_some().into()
            }
            UIA_ControlTypePropertyId => match n.kind {
                Kind::Container(Container::Group | Container::Selection) => UIA_GroupControlTypeId,
                Kind::Container(Container::List) => UIA_ListControlTypeId,
                Kind::Container(Container::Tab) => UIA_TabControlTypeId,
                Kind::Container(Container::Tree) => UIA_TreeControlTypeId,
                Kind::TreeItem(_) => UIA_TreeItemControlTypeId,
                Kind::Choice(_) => UIA_RadioButtonControlTypeId,
                Kind::Button | Kind::DisabledButton | Kind::ToggleButton(_) | Kind::Expander(_) => {
                    UIA_ButtonControlTypeId
                }
                Kind::TabItem(_) => UIA_TabItemControlTypeId,
                Kind::Combo(_) => UIA_ComboBoxControlTypeId,
                Kind::ListItem(_) => UIA_ListItemControlTypeId,
                Kind::Label => UIA_TextControlTypeId,
                Kind::Link => UIA_HyperlinkControlTypeId,
                Kind::Progress(..) | Kind::Indeterminate => UIA_ProgressBarControlTypeId,
                Kind::Menu => UIA_MenuItemControlTypeId,
                Kind::Toggle(_) | Kind::Mixed => UIA_CheckBoxControlTypeId,
                Kind::Slider(..) => UIA_SliderControlTypeId,
                Kind::Edit(..) | Kind::Search(_) | Kind::Text(_) => UIA_EditControlTypeId,
            }
            .0
            .into(),
            UIA_NamePropertyId => n.name.as_str().into(),
            UIA_HelpTextPropertyId => n.help.as_str().into(),
            UIA_AutomationIdPropertyId => {
                if let Some(index) = n.item {
                    format!("item/{index}").as_str().into()
                } else {
                    n.key.as_str().into()
                }
            }
            UIA_IsControlElementPropertyId | UIA_IsContentElementPropertyId => true.into(),
            UIA_IsKeyboardFocusablePropertyId => n.focusable.into(),
            UIA_IsEnabledPropertyId => (!matches!(n.kind, Kind::DisabledButton)
                && unsafe { IsWindowEnabled(self.tree.window()).as_bool() })
            .into(),
            UIA_IsOffscreenPropertyId => (self.tree.bounds(Some(n.rect))?.width == 0.).into(),
            UIA_HasKeyboardFocusPropertyId => n.focus.into(),
            _ => VARIANT::default(),
        })
    }
}
impl IRawElementProviderFragment_Impl for Child_Impl {
    fn Navigate(&self, d: NavigateDirection) -> Result<IRawElementProviderFragment> {
        let data = self.tree.data.lock().unwrap();
        let i = data.index(self.id).ok_or_else(unavailable)?;
        let hierarchy = &data.hierarchy;
        let target = match d {
            NavigateDirection_Parent => match hierarchy.parent(i) {
                Some(p) => Some(p),
                None => return Ok(self.tree.root().into()),
            },
            NavigateDirection_FirstChild => hierarchy.first_child(Some(i)),
            NavigateDirection_LastChild => hierarchy.last_child(Some(i)),
            NavigateDirection_NextSibling => hierarchy.next_sibling(i),
            NavigateDirection_PreviousSibling => hierarchy.previous_sibling(i),
            _ => None,
        };
        target
            .map(|j| self.tree.child(data.nodes[j].id).into())
            .ok_or_else(Error::empty)
    }
    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        unsafe {
            let a = SafeArrayCreateVector(VT_I4, 0, 2);
            if a.is_null() {
                return Err(Error::from_hresult(E_OUTOFMEMORY));
            }
            for (i, v) in [UiaAppendRuntimeId as i32, self.id].iter().enumerate() {
                if let Err(err) = SafeArrayPutElement(a, &(i as i32), std::ptr::from_ref(v).cast())
                {
                    let _ = SafeArrayDestroy(a);
                    return Err(err);
                }
            }
            Ok(a)
        }
    }
    fn BoundingRectangle(&self) -> Result<UiaRect> {
        self.tree.bounds(Some(self.node()?.rect))
    }
    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        Ok(std::ptr::null_mut())
    }
    fn SetFocus(&self) -> Result<()> {
        self.queue(Request::Focus)
    }
    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        Ok(self.tree.root().into())
    }
}
