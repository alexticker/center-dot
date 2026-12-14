//! Bounded sets of conservative physical update regions.
use windows::Win32::{Foundation::RECT, Graphics::Direct2D::Common::D2D_RECT_F as Rect};

/// A binding reads the most recent projection without owning the scene.
#[derive(Clone)]
pub(crate) enum PaintRegion {
    Leaf(std::rc::Rc<std::cell::Cell<Option<RECT>>>),
    Subtree(std::rc::Rc<std::cell::Cell<Damage>>),
}

impl Default for PaintRegion {
    fn default() -> Self {
        Self::Leaf(Default::default())
    }
}

impl PaintRegion {
    pub fn subtree() -> Self {
        Self::Subtree(std::rc::Rc::new(std::cell::Cell::new(Damage::Full)))
    }

    pub fn set(&self, damage: Damage) {
        // Retained leaves only need a single slot. A subtree can span
        // separate overlays far apart on the same surface.
        match self {
            Self::Subtree(region) => region.set(damage),
            Self::Leaf(rect) => rect.set(damage.regions().map(|areas| areas.bounds())),
        }
    }

    pub fn damage(&self) -> Damage {
        match self {
            Self::Subtree(region) => region.get(),
            Self::Leaf(rect) => match rect.get() {
                None => Damage::Full,
                Some(r) if r.left >= r.right || r.top >= r.bottom => Damage::Empty,
                Some(r) => Damage::Area(r),
            },
        }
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
pub(crate) fn union(a: RECT, b: RECT) -> RECT {
    if a.left >= a.right || a.top >= a.bottom {
        return b;
    }
    if b.left >= b.right || b.top >= b.bottom {
        return a;
    }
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

fn contains(a: RECT, b: RECT) -> bool {
    a.left <= b.left && a.top <= b.top && a.right >= b.right && a.bottom >= b.bottom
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
    pub(crate) fn covers(&self, area: RECT) -> bool {
        self.rects().iter().any(|&r| contains(r, area))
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
pub enum Damage {
    #[default]
    Empty,
    Area(RECT),
    Areas(DamageSet),
    Full,
}

impl Damage {
    pub fn include(&mut self, other: Self) {
        *self = match (*self, other) {
            (Self::Full, _) | (_, Self::Full) => Self::Full,
            (Self::Empty, a) | (a, Self::Empty) => a,
            (Self::Area(a), Self::Area(b)) if contains(a, b) => Self::Area(a),
            (a, b) => {
                let mut set = a.regions().unwrap();
                set.extend(b.regions().unwrap());
                match set.rects() {
                    [r] => Self::Area(*r),
                    _ => Self::Areas(set),
                }
            }
        };
    }

    pub fn regions(self) -> Option<DamageSet> {
        match self {
            Self::Empty => Some(DamageSet::default()),
            Self::Full => None,
            Self::Area(area) => Some(area.into()),
            Self::Areas(set) => Some(set),
        }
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

    pub fn intersects(self, clip: DamageSet) -> bool {
        match self {
            Self::Empty => false,
            Self::Full => true,
            Self::Area(r) => clip.rects().iter().any(|&other| overlaps(r, other)),
            Self::Areas(areas) => areas
                .rects()
                .iter()
                .any(|&r| Self::Area(r).intersects(clip)),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::rect_f;
    #[test]
    fn buttons_in_opposite_corners_stay_disjoint() {
        let mut damage = Damage::area(rect_f(20., 20., 80., 32.), 1.);
        damage.include(Damage::area(rect_f(540., 548., 80., 32.), 1.));
        let regions = damage.regions().unwrap();
        assert_eq!(regions.rects().len(), 2);
        assert_eq!(regions.area(), 8096);
        assert_eq!(area(regions.bounds()), 350064);
        assert!(!Damage::area(rect_f(100., 120., 80., 32.), 1.).intersects(regions));
        damage.include(Damage::Full);
        assert_eq!(damage, Damage::Full);
    }

    #[test]
    fn bridges_and_fragmented_damage_cover_every_source_pixel_once() {
        let rect = |x| RECT {
            left: x,
            top: 0,
            right: x + 10,
            bottom: 10,
        };
        let mut damage = DamageSet::default();
        for x in [0, 50, 100] {
            damage.insert(rect(x));
        }
        damage.insert(RECT {
            right: 105,
            ..rect(5)
        });
        assert_eq!(damage.area(), 1100);
        for x in 1..=8 {
            damage.insert(rect(200 * x));
        }
        assert_eq!(
            damage.rects(),
            &[RECT {
                right: 1610,
                ..rect(0)
            }]
        );
        assert_eq!(damage.clipped((12, 5)).area(), 60);
    }
}
