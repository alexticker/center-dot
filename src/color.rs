use crate::{config::Style, edit::Edit, mark::Bitmap};

pub struct Picker {
    pub outline: bool,
    pub original: u32,
    pub island: Option<crate::island::Island>,
    pub hex: Edit,
    pub hue: f32,
    pub saturation: f32,
    pub value: f32,
}

impl Picker {
    pub fn new(style: &Style, outline: bool) -> Self {
        let original = if outline {
            style.outline_color
        } else {
            style.color
        };
        let (hue, saturation, value) = hsv(original);
        Self {
            outline,
            original,
            island: None,
            hex: Edit::new(format!("{original:06X}")),
            hue,
            saturation,
            value,
        }
    }

    pub fn sync_native(&mut self) {
        if let Some(island) = &self.island
            && let Ok(color) = island.read()
        {
            (self.hue, self.saturation, self.value) = hsv(color);
            self.hex = Edit::new(format!("{color:06X}"));
        }
    }
    pub fn valid(&self) -> bool {
        self.hex.text.len() == 6
    }
    pub fn read_hex(&mut self) {
        if self.valid()
            && let Ok(c) = u32::from_str_radix(&self.hex.text, 16)
        {
            (self.hue, self.saturation, self.value) = hsv(c);
        }
    }
    pub fn insert(&mut self, text: &str) {
        self.hex.insert(
            &text.strip_prefix('#').unwrap_or(text).to_ascii_uppercase(),
            |s| s.len() <= 6 && s.bytes().all(|b| b.is_ascii_hexdigit()),
        );
        self.read_hex();
    }
    pub fn select(&mut self, hue: f32, sat: f32, value: f32) {
        self.hue = hue.clamp(0., 1.);
        self.saturation = sat.clamp(0., 1.);
        self.value = value.clamp(0., 1.);
        self.hex = Edit::new(format!("{:06X}", self.color()));
    }
    pub fn color(&self) -> u32 {
        rgb(self.hue, self.saturation, self.value)
    }
    pub fn apply(&self, style: &mut Style) {
        if self.outline {
            style.outline_color = self.color()
        } else {
            style.color = self.color()
        }
    }
}

fn hsv(color: u32) -> (f32, f32, f32) {
    let [_, r, g, b] = color.to_be_bytes().map(|n| n as f32 / 255.);
    let v = r.max(g).max(b);
    let d = v - r.min(g).min(b);
    if d == 0. {
        return (0., 0., v);
    }
    let h = if r == v {
        ((g - b) / d).rem_euclid(6.)
    } else if g == v {
        (b - r) / d + 2.
    } else {
        (r - g) / d + 4.
    };
    (h / 6., d / v, v)
}

fn rgb(h: f32, s: f32, v: f32) -> u32 {
    let component = |n: f32| {
        let k = (n + h * 6.) % 6.;
        (255. * v * (1. - s * k.min(4. - k).clamp(0., 1.))).round() as u8
    };
    u32::from_be_bytes([0, component(5.), component(3.), component(1.)])
}

pub fn gradient(hue: Option<f32>) -> Bitmap {
    // A bilinear filter reconstructs the saturation / value plane between samples.
    let (width, height) = if hue.is_some() { (161, 91) } else { (361, 1) };
    let mut pixels = Vec::with_capacity((width * height) as usize);
    for y in 0..height {
        for x in 0..width {
            let t = x as f32 / (width - 1) as f32;
            let c = match hue {
                Some(h) => rgb(h, t, 1. - y as f32 / (height - 1) as f32),
                None => rgb(t, 1., 1.),
            };
            pixels.push(0xff000000 | c);
        }
    }
    Bitmap {
        width,
        height,
        pixels,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip_rgb() {
        for c in (0..=0xffffff)
            .step_by(97)
            .chain([0, 0xffffff, 0xff0000, 0x00ff00, 0xff, 0x808080])
        {
            let (h, s, v) = hsv(c);
            assert_eq!(rgb(h, s, v), c);
        }
    }
    #[test]
    fn outline_edit_is_staged_and_validated() {
        let mut style = Style::default();
        let old = style.clone();
        let mut p = Picker::new(&style, true);
        p.insert("gg");
        assert_eq!(p.color(), old.outline_color);
        p.insert("00");
        assert!(!p.valid());
        p.hex.selected = true;
        p.insert("#0afF15");
        assert!(p.valid());
        assert_eq!(style, old);
        p.apply(&mut style);
        assert_eq!(style.color, old.color);
        assert_eq!(style.outline_color, 0x0aff15);
    }
}
