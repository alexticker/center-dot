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

/// Optional overrides for the supported interaction states.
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
                parent.accent = accent;
                parent.accent_hover = Color {
                    a: parent.accent_hover.a,
                    ..accent
                };
                parent.accent_pressed = Color {
                    a: parent.accent_pressed.a,
                    ..accent
                };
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
            parent.selected_bg = states.selected.unwrap_or(parent.selected_bg);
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
                let first = ui.input.cursor();
                let mut local = Ui {
                    pal: &pal,
                    input: ui.input,
                    ..*ui
                };
                with_text_scale(pal.text_scale, || child.present(&mut local, area));
                if !pal.high_contrast && resources.states.focus.is_some() {
                    ui.input.record_focus_color(first, pal.focus_outer);
                }
            },
        )
    }
}
