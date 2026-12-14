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

const LIMIT: usize = 8;

/// Up to eight disjoint dirty rectangles in physical client pixels.
/// A ninth disjoint update collapses to a conservative enclosing rectangle.
#[derive(Clone, Copy, Default)]
pub struct DamageSet {
    areas: [RECT; LIMIT],
    len: usize,
}
impl PartialEq for DamageSet {
    fn eq(&self, other: &Self) -> bool {
        self.rects() == other.rects()
    }
}
impl std::fmt::Debug for DamageSet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.rects().fmt(f)
    }
}
fn union(a: RECT, b: RECT) -> RECT {
    RECT {
        left: a.left.min(b.left),
        top: a.top.min(b.top),
        right: a.right.max(b.right),
        bottom: a.bottom.max(b.bottom),
    }
}

fn area(r: RECT) -> u64 {
    u64::from(r.right.abs_diff(r.left)) * u64::from(r.bottom.abs_diff(r.top))
}

fn overlaps(a: RECT, b: RECT) -> bool {
    a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top
}

impl From<RECT> for DamageSet {
    fn from(value: RECT) -> Self {
        let mut result = Self::default();
        result.insert(value);
        result
    }
}

impl DamageSet {
    pub fn rects(&self) -> &[RECT] {
        &self.areas[..self.len]
    }
    pub fn bounds(&self) -> RECT {
        self.rects()
            .iter()
            .copied()
            .reduce(union)
            .unwrap_or_default()
    }
    pub fn area(&self) -> u64 {
        self.rects().iter().copied().map(area).sum()
    }
    pub fn extend(&mut self, other: Self) {
        for &r in other.rects() {
            self.insert(r);
        }
    }
    pub fn insert(&mut self, mut r: RECT) {
        if r.left >= r.right || r.top >= r.bottom {
            return;
        }
        let mut i = 0;
        while i < self.len {
            let old = self.areas[i];
            let bounds = union(old, r);
            // Tiny gaps are cheaper to include than another clip. Always
            // recheck after a merge so a bridge cannot leave overlaps.
            let adjacent = old.left.saturating_sub(8) <= r.right
                && r.left.saturating_sub(8) <= old.right
                && old.top.saturating_sub(8) <= r.bottom
                && r.top.saturating_sub(8) <= old.bottom;
            if overlaps(old, r)
                || (adjacent
                    && area(bounds) <= area(old).saturating_add(area(r)).saturating_add(1024))
            {
                r = bounds;
                self.len -= 1;
                self.areas[i] = self.areas[self.len];
                i = 0;
            } else {
                i += 1;
            }
        }
        if self.len == LIMIT {
            r = union(r, self.bounds());
            self.len = 0;
        }
        self.areas[self.len] = r;
        self.len += 1;
    }
    pub(crate) fn clipped(self, size: (i32, i32)) -> Self {
        let mut result = Self::default();
        for r in self.rects() {
            result.insert(RECT {
                left: r.left.max(0),
                top: r.top.max(0),
                right: r.right.min(size.0),
                bottom: r.bottom.min(size.1),
            });
        }
        result
    }
    /// Capture the OS update region before BeginPaint validates it. After
    /// BeginPaint use `validated` with rcPaint in case the bounds changed.
    pub fn pending(hwnd: windows::Win32::Foundation::HWND) -> Self {
        use windows::Win32::Graphics::Gdi::*;
        // RGNDATA.Buffer follows a 4-byte aligned header. Excessively
        // fragmented regions fall back to BeginPaint's bounding rectangle.
        #[repr(C)]
        struct Data {
            header: RGNDATAHEADER,
            rects: [RECT; 64],
        }
        let mut data = Data {
            header: Default::default(),
            rects: [RECT::default(); 64],
        };
        let mut result = Self::default();
        unsafe {
            let region = CreateRectRgn(0, 0, 0, 0);
            if region.is_invalid() {
                return result;
            }
            if GetUpdateRgn(hwnd, region, false) == COMPLEXREGION
                && GetRegionData(
                    region,
                    size_of::<Data>() as u32,
                    Some(std::ptr::from_mut(&mut data).cast()),
                ) != 0
            {
                for &rect in data.rects.iter().take(data.header.nCount as usize) {
                    result.insert(rect)
                }
            }
            let _ = DeleteObject(region.into());
        }
        result
    }
    pub fn validated(self, paint: RECT) -> Self {
        if self.bounds() == paint {
            self
        } else {
            paint.into()
        }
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
