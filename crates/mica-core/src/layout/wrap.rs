use super::{Constraints, Rect, Size};

/// Lay out children from left to right and break before a child that would
/// exceed the available width. Each row is as tall as its tallest child.
/// Measure wrapping labels against the available width before calling this.
/// The returned rectangles are relative to the container's top-left corner.
pub fn wrap(limits: Constraints, gap: Size, children: &[Size]) -> (Size, Vec<Rect>) {
    let max = limits.max_size();
    let mut x = 0.;
    let mut y = 0.;
    let mut size = Size::default();
    let mut cells = Vec::with_capacity(children.len());
    for child in children {
        let width = child.width.min(max.width);
        if x > 0. && x + width > max.width {
            x = 0.;
            y = (size.height + gap.height).min(max.height);
        }
        let cell = Size::new(width, child.height.min(max.height - y)).at(x, y);
        size.width = size.width.max(cell.right);
        size.height = size.height.max(cell.bottom);
        cells.push(cell);
        x = cell.right + gap.width;
    }
    (limits.constrain(size), cells)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flow_fits_exactly_then_breaks_and_clips_the_final_line() {
        let children = [
            Size::new(33., 20.),
            Size::new(63., 12.),
            Size::new(150., 36.),
        ];
        let (size, cells) = wrap(
            Constraints::new(Size::default(), Size::new(100., 42.)),
            Size::new(4., 6.),
            &children,
        );
        assert_eq!(size, Size::new(100., 42.));
        assert_eq!(cells[1], children[1].at(37., 0.));
        assert_eq!(cells[2], Size::new(100., 16.).at(0., 26.));
    }
}
