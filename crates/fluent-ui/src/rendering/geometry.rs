//! Nested containers own their layout, but leaf indices address the same
//! flat slot buffer as the input and paint projections. Measuring never
//! changes that buffer. Arranging supplies an exact rectangle to each child.
use super::{Command, Kind, Rect};
use crate::{
    draw::{WEIGHT_MEDIUM, WEIGHT_NORMAL, label_width, text_size},
    layout::{self, Constraints, Grid, GridCell, Size},
    tokens,
};

type Measure<'a> = dyn FnMut(usize, Constraints) -> Size + 'a;
type Solve = dyn Fn(Constraints, usize, &mut Measure<'_>, Option<(Rect, &mut [Rect])>) -> Size;

pub(super) struct Arrange {
    pub intrinsic: bool,
    solve: Box<Solve>,
}

impl Arrange {
    pub fn leaf() -> Self {
        Self {
            intrinsic: false,
            solve: Box::new(|limits, index, measure, target| {
                if let Some((area, cells)) = target {
                    cells[index] = area;
                    limits.max_size()
                } else {
                    measure(index, limits)
                }
            }),
        }
    }

    pub fn spacer() -> Self {
        Self {
            intrinsic: false,
            solve: Box::new(|limits, _, _, _| limits.min_size()),
        }
    }

    pub fn measure(&self, limits: Constraints, measure: &mut Measure<'_>) -> Size {
        (self.solve)(limits, 0, measure, None)
    }

    pub fn apply(&self, area: Rect, measure: &mut Measure<'_>, cells: &mut [Rect]) {
        (self.solve)(tight(area), 0, measure, Some((area, cells)));
    }

    fn group<const N: usize>(
        children: [(usize, Self); N],
        intrinsic: bool,
        layout: impl Fn(Constraints, &mut Measure<'_>) -> (Size, [Rect; N]) + 'static,
    ) -> Self {
        Self {
            intrinsic: intrinsic || children.iter().any(|(_, child)| child.intrinsic),
            solve: Box::new(move |limits, start, measure, target| {
                let (size, cells) = layout(limits, &mut |i, child_limits| {
                    let (offset, child) = &children[i];
                    (child.solve)(child_limits, start + offset, measure, None)
                });
                if let Some((area, out)) = target {
                    for ((offset, child), r) in children.iter().zip(cells) {
                        let cell = Rect {
                            left: area.left + r.left,
                            top: area.top + r.top,
                            right: area.left + r.right,
                            bottom: area.top + r.bottom,
                        };
                        (child.solve)(tight(cell), start + offset, measure, Some((cell, out)));
                    }
                }
                size
            }),
        }
    }

    pub fn inset(self, padding: [f32; 4]) -> Self {
        let [l, t, r, b] = padding.map(|n| n.max(0.));
        Self::group([(0, self)], false, move |limits, measure| {
            let inner = |size: Size| Size::new(size.width - l - r, size.height - t - b);
            let mut size = limits.max_size();
            if limits.min_size() != size {
                let child = measure(0, Constraints::new(inner(limits.min_size()), inner(size)));
                size = limits.constrain(Size::new(child.width + l + r, child.height + t + b));
            }
            (
                size,
                [inner(size).at(l.min(size.width), t.min(size.height))],
            )
        })
    }

    pub fn grid<const C: usize, const R: usize, const N: usize>(
        grid: Grid<C, R>,
        cells: [GridCell; N],
        children: [(usize, Self); N],
    ) -> Self {
        let intrinsic = grid.measures_content();
        Self::group(children, intrinsic, move |limits, measure| {
            let (size, placement) = grid.panel(limits, &cells, measure);
            (
                size,
                cells.map(|cell| placement.bounds(cell).unwrap_or_default()),
            )
        })
    }

    pub fn wrap<const N: usize>(gap: Size, children: [(usize, Self); N]) -> Self {
        Self::group(children, true, move |limits, measure| {
            let child = Constraints::new(Size::default(), limits.max_size());
            let sizes: [Size; N] = std::array::from_fn(|i| measure(i, child));
            let (size, cells) = layout::wrap(limits, gap, &sizes);
            (size, std::array::from_fn(|i| cells[i]))
        })
    }
}

fn tight(r: Rect) -> Constraints {
    Constraints::tight(Size::new(r.right - r.left, r.bottom - r.top))
}

impl<A> Command<A> {
    pub(super) fn measure(&self, limits: Constraints) -> Size {
        use Kind::*;
        let height = tokens::CONTROL_HEIGHT;
        let size = match self.kind {
            Divider => Size::new(1., 1.),
            Slider(..) => Size::new(120., height),
            Progress(_) => Size::new(120., 4.),
            ProgressRing(_) => Size::new(height, height),
            Text => text_size(&self.label, self.size, limits.max_size().width),
            kind => {
                let (padding, weight) = match kind {
                    Toggle(..) => (
                        tokens::TOGGLE_WIDTH + 2. * tokens::TOGGLE_LABEL_GAP + 34.,
                        WEIGHT_NORMAL,
                    ),
                    CheckBox(_) | Radio(_) => (32., WEIGHT_NORMAL),
                    Hyperlink => (24., WEIGHT_MEDIUM),
                    _ => (24., WEIGHT_NORMAL),
                };
                let width = label_width(&self.label, self.size, weight);
                let min = if matches!(kind, Button | DisabledButton) {
                    64.
                } else {
                    0.
                };
                Size::new((width + padding).max(min), height)
            }
        };
        limits.constrain(size)
    }
}
