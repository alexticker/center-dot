//! User settings, defaults and validation.
mod store;

use crate::i18n::Locale;
use serde::{Deserialize, Serialize};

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
        self.size = self.size.clamp(1, 48);
        self.opacity = self.opacity.clamp(10, 100);
        if self.outline <= 0 {
            self.outline_enabled = false;
        }
        self.outline = self.outline.clamp(1, 10);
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
        cross.arm = cross.arm.clamp(1, 48);
        cross.thickness = cross.thickness.clamp(1, 10);
        cross.gap = cross.gap.clamp(0, 48);
        cross.diameter = cross.diameter.clamp(1, 16);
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

    /// Formats as an NSH `register_global_shortcut` keystroke (e.g. `"ctrl+alt+f8"`).
    pub fn nsh_keystroke(self) -> String {
        let mut parts = vec![];
        if self.mods & 2 != 0 {
            parts.push("ctrl".to_owned());
        }
        if self.mods & 1 != 0 {
            parts.push("alt".to_owned());
        }
        if self.mods & 4 != 0 {
            parts.push("shift".to_owned());
        }
        parts.push(if self.key >= 0x70 {
            format!("f{}", self.key - 0x6f)
        } else {
            (self.key as u8 as char).to_ascii_lowercase().to_string()
        });
        parts.join("+")
    }

    /// Parses a DOM-style NSH `KeyEvent` (`key`, `code`, modifiers) into a validated `Shortcut`.
    pub fn from_nsh_key(key: &str, code: &str, ctrl: bool, alt: bool, shift: bool) -> Option<Self> {
        let mods = (alt as u32) | ((ctrl as u32) << 1) | ((shift as u32) << 2);
        let vk = if let Some(n) = key
            .strip_prefix('F')
            .or_else(|| key.strip_prefix('f'))
            .and_then(|s| s.parse::<u32>().ok())
            .filter(|n| (1..=11).contains(n))
        {
            0x6f + n
        } else if let Some(ch) = code
            .strip_prefix("Key")
            .and_then(|s| s.bytes().next())
            .filter(|b| b.is_ascii_uppercase())
        {
            ch as u32
        } else if let Some(ch) = code
            .strip_prefix("Digit")
            .and_then(|s| s.bytes().next())
            .filter(|b| b.is_ascii_digit())
        {
            ch as u32
        } else if key.len() == 1 {
            let b = key.as_bytes()[0].to_ascii_uppercase();
            if b.is_ascii_alphanumeric() {
                b as u32
            } else {
                return None;
            }
        } else {
            return None;
        };
        let sc = Self { mods, key: vk };
        sc.valid().then_some(sc)
    }
}

pub const COLORS: [u32; 7] = [
    0x38ff64, 0x00e5ff, 0xff4555, 0xffcf30, 0xf562fa, 0xffffff, 0x101010,
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "ConfigRaw")]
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
    pub locale: Locale,
}

#[derive(Deserialize)]
#[serde(default)]
struct ConfigRaw {
    style: Style,
    presets: Vec<Preset>,
    custom_colors: [u32; 16],
    monitor: String,
    x: i32,
    y: i32,
    theme: ThemeMode,
    show_at_launch: bool,
    auto_check_updates: bool,
    shortcut: Option<Shortcut>,
    locale: Option<Locale>,
    english: Option<bool>,
}

impl Default for ConfigRaw {
    fn default() -> Self {
        let base = Config::default();
        Self {
            style: base.style,
            presets: base.presets,
            custom_colors: base.custom_colors,
            monitor: base.monitor,
            x: base.x,
            y: base.y,
            theme: base.theme,
            show_at_launch: base.show_at_launch,
            auto_check_updates: base.auto_check_updates,
            shortcut: base.shortcut,
            locale: None,
            english: None,
        }
    }
}

impl From<ConfigRaw> for Config {
    fn from(raw: ConfigRaw) -> Self {
        let locale = raw.locale.unwrap_or_else(|| {
            if raw.english == Some(true) {
                Locale::EnUs
            } else {
                Locale::default()
            }
        });
        Self {
            style: raw.style,
            presets: raw.presets,
            custom_colors: raw.custom_colors,
            monitor: raw.monitor,
            x: raw.x,
            y: raw.y,
            theme: raw.theme,
            show_at_launch: raw.show_at_launch,
            auto_check_updates: raw.auto_check_updates,
            shortcut: raw.shortcut,
            locale,
        }
    }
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
            locale: Locale::default(),
        }
    }
}

pub const MAX_OFFSET: i32 = 9999;

impl Config {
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
        assert_eq!((cfg.style.size, cfg.style.opacity), (48, 10));
    }
    #[test]
    fn shortcut_limits() {
        assert_eq!(Shortcut::default().label(), "Ctrl + Alt + F8");
        assert!(!Shortcut { mods: 0, key: 65 }.valid());
        assert!(Shortcut { mods: 0, key: 0x77 }.valid());
    }

    #[test]
    fn legacy_english_config_migrates_to_locale() {
        let legacy: Config = serde_json::from_str(r#"{"english": true}"#).unwrap();
        let migrated = legacy.normalized();
        assert_eq!(migrated.locale, Locale::EnUs);
        let serialized = serde_json::to_string(&migrated).unwrap();
        assert!(serialized.contains(r#""locale":"en-US""#));
        assert!(!serialized.contains(r#""english""#));
    }
}
