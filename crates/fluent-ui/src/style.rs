//! Window and subtree resources. Scale text before looking up DirectWrite
//! layouts so measurement and rasterization share the same cache key.
use crate::{Element, Ui, theme::ThemePalette};
use std::cell::Cell;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F as Color;

thread_local! {
    static SCALE: Cell<f32> = const { Cell::new(1.) };
}
pub fn text_scale() -> f32 {
    SCALE.get()
}
pub fn text_size(size: f32) -> f32 {
    size * text_scale()
}
pub fn control_height() -> f32 {
    32. + (text_size(20.) - 20.).max(0.).ceil()
}
pub(crate) fn toggle_label_width() -> f32 {
    text_size(30.).max(30.).ceil()
}
pub(crate) fn toggle_width() -> f32 {
    crate::tokens::TOGGLE_WIDTH + crate::tokens::TOGGLE_LABEL_GAP + toggle_label_width()
}

/// Nested window callbacks restore the caller's typography even on unwind.
pub fn with_text_scale<R>(scale: f32, f: impl FnOnce() -> R) -> R {
    struct Restore(f32);
    impl Drop for Restore {
        fn drop(&mut self) {
            SCALE.set(self.0);
        }
    }
    let _guard = Restore(SCALE.replace(if scale.is_finite() {
        scale.clamp(0.5, 4.)
    } else {
        1.
    }));
    f()
}

/// Unspecified values inherit from the closest ancestor. User high contrast
/// color pairs always take precedence over decorative overrides.
#[derive(Debug, Default, Clone, Copy)]
pub struct Resources {
    pub accent: Option<Color>,
    pub foreground: Option<Color>,
    pub card: Option<Color>,
    pub text_scale: Option<f32>,
    pub padding: Option<[f32; 4]>,
    pub states: ControlColors,
}

/// Optional overrides for the corresponding WinUI control resources.
/// A nearer declaration only overrides explicitly supplied states.
#[derive(Debug, Default, Clone, Copy)]
pub struct ControlColors {
    pub normal: Option<Color>,
    pub hovered: Option<Color>,
    pub pressed: Option<Color>,
    pub disabled: Option<Color>,
    pub selected: Option<Color>,
    pub focus: Option<Color>,
}

impl Resources {
    pub fn resolve(self, mut parent: ThemePalette) -> ThemePalette {
        if let Some(scale) = self.text_scale.filter(|s| s.is_finite()) {
            parent.text_scale = scale.clamp(0.5, 4.);
        }
        if !parent.high_contrast {
            if let Some(accent) = self.accent {
                let colors = ThemePalette::standard(parent.is_dark, accent);
                parent.accent = colors.accent;
                parent.accent_hover = colors.accent_hover;
                parent.accent_pressed = colors.accent_pressed;
                parent.accent_text = colors.accent_text;
                parent.accent_text_pressed = colors.accent_text_pressed;
            }
            if let Some(color) = self.foreground {
                parent.text_primary = color;
            }
            if let Some(color) = self.card {
                parent.card_bg = color;
            }
            let states = self.states;
            parent.control_fill = states.normal.unwrap_or(parent.control_fill);
            parent.control_hover = states.hovered.unwrap_or(parent.control_hover);
            parent.control_pressed = states.pressed.unwrap_or(parent.control_pressed);
            parent.control_disabled = states.disabled.unwrap_or(parent.control_disabled);
            parent.nav_selected_bg = states.selected.unwrap_or(parent.nav_selected_bg);
            parent.focus_outer = states.focus.unwrap_or(parent.focus_outer);
        }
        parent
    }
}

impl<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a> Element<'a, A, P> {
    /// Scope a partial resource dictionary to this subtree only.
    pub fn style(self, resources: Resources) -> Self {
        let body = if let Some(padding) = resources.padding {
            self.inset(padding)
        } else {
            self
        };
        Self::with_content(
            body,
            move |child, limits| {
                let scale = resources
                    .text_scale
                    .filter(|v| v.is_finite())
                    .unwrap_or_else(text_scale);
                with_text_scale(scale, || child.measure(limits))
            },
            move |child, ui, area| {
                let pal = resources.resolve(*ui.pal);
                let mut local = Ui {
                    pal: &pal,
                    input: ui.input,
                    ..*ui
                };
                with_text_scale(pal.text_scale, || child.present(&mut local, area));
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn typography_wraps_locally_and_restores_the_parent() {
        let button = || Element::<u8>::button("字体", 1, false);
        assert_eq!(button().height_for(300.), 32.);
        let scaled = button().style(Resources {
            text_scale: Some(2.),
            padding: Some([4.; 4]),
            ..Default::default()
        });
        assert_eq!(scaled.height_for(300.), 60.);
        assert_eq!(button().height_for(300.), 32.);
        let mut pal = ThemePalette::standard(false, crate::rgb(0x886655));
        pal.high_contrast = true;
        let local = Resources {
            foreground: Some(crate::rgb(0x123456)),
            ..Default::default()
        };
        assert_eq!(local.resolve(pal).text_primary, pal.text_primary);
    }

    #[test]
    fn local_states_inherit_unset_colors_and_respect_system_contrast() {
        let base = ThemePalette::standard(false, crate::rgb(0x4466aa));
        let hovered = crate::rgb(0x225588);
        let focus = crate::rgb(0x884466);
        let window = Resources {
            states: ControlColors {
                hovered: Some(hovered),
                ..Default::default()
            },
            ..Default::default()
        }
        .resolve(base);
        let child = Resources {
            states: ControlColors {
                focus: Some(focus),
                ..Default::default()
            },
            ..Default::default()
        };
        let normal = child.resolve(window);
        assert_eq!((normal.control_hover, normal.focus_outer), (hovered, focus));
        assert_eq!(normal.control_fill, base.control_fill);
        let contrast = child.resolve(ThemePalette {
            high_contrast: true,
            ..base
        });
        assert_eq!(contrast.focus_outer, base.focus_outer);
        with_text_scale(1.5, || {
            let scoped = Element::<u8>::button("OK", 1, true).style(Resources {
                text_scale: Some(f32::NAN),
                ..Default::default()
            });
            assert_eq!(scoped.height_for(200.), 42.);
        });
        assert_eq!(text_scale(), 1.);
    }
}
