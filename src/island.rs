//! Bind only the Windows.UI.Xaml interfaces missing from the windows crate.
//! Vtable prefixes and GUIDs follow the Windows SDK Xaml and Hosting headers.
use std::ffi::c_void;
use windows::{
    Foundation::{IClosable, TypedEventHandler},
    UI::Color,
    Win32::{Foundation::HWND, System::WinRT::*, UI::WindowsAndMessaging::*},
};
use windows_core::{
    BOOL, HRESULT, HSTRING, IInspectable, IInspectable_Vtbl, IUnknown, Interface, Result,
    RuntimeType,
    imp::{ConstBuffer, define_interface},
    interface,
};

pub const CHANGED: u32 = WM_APP + 7;
pub const MIN_CLIENT_HEIGHT: f32 = 492.;
pub const WIDTH: i32 = 312;
pub const HEIGHT: i32 = 364;

type Raw = *mut c_void;
type GetObject = unsafe extern "system" fn(Raw, *mut Raw) -> HRESULT;
type SetObject = unsafe extern "system" fn(Raw, Raw) -> HRESULT;

#[interface("e3dcd8c7-3057-4692-99c3-7b7720afda31")]
unsafe trait Native: IUnknown {
    fn attach(&self, hwnd: HWND) -> HRESULT;
    fn window(&self, hwnd: *mut HWND) -> HRESULT;
    fn translate(&self, msg: *const MSG, handled: *mut BOOL) -> HRESULT;
}

define_interface!(
    Source,
    SourceVtable,
    0xd585bfe1_00ff_51be_ba1d_a1329956ea0a,
    inspectable
);
#[repr(C)]
pub struct SourceVtable {
    base: IInspectable_Vtbl,
    content: GetObject,
    set_content: SetObject,
}
define_interface!(
    Reader,
    ReaderVtable,
    0x9891c6bd_534f_4955_b85a_8a8dc0dca602,
    inspectable
);
#[repr(C)]
pub struct ReaderVtable {
    base: IInspectable_Vtbl,
    load: unsafe extern "system" fn(Raw, Raw, *mut Raw) -> HRESULT,
}

define_interface!(
    Element,
    IInspectable_Vtbl,
    0x676d0be9_b65c_41c6_ba40_58cf87f201c1,
    inspectable
);
define_interface!(
    Picker,
    PickerVtable,
    0x6232e371_5c64_43cb_8b35_7f82dde36740,
    inspectable
);
#[repr(C)]
pub struct PickerVtable {
    base: IInspectable_Vtbl,
    color: unsafe extern "system" fn(Raw, *mut Color) -> HRESULT,
    set_color: unsafe extern "system" fn(Raw, Color) -> HRESULT,
    // IColorPicker has 18 more property pairs from PreviousColor through ColorSpectrumComponents.
    properties: [usize; 36],
    add_changed: unsafe extern "system" fn(Raw, Raw, *mut i64) -> HRESULT,
    remove_changed: unsafe extern "system" fn(Raw, i64) -> HRESULT,
}
define_interface!(
    ChangedArgs,
    IInspectable_Vtbl,
    0x34f7201f_aad0_4c3a_b97b_2abf36455539,
    inspectable
);
impl RuntimeType for Picker {
    const SIGNATURE: ConstBuffer = ConstBuffer::new().push_slice(
        b"rc(Windows.UI.Xaml.Controls.ColorPicker;{6232e371-5c64-43cb-8b35-7f82dde36740})",
    );
}
impl RuntimeType for ChangedArgs {
    const SIGNATURE:ConstBuffer=ConstBuffer::new().push_slice(b"rc(Windows.UI.Xaml.Controls.ColorChangedEventArgs;{34f7201f-aad0-4c3a-b97b-2abf36455539})");
}

pub struct Apartment;
impl Apartment {
    pub fn init() -> Result<Self> {
        unsafe {
            RoInitialize(RO_INIT_SINGLETHREADED)?;
        }
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe {
            RoUninitialize();
        }
    }
}

define_interface!(
    SourceFactory,
    FactoryVtable,
    0x5cd61dc0_2561_56e1_8e75_6e44173805e3,
    inspectable
);
#[repr(C)]
pub struct FactoryVtable {
    base: IInspectable_Vtbl,
    create: unsafe extern "system" fn(Raw, Raw, *mut Option<IInspectable>, *mut Raw) -> HRESULT,
}

// Retain one source on the UI thread. Tearing down the last source between
// openings races the asynchronous XAML dispatcher shutdown.
pub struct Host {
    close: IClosable,
    source: Source,
    native: Native,
    child: HWND,
    parent: HWND,
    control: Option<(bool, bool, Picker)>,
}
impl Drop for Host {
    fn drop(&mut self) {
        let _ = self.close.Close();
    }
}

pub struct Island {
    parent: HWND,
    picker: Picker,
    token: i64,
    native: Native,
    child: HWND,
}

impl Host {
    pub fn new(parent: HWND) -> Result<Self> {
        unsafe {
            // Creating the source before any UIElement initializes XAML on this STA.
            let factory: SourceFactory = RoGetActivationFactory(&HSTRING::from(
                "Windows.UI.Xaml.Hosting.DesktopWindowXamlSource",
            ))?;
            let mut inner = None;
            let mut result = std::ptr::null_mut();
            (factory.vtable().create)(
                factory.as_raw(),
                std::ptr::null_mut(),
                &mut inner,
                &mut result,
            )
            .ok()?;
            let source: Source = windows_core::imp::from_abi(result)?;
            let close = source.cast()?;
            let native: Native = source.cast()?;
            native.attach(parent).ok()?;
            let mut child = HWND::default();
            native.window(&mut child).ok()?;
            Ok(Self {
                source,
                native,
                child,
                parent,
                control: None,
                close,
            })
        }
    }
    fn control(&mut self, dark: bool, english: bool) -> Result<Picker> {
        if let Some((d, e, picker)) = &self.control
            && (*d, *e) == (dark, english)
        {
            return Ok(picker.clone());
        }
        unsafe {
            let source = &self.source;
            let reader: Reader =
                RoGetActivationFactory(&HSTRING::from("Windows.UI.Xaml.Markup.XamlReader"))?;
            let theme = if dark { "Dark" } else { "Light" };
            let lang = if english { "en-US" } else { "zh-CN" };
            let bg = if dark { "#2B2B2B" } else { "#FAFAFA" };
            let xaml = HSTRING::from(format!(
                r#"<ColorPicker xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" RequestedTheme="{theme}" Language="{lang}" Background="{bg}" IsColorChannelTextInputVisible="False" IsMoreButtonVisible="False" IsAlphaEnabled="False" VerticalAlignment="Stretch"/>"#
            ));
            let mut raw = std::ptr::null_mut();
            (reader.vtable().load)(reader.as_raw(), std::mem::transmute_copy(&xaml), &mut raw)
                .ok()?;
            let control: IInspectable = windows_core::imp::from_abi(raw)?;
            let picker: Picker = control.cast()?;
            let content: Element = control.cast()?;
            (source.vtable().set_content)(source.as_raw(), content.as_raw()).ok()?;
            self.control = Some((dark, english, picker.clone()));
            Ok(picker)
        }
    }
    pub fn open(&mut self, dpi: u32, dark: bool, english: bool, initial: u32) -> Result<Island> {
        let picker = self.control(dark, english)?;
        unsafe {
            let [_, r, g, b] = initial.to_be_bytes();
            (picker.vtable().set_color)(
                picker.as_raw(),
                Color {
                    A: 255,
                    R: r,
                    G: g,
                    B: b,
                },
            )
            .ok()?;
            let handle = self.parent.0 as usize;
            let changed = TypedEventHandler::<Picker, ChangedArgs>::new(move |_, _| {
                crate::notify(HWND(handle as _), CHANGED, 0);
                Ok(())
            });
            let mut token = 0;
            (picker.vtable().add_changed)(picker.as_raw(), changed.as_raw(), &mut token).ok()?;
            let island = Island {
                parent: self.parent,
                picker,
                token,
                native: self.native.clone(),
                child: self.child,
            };
            island.position(dpi)?;
            Ok(island)
        }
    }
}
impl Island {
    pub fn position(&self, dpi: u32) -> Result<()> {
        let client = crate::client(self.parent);
        let px = |v: i32| (v * dpi as i32 + 48) / 96;
        unsafe {
            SetWindowPos(
                self.child,
                Some(HWND_TOP),
                (client.right - px(WIDTH)) / 2,
                (client.bottom - px(HEIGHT)) / 2 - px(4),
                px(WIDTH),
                px(HEIGHT),
                SWP_SHOWWINDOW | SWP_NOACTIVATE,
            )
        }
    }
    pub fn read(&self) -> Result<u32> {
        let mut c = Color::default();
        unsafe {
            (self.picker.vtable().color)(self.picker.as_raw(), &mut c).ok()?;
        }
        Ok(u32::from_be_bytes([0, c.R, c.G, c.B]))
    }
    pub fn translator(&self) -> impl FnOnce(&MSG) -> bool + use<> {
        let native = self.native.clone();
        move |msg| {
            let mut result = BOOL(0);
            unsafe { native.translate(msg, &mut result).is_ok() && result.as_bool() }
        }
    }
}
impl Drop for Island {
    fn drop(&mut self) {
        unsafe {
            let _ = (self.picker.vtable().remove_changed)(self.picker.as_raw(), self.token);
            let _ = ShowWindow(self.child, SW_HIDE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires an interactive Windows desktop with XAML Islands"]
    fn native_picker() -> Result<()> {
        let _apartment = Apartment::init()?;
        unsafe {
            let parent = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                windows_core::w!("STATIC"),
                windows_core::w!(""),
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                900,
                700,
                None,
                None,
                None,
                None,
            )?;
            let mut host = Host::new(parent)?;
            for dark in [false, false, true, true, false] {
                let island = host.open(96, dark, false, 0x38ff64)?;
                assert_eq!(island.read()?, 0x38ff64);
                let p = &island.picker;
                (p.vtable().set_color)(
                    p.as_raw(),
                    Color {
                        A: 255,
                        R: 0x10,
                        G: 0x20,
                        B: 0x30,
                    },
                )
                .ok()?;
                assert_eq!(island.read()?, 0x102030);
                let mut message = MSG::default();
                assert!(
                    PeekMessageW(&mut message, Some(parent), CHANGED, CHANGED, PM_REMOVE).as_bool()
                );
                drop(island);
                // Process pending layout and UI events between openings.
                while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&message);
                }
            }
            drop(host);
            DestroyWindow(parent)?;
        }
        Ok(())
    }
}
