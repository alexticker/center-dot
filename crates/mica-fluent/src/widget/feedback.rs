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
use crate::{Key, Surface, element::Rect, layout::Constraints};
use crate::{feedback::Progress, paint::ProgressPaint, style::control_height};
use mica_core::{
    primitives::{Control, Progress as Indicator, Skin, Styled},
    reactive::{IntoProp, bind},
};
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
struct IndicatorSkin<const RING: bool>;
fn indicator_size<const RING: bool>() -> Size {
    if RING {
        Size::new(control_height(), control_height())
    } else {
        Size::new(120., 4.)
    }
}
impl<const RING: bool> Skin<Indicator> for IndicatorSkin<RING> {
    fn measure(&self, _: &Indicator, _: Constraints) -> Size {
        indicator_size::<RING>()
    }
    fn same_layout(&self, _: &Indicator, _: &Styled<Indicator, Self>, _: Constraints) -> bool {
        true
    }
    fn paint(&self, indicator: &Indicator, _: &(), surface: Surface<'_>, area: Rect) {
        paint_indicator::<RING>(surface, area, Progress::Percent(indicator.percent()), None);
    }
}

fn paint_indicator<const RING: bool>(
    surface: Surface<'_>,
    area: Rect,
    progress: Progress,
    clock: Option<std::time::Instant>,
) {
    if RING {
        surface.paint_progress_ring(area, progress, clock);
    } else {
        surface.paint_progress_bar(area, progress, clock);
    }
}

fn indicator<'a, const RING: bool, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    label: &'a str,
    id: A,
    progress: Progress,
) -> Element<'a, A, P> {
    match progress {
        Progress::Percent(value) => progress_percent(label, id, RING, i32::from(value)),
        Progress::Busy(_) => Element::animated_canvas(
            |now, enabled| mica_core::animation::Sample {
                value: enabled.then_some(now),
                running: enabled,
            },
            move |surface, area, clock| paint_indicator::<RING>(surface, area, progress, clock),
        )
        .passive(id, label, progress.kind())
        .measured(|_| indicator_size::<RING>()),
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

/// A determinate bar or ring. Values outside the range are clamped to 0..=100.
pub fn progress_percent<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    name: impl IntoProp<Rc<str>>,
    action: A,
    ring: bool,
    percent: impl IntoProp<i32>,
) -> Element<'a, A, P> {
    let props = name.into_prop().zip(percent.into_prop());
    let indicator = props.map(|(name, percent)| Indicator::new(name, percent));
    if ring {
        Element::property(
            action,
            indicator.map(|value| value.styled(IndicatorSkin::<true>)),
        )
    } else {
        Element::property(
            action,
            indicator.map(|value| value.styled(IndicatorSkin::<false>)),
        )
    }
}

pub fn progress_value<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    key: impl Into<Key>,
    action: A,
    name: impl IntoProp<Rc<str>>,
    ring: bool,
    read: impl FnMut() -> i32 + 'static,
) -> Element<'a, A, P> {
    progress_percent(name, action, ring, bind(key, read))
}
