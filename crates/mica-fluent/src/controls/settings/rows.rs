//! Fixed-pitch compact rows and groups. Use SettingsCard for adaptive content.
use super::SettingsControls;
use crate::{ToggleLabels, WidgetContext, draw::*, settings::ToggleCard};

pub const ROW: f32 = 56.;
pub const DETAIL: f32 = 46.;
#[derive(Clone, Copy)]
pub struct SettingsGroup {
    pub top: f32,
    pub children: usize,
    pub pitch: f32,
}

impl SettingsGroup {
    pub fn bottom(self) -> f32 {
        self.top + ROW + self.children as f32 * self.pitch
    }

    // Existing controls use the top of a 56 DIP row as their vertical origin.
    pub fn row(self, index: usize) -> f32 {
        debug_assert!(index <= self.children);
        if index == 0 {
            self.top
        } else {
            self.top + (ROW + self.pitch) / 2. + (index - 1) as f32 * self.pitch
        }
    }
}

pub(crate) trait RowsControls<A, P>: Sized {
    fn group(&self, group: SettingsGroup);
    fn row_label(&self, y: f32, icon: &str, name: &str);
    fn toggle_row(&mut self, y: f32, row: ToggleCard<'_, A>, labels: ToggleLabels<'_>);
}
impl<A: Copy + PartialEq, P: Copy + PartialEq> RowsControls<A, P> for WidgetContext<'_, A, P> {
    fn group(&self, group: SettingsGroup) {
        let height = group.bottom() - group.top;
        if !self
            .input
            .needs_paint(rect_f(self.left, group.top, self.content_width(), height))
        {
            return;
        }
        draw_fluent_card(
            self.rt,
            rect_f(self.left, group.top, self.content_width(), height),
            0.,
            false,
            self.pal,
        );
        for i in 0..group.children {
            let y = group.top + ROW + i as f32 * group.pitch;
            let inset = if group.pitch == DETAIL && i > 0 {
                54.
            } else {
                16.
            };
            fill_rect(
                self.rt,
                rect_f(
                    self.left + inset,
                    y - 0.5,
                    self.content_width() - inset - 16.,
                    1.,
                ),
                self.pal.surface_border,
            );
        }
    }

    fn row_label(&self, y: f32, icon: &str, name: &str) {
        if !self.input.needs_paint(rect_f(self.left, y, 234., ROW)) {
            return;
        }
        if !icon.is_empty() {
            draw_fluent_icon(
                self.rt,
                self.dw,
                icon,
                rect_f(self.left + 16., y, 24., ROW),
                18.,
                self.pal.text_primary,
            );
        }
        self.label(
            name,
            rect_f(self.left + 54., y, 180., ROW),
            14.,
            self.pal.text_primary,
        );
    }

    fn toggle_row(&mut self, y: f32, row: ToggleCard<'_, A>, labels: ToggleLabels<'_>) {
        let bounds = self.card_bounds(y);
        row.draw(self.surface(), self.input, bounds, labels);
    }
}
