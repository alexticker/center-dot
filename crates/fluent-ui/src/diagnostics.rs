/// Work since the beginning of the last frame. A painted declaration
/// intersects the damage set. It can produce more than one Direct2D call.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameStats {
    pub built: usize,
    pub measured: usize,
    pub arranged: usize,
    pub visited: usize,
    pub projected: usize,
    pub painted: usize,
}
