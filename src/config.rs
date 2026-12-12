use serde::{Deserialize, Serialize};
use std::{fs, io, path::PathBuf};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shape {
    Dot,
    Ring,
    Cross,
    Bullseye,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Cross {
    pub arm: i32,
    pub thickness: i32,
    /// Total distance between opposite inner edges, before outlining.
    pub gap: i32,
    pub tee: bool,
    pub dot: bool,
    pub diameter: i32,
    /// None follows the main color.
    pub dot_color: Option<u32>,
}

impl Default for Cross {
    fn default() -> Self {
        Self {
            arm: 6,
            thickness: 2,
            gap: 6,
            tee: false,
            dot: false,
            diameter: 2,
            dot_color: None,
        }
    }
}

fn missing_cross() -> Cross {
    Cross {
        arm: 0,
        ..Default::default()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Style {
    #[serde(default = "missing_cross")]
    pub cross: Cross,
    pub outline_enabled: bool,
    pub shape: Shape,
    pub color: u32,
    pub outline_color: u32,
    pub size: i32,
    pub opacity: i32,
    pub outline: i32,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            shape: Shape::Dot,
            cross: Cross::default(),
            outline_enabled: true,
            color: 0x38ff64,
            outline_color: 0,
            size: 4,
            opacity: 100,
            outline: 1,
        }
    }
}

impl Style {
    pub fn border(&self) -> i32 {
        if self.outline_enabled {
            self.outline
        } else {
            0
        }
    }

    fn normalize(&mut self) {
        self.size = self.size.clamp(1, 20);
        self.opacity = self.opacity.clamp(10, 100);
        if self.outline <= 0 {
            self.outline_enabled = false;
        }
        self.outline = self.outline.clamp(1, 3);
        let cross = &mut self.cross;
        if cross.arm == 0 {
            *cross = Cross::default();
            if self.shape == Shape::Cross {
                // Earlier builds stored one tip-to-tip size for a solid plus.
                cross.arm = (self.size + 1) / 2;
                cross.thickness = (self.size as f32 * 0.15).round().clamp(1., 2.) as i32;
                cross.gap = 0;
            }
        }
        cross.arm = cross.arm.clamp(1, 24);
        cross.thickness = cross.thickness.clamp(1, 8);
        cross.gap = cross.gap.clamp(0, 32);
        cross.diameter = cross.diameter.clamp(1, 12);
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Preset {
    pub name: String,
    pub style: Style,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shortcut {
    pub mods: u32,
    pub key: u32,
}
impl Default for Shortcut {
    fn default() -> Self {
        Self { mods: 3, key: 0x77 }
    }
}
impl Shortcut {
    pub fn valid(self) -> bool {
        self.mods <= 7
            && (matches!(self.key, 0x70..=0x7a)
                || (self.mods & 3 != 0 && matches!(self.key,48..=57|65..=90)))
    }
    pub fn label(self) -> String {
        let mut parts = vec![];
        for (flag, name) in [(2, "Ctrl"), (1, "Alt"), (4, "Shift")] {
            if self.mods & flag != 0 {
                parts.push(name.to_string());
            }
        }
        parts.push(if self.key >= 0x70 {
            format!("F{}", self.key - 0x6f)
        } else {
            (self.key as u8 as char).to_string()
        });
        parts.join(" + ")
    }
}

pub const COLORS: [u32; 7] = [
    0x38ff64, 0x00e5ff, 0xff4555, 0xffcf30, 0xf562fa, 0xffffff, 0x101010,
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub style: Style,
    pub presets: Vec<Preset>,
    pub custom_colors: [u32; 16],
    pub monitor: String,
    pub x: i32,
    pub y: i32,
    pub theme: ThemeMode,
    pub show_at_launch: bool,
    pub auto_check_updates: bool,
    pub shortcut: Option<Shortcut>,
    pub english: bool,
}

impl Default for Config {
    fn default() -> Self {
        let mut custom_colors = [0xffffff; 16];
        custom_colors[..COLORS.len()].copy_from_slice(&COLORS);
        Self {
            style: Style::default(),
            presets: Vec::new(),
            custom_colors,
            monitor: String::new(),
            x: 0,
            y: 0,
            theme: ThemeMode::System,
            show_at_launch: true,
            auto_check_updates: true,
            shortcut: Some(Shortcut::default()),
            english: false,
        }
    }
}

pub const MAX_OFFSET: i32 = 9999;

impl Config {
    pub fn path() -> PathBuf {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("CenterDot")
            .join("config.json")
    }
    pub fn load() -> Self {
        fs::read(Self::path())
            .ok()
            .and_then(|buf| serde_json::from_slice(&buf).ok())
            .map(Self::normalized)
            .unwrap_or_default()
    }
    fn normalized(mut self) -> Self {
        self.style.normalize();
        for preset in &mut self.presets {
            preset.style.normalize();
        }
        self.x = self.x.clamp(-MAX_OFFSET, MAX_OFFSET);
        self.y = self.y.clamp(-MAX_OFFSET, MAX_OFFSET);
        self.shortcut = self.shortcut.filter(|s| s.valid());
        self
    }
    pub fn save_preset(&mut self, index: Option<usize>, name: &str) -> bool {
        let name = name.trim();
        if name.is_empty()
            || self
                .presets
                .iter()
                .enumerate()
                .any(|(i, p)| Some(i) != index && p.name.eq_ignore_ascii_case(name))
        {
            return false;
        }
        if let Some(index) = index {
            let Some(p) = self.presets.get_mut(index) else {
                return false;
            };
            p.name = name.to_owned();
        } else {
            self.presets.insert(
                0,
                Preset {
                    name: name.to_owned(),
                    style: self.style.clone(),
                },
            );
        }
        true
    }

    pub fn save(&self) -> io::Result<()> {
        let path = Self::path();
        fs::create_dir_all(path.parent().unwrap())?;
        let tmp = path.with_extension("tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        fs::rename(tmp, path)
    }
    pub fn tr<'a>(&self, zh: &'a str, en: &'a str) -> &'a str {
        if self.english { en } else { zh }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn first_launch_and_style_reset_use_the_same_green_dot() {
        let style = Config::default().style;
        assert_eq!(style, Style::default());
        assert_eq!(style.shape, Shape::Dot);
        assert_eq!((style.size, style.color, style.opacity), (4, 0x38ff64, 100));
        assert_eq!((style.border(), style.outline_color), (1, 0));
        let empty: Config = serde_json::from_str("{}").unwrap();
        assert_eq!(empty.normalized().style, style);
    }

    #[test]
    fn migrate_solid_cross_and_disabled_outline() {
        let cfg: Config =
            serde_json::from_str(r#"{"style":{"shape":"Cross","size":12,"outline":0}}"#).unwrap();
        let cfg = cfg.normalized();
        assert_eq!(cfg.style.cross.arm, 6);
        assert_eq!(cfg.style.cross.gap, 0);
        assert_eq!(cfg.style.border(), 0);
        assert!(!cfg.style.cross.dot);
    }

    #[test]
    fn presets_are_independent_snapshots() {
        let mut cfg = Config::default();
        cfg.style.shape = Shape::Cross;
        cfg.style.cross.dot_color = Some(0xff2356);
        let style = cfg.style.clone();
        assert!(cfg.save_preset(None, " 备用 "));
        cfg.style.cross.gap = 20;
        assert!(!cfg.save_preset(None, "备用"));
        assert!(!cfg.save_preset(None, " "));
        assert!(cfg.save_preset(Some(0), "测试"));
        let copy: Config = serde_json::from_slice(&serde_json::to_vec(&cfg).unwrap()).unwrap();
        let copy = copy.normalized();
        assert_eq!(copy.presets[0].style, style);
        assert_eq!(copy.presets[0].name, "测试");
        assert_eq!(copy.style.cross.gap, 20);
    }

    #[test]
    fn large_offsets_survive_reload() {
        let c = Config {
            x: -9999,
            y: 4800,
            ..Default::default()
        };
        let loaded: Config = serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();
        assert_eq!(loaded.normalized(), c);
        let limited = Config {
            x: i32::MIN,
            y: i32::MAX,
            ..c
        }
        .normalized();
        assert_eq!((limited.x, limited.y), (-9999, 9999));
    }
    #[test]
    fn older_settings_start_with_the_default_palette() {
        let cfg: Config = serde_json::from_str(r#"{"style":{"color":123}}"#).unwrap();
        assert_eq!(cfg.style.color, 123);
        assert_eq!(&cfg.custom_colors[..COLORS.len()], &COLORS);
        assert_eq!(cfg.custom_colors[15], 0xffffff);
    }
    #[test]
    fn settings_roundtrip() {
        let mut cfg = Config::default();
        cfg.style.shape = Shape::Cross;
        cfg.custom_colors[12] = 0x4596aa;
        cfg.x = -7;
        assert_eq!(
            cfg,
            serde_json::from_slice::<Config>(&serde_json::to_vec(&cfg).unwrap()).unwrap()
        );
        cfg.style.size = 900;
        cfg.style.opacity = -1;
        let cfg = cfg.normalized();
        assert_eq!((cfg.style.size, cfg.style.opacity), (20, 10));
    }
    #[test]
    fn shortcut_limits() {
        assert_eq!(Shortcut::default().label(), "Ctrl + Alt + F8");
        assert!(!Shortcut { mods: 0, key: 65 }.valid());
        assert!(Shortcut { mods: 0, key: 0x77 }.valid());
    }
}
