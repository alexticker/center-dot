//! Physical update bounds. Union is conservative: an unbounded effect in a
//! batch always wins, even when other jobs have known destinations.
use windows::Win32::{Foundation::RECT, Graphics::Direct2D::Common::D2D_RECT_F as Rect};

/// A binding reads the most recent projection without owning the scene.
#[derive(Clone, Default)]
pub(crate) struct PaintRegion(std::rc::Rc<std::cell::Cell<Option<Damage>>>);

impl PaintRegion {
    pub fn set(&self, damage: Damage) {
        self.0.set(Some(damage));
    }

    pub fn damage(&self) -> Damage {
        self.0.get().unwrap_or(Damage::Full)
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub(crate) enum Damage {
    #[default]
    Empty,
    Area(RECT),
    Full,
}

impl Damage {
    pub fn include(&mut self, other: Self) {
        *self = match (*self, other) {
            (Self::Full, _) | (_, Self::Full) => Self::Full,
            (Self::Empty, a) | (a, Self::Empty) => a,
            (Self::Area(a), Self::Area(b)) => Self::Area(RECT {
                left: a.left.min(b.left),
                top: a.top.min(b.top),
                right: a.right.max(b.right),
                bottom: a.bottom.max(b.bottom),
            }),
        };
    }

    pub fn area(area: Rect, scale: f32) -> Self {
        if scale <= 0.
            || ![scale, area.left, area.top, area.right, area.bottom]
                .into_iter()
                .all(f32::is_finite)
        {
            return Self::Full;
        }
        if area.left >= area.right || area.top >= area.bottom {
            return Self::Empty;
        }
        // Include focus rings, antialiased edges and thumb shadows.
        const BLEED: f32 = 6.;
        Self::Area(pixels(area, scale, BLEED))
    }

    pub fn intersects(self, clip: RECT) -> bool {
        match self {
            Self::Empty => false,
            Self::Full => true,
            Self::Area(r) => {
                r.left < clip.right
                    && r.top < clip.bottom
                    && r.right > clip.left
                    && r.bottom > clip.top
            }
        }
    }
}

pub(crate) fn pixels(r: Rect, scale: f32, bleed: f32) -> RECT {
    RECT {
        left: ((r.left - bleed) * scale).floor() as i32,
        top: ((r.top - bleed) * scale).floor() as i32,
        right: ((r.right + bleed) * scale).ceil() as i32,
        bottom: ((r.bottom + bleed) * scale).ceil() as i32,
    }
}
