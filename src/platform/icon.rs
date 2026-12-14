use windows::Win32::{
    System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::{HICON, IMAGE_ICON, LR_DEFAULTCOLOR, LoadImageW},
};
use windows_core::{PCWSTR, Result};

// Resource IDs 1/2 contain a dot, 3/4 are hollow. Return a caller-owned icon.
pub fn load(px: i32, light: bool, active: bool) -> Result<HICON> {
    let id = 1 + usize::from(!light) + 2 * usize::from(!active);
    let name = PCWSTR(std::ptr::without_provenance(id));
    unsafe {
        let module = GetModuleHandleW(None)?;
        let image = LoadImageW(
            Some(module.into()),
            name,
            IMAGE_ICON,
            px,
            px,
            LR_DEFAULTCOLOR,
        )?;
        Ok(HICON(image.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::{Graphics::Gdi::*, UI::WindowsAndMessaging::*};

    #[test]
    fn resources_load_at_requested_dpi_and_theme() {
        for n in [16, 20, 24, 32, 36, 48, 54, 72] {
            for light in [false, true] {
                for active in [false, true] {
                    let icon = load(n, light, active).unwrap();
                    let mut info = ICONINFO::default();
                    let mut bitmap = BITMAP::default();
                    unsafe {
                        GetIconInfo(icon, &mut info).unwrap();
                        GetObjectW(
                            info.hbmColor.into(),
                            size_of::<BITMAP>() as i32,
                            Some((&mut bitmap as *mut BITMAP).cast()),
                        );
                        assert_eq!((bitmap.bmWidth, bitmap.bmHeight), (n, n));
                        let _ = DeleteObject(info.hbmColor.into());
                        let _ = DeleteObject(info.hbmMask.into());
                        DestroyIcon(icon).unwrap();
                    }
                }
            }
        }
    }
}
