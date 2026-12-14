/// How a child occupies its slot on one axis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    Start,
    Center,
    End,
    #[default]
    Stretch,
}

impl Align {
    pub(crate) fn minimum(self, min: f32) -> f32 {
        if self == Self::Stretch { min } else { 0. }
    }
    pub(crate) fn offset(self, free: f32) -> f32 {
        match self {
            Self::Start | Self::Stretch => 0.,
            Self::Center => free * 0.5,
            Self::End => free,
        }
    }
}

/// Distribution of remaining space on a row or column's main axis.
/// Collapsed children consume neither space nor an extra gap.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Justify {
    #[default]
    Start,
    Center,
    End,
    /// Distribute surplus between children. A single child stays at the start.
    SpaceBetween,
    /// Allocate equal surplus between children and at each end.
    SpaceEvenly,
}

impl Justify {
    /// Return the leading offset and the actual inter-item gap.
    pub(crate) fn spacing(self, free: f32, gap: f32, count: usize) -> (f32, f32) {
        let free = free.max(0.);
        match self {
            Self::Center => (free * 0.5, gap),
            Self::End => (free, gap),
            Self::SpaceBetween if count > 1 => (0., gap + free / (count - 1) as f32),
            Self::SpaceEvenly => {
                let extra = free / (count + 1) as f32;
                (extra, gap + extra)
            }
            _ => (0., gap),
        }
    }
}
