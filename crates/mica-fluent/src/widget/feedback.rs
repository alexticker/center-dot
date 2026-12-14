//! Status displays and color controls.
use super::settings::in_card;
use crate::{
    Element,
    controls::{
        color::picker::ColorPickerControls, color::picker::PickerControls,
        feedback::FeedbackControls,
    },
    feedback::{Badge, InfoBar},
    layout::Size,
    picker::{ColorPicker, PickerColor, Spectrum},
};
use crate::{
    Key, Surface,
    element::Rect,
    layout::Constraints,
    rendering::{Interaction, Retained},
    uia::Kind,
};
use crate::{feedback::Progress, paint::ProgressPaint, style::control_height};
use std::rc::Rc;
pub fn info_badge<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    label: &'a str,
    id: A,
    badge: Badge<'a>,
) -> Element<'a, A, P> {
    Element::control(
        badge,
        |badge, _| {
            let (width, height) = badge.size();
            Size::new(width, height)
        },
        move |badge, ui, r| {
            ui.info_badge(
                ((r.left + r.right) * 0.5, (r.top + r.bottom) * 0.5),
                label,
                id,
                badge,
            )
        },
    )
}
pub fn info_bar<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    bar: InfoBar<'a, A>,
) -> Element<'a, A, P> {
    Element::control(
        bar,
        |bar, limits| bar.desired_size(limits),
        |bar, ui, r| ui.info_bar(r, bar),
    )
}
pub fn color_spectrum<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    id: A,
    label: &'a str,
    color: PickerColor,
    cache: &'a mut Spectrum,
) -> Element<'a, A, P> {
    Element::control(
        cache,
        |_, limits| {
            // Rows and grids probe width with a zero height before
            // resolving vertical constraints at the allocated width.
            let side = limits.max_size().width.min(200.);
            Size::new(side, side)
        },
        move |cache, ui, r| ui.color_spectrum(r, id, label, color, cache),
    )
}
pub fn color_preview<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    color: PickerColor,
) -> Element<'a, A, P> {
    Element::control(
        color,
        |_, _| Size::new(48., 48.),
        |color, ui, r| ui.color_preview(r, color),
    )
}
pub fn color_picker<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    picker: ColorPicker<'a, A>,
) -> Element<'a, A, P> {
    Element::control(
        picker,
        |picker, c| {
            let w = c.max_size().width.min(600.);
            Size::new(
                w,
                picker.height_for(if c.max_size().width.is_finite() {
                    c.max_size().width
                } else {
                    w
                }),
            )
        },
        |picker, ui, r| {
            in_card(ui, r, |ui, r| {
                ui.color_picker(r.top, picker);
            })
        },
    )
}

#[derive(Clone, PartialEq)]
struct Indicator<const RING: bool> {
    name: Rc<str>,
    value: u8,
}
fn indicator_size<const RING: bool>() -> Size {
    if RING {
        Size::new(control_height(), control_height())
    } else {
        Size::new(120., 4.)
    }
}
impl<const RING: bool> Retained for Indicator<RING> {
    type Visual = ();
    fn measure(&self, _: Constraints) -> Size {
        indicator_size::<RING>()
    }
    fn same_layout(&self, _: &Self, _: Constraints) -> bool {
        true
    }
    fn describe(&self) -> (String, Kind) {
        (self.name.to_string(), Progress::Percent(self.value).kind())
    }
    fn project(&self, _: &mut dyn Interaction) {}
    fn paint(&self, _: &(), surface: Surface<'_>, area: Rect) {
        let progress = Progress::Percent(self.value);
        if RING {
            surface.paint_progress_ring(area, progress, false);
        } else {
            surface.paint_progress_bar(area, progress, false);
        }
    }
}

fn indicator<'a, const RING: bool, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    label: &'a str,
    id: A,
    progress: Progress,
) -> Element<'a, A, P> {
    use crate::controls::feedback::progress::ProgressControls;
    match progress {
        Progress::Percent(value) => Element::retained(
            id,
            Indicator::<RING> {
                name: label.into(),
                value: value.min(100),
            },
        ),
        // Busy indicators need a live clock and viewport-aware animation scheduling.
        Progress::Busy(_) => Element::control(
            progress,
            |_, _| indicator_size::<RING>(),
            move |progress, ui, r| {
                if RING {
                    ui.progress_ring(r, label, id, progress);
                } else {
                    ui.progress_bar(r, label, id, progress);
                }
            },
        ),
    }
}
pub fn progress_bar<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    label: &'a str,
    id: A,
    progress: Progress,
) -> Element<'a, A, P> {
    indicator::<false, _, _>(label, id, progress)
}
pub fn progress_ring<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    label: &'a str,
    id: A,
    progress: Progress,
) -> Element<'a, A, P> {
    indicator::<true, _, _>(label, id, progress)
}

pub fn progress_value<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    key: impl Into<Key>,
    action: A,
    name: impl Into<String>,
    ring: bool,
    mut read: impl FnMut() -> i32 + 'static,
) -> Element<'a, A, P> {
    let name: Rc<str> = name.into().into();
    if ring {
        Element::bound(key, action, move || Indicator::<true> {
            name: name.clone(),
            value: read().clamp(0, 100) as u8,
        })
    } else {
        Element::bound(key, action, move || Indicator::<false> {
            name: name.clone(),
            value: read().clamp(0, 100) as u8,
        })
    }
}
