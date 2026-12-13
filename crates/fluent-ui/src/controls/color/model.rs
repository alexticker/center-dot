//! RGB, HSV and hex conversions independent of the renderer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    Red,
    Green,
    Blue,
    Hue,
    Saturation,
    Value,
    Alpha,
}
impl Channel {
    pub const RGB: [Self; 3] = [Self::Red, Self::Green, Self::Blue];
    pub const HSV: [Self; 3] = [Self::Hue, Self::Saturation, Self::Value];
    pub fn max(self) -> i32 {
        match self {
            Self::Hue => 359,
            Self::Saturation | Self::Value => 100,
            _ => 255,
        }
    }
}

/// HSV stored separately so crossing black or gray preserves the selected hue.
#[derive(Debug, Clone, Copy)]
pub struct PickerColor {
    pub(super) hue: f32,
    pub(super) saturation: f32,
    pub(super) value: f32,
    pub(super) alpha: u8,
}
impl PickerColor {
    pub fn from_argb(argb: u32) -> Self {
        let mut color = Self {
            hue: 0.,
            saturation: 0.,
            value: 0.,
            alpha: (argb >> 24) as u8,
        };
        color.assign_rgb(argb);
        color
    }
    fn assign_rgb(&mut self, rgb: u32) {
        let [r, g, b] = [16, 8, 0].map(|shift| ((rgb >> shift) as u8) as f32 / 255.);
        let hi = r.max(g).max(b);
        let d = hi - r.min(g).min(b);
        self.value = hi;
        if hi > 0. {
            self.saturation = d / hi;
        }
        if d > 0. {
            let sector = if hi == r {
                (g - b) / d
            } else if hi == g {
                2. + (b - r) / d
            } else {
                4. + (r - g) / d
            };
            self.hue = (sector * 60.).rem_euclid(360.);
        }
    }
    pub fn argb(self) -> u32 {
        (self.alpha as u32) << 24 | hsv(self.hue, self.saturation, self.value)
    }
    /// Accept RRGGBB or AARRGGBB, optionally prefixed with #. Six digits preserve alpha.
    pub fn parse_hex(&mut self, text: &str) -> bool {
        let text = text.trim();
        let text = text.strip_prefix('#').unwrap_or(text);
        if !matches!(text.len(), 6 | 8) || !text.bytes().all(|v| v.is_ascii_hexdigit()) {
            return false;
        }
        let Ok(n) = u32::from_str_radix(text, 16) else {
            return false;
        };
        if text.len() == 8 {
            self.alpha = (n >> 24) as u8;
        }
        self.assign_rgb(n);
        true
    }
    pub fn channel(self, which: Channel) -> i32 {
        use Channel::*;
        match which {
            Red => (self.argb() >> 16) as u8 as i32,
            Green => (self.argb() >> 8) as u8 as i32,
            Blue => self.argb() as u8 as i32,
            Alpha => self.alpha as i32,
            Hue => self.hue.round() as i32 % 360,
            Saturation => (self.saturation * 100.).round() as i32,
            Value => (self.value * 100.).round() as i32,
        }
    }
    pub fn set_channel(&mut self, which: Channel, value: i32) {
        use Channel::*;
        let v = value.clamp(0, which.max());
        match which {
            Hue => self.hue = v as f32,
            Saturation => self.saturation = v as f32 / 100.,
            Value => self.value = v as f32 / 100.,
            Alpha => self.alpha = v as u8,
            Red | Green | Blue => {
                let shift = if which == Red {
                    16
                } else if which == Green {
                    8
                } else {
                    0
                };
                self.assign_rgb((self.argb() & !(255 << shift)) | ((v as u32) << shift));
            }
        }
    }
    /// Pass the normalized x,y from Pointer::Point for the spectrum.
    pub fn spectrum(&mut self, x: f32, y: f32) {
        self.saturation = x.clamp(0., 1.);
        self.value = 1. - y.clamp(0., 1.);
    }
}
pub(super) fn hsv(h: f32, s: f32, v: f32) -> u32 {
    let c = s * v;
    let x = c * (1. - (h / 60. % 2. - 1.).abs());
    let m = v - c;
    let values = match (h / 60.) as u8 {
        0 => [c, x, 0.],
        1 => [x, c, 0.],
        2 => [0., c, x],
        3 => [0., x, c],
        4 => [x, 0., c],
        _ => [c, 0., x],
    };
    values.into_iter().fold(0, |n, u| {
        (n << 8) | ((u + m) * 255.).round().clamp(0., 255.) as u32
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn channels_roundtrip() {
        for r in (0..256).step_by(7) {
            for g in (0..256).step_by(9) {
                for b in [0, 71, 149, 255] {
                    let n = 0x7f000000 | (r << 16) | (g << 8) | b;
                    assert_eq!(PickerColor::from_argb(n).argb(), n);
                }
            }
        }
    }
    #[test]
    fn hex_and_black_preserve_hue() {
        let mut c = PickerColor::from_argb(0x55112233);
        assert!(c.parse_hex("#00FF00"));
        assert_eq!(c.argb(), 0x5500ff00);
        c.spectrum(1., 1.);
        assert_eq!(c.channel(Channel::Hue), 120);
        c.set_channel(Channel::Value, 110);
        assert_eq!(c.argb(), 0x5500ff00);
        for bad in ["#ABC", "##abcdef", "ZZZZZZ", "+12345"] {
            assert!(!c.parse_hex(bad));
        }
        assert!(c.parse_hex("FFFFFFFF"));
        assert_eq!(c.argb(), 0xffffffff);
    }
}
