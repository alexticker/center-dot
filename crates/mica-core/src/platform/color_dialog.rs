//! Win32 system color chooser and COLORREF conversion.
use windows::Win32::{
    Foundation::{COLORREF, HWND},
    UI::Controls::Dialogs::{CC_FULLOPEN, CC_RGBINIT, CHOOSECOLORW, ChooseColorW},
};

// The controls use 0xRRGGBB. Win32 COLORREF stores 0xBBGGRR.
fn swap_red_blue(rgb: u32) -> u32 {
    (rgb & 0xff) << 16 | (rgb & 0xff00) | (rgb >> 16) & 0xff
}

pub fn choose(owner: HWND, current: u32, palette: [u32; 16]) -> Option<(u32, [u32; 16])> {
    let mut custom = palette.map(|color| COLORREF(swap_red_blue(color)));
    let mut dialog = CHOOSECOLORW {
        lStructSize: size_of::<CHOOSECOLORW>() as u32,
        hwndOwner: owner,
        Flags: CC_FULLOPEN | CC_RGBINIT,
        rgbResult: COLORREF(swap_red_blue(current)),
        lpCustColors: custom.as_mut_ptr(),
        ..Default::default()
    };
    unsafe { ChooseColorW(&mut dialog) }.as_bool().then(|| {
        (
            swap_red_blue(dialog.rgbResult.0),
            custom.map(|c| swap_red_blue(c.0)),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn win32_colorref_roundtrip() {
        assert_eq!(swap_red_blue(0x123456), 0x563412);
        for color in [0, 0xff0000, 0xff00, 0xff, 0x38ff64, 0xffffff] {
            assert_eq!(swap_red_blue(swap_red_blue(color)), color);
        }
    }
}
