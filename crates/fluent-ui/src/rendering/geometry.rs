use super::{Command, Kind};
use crate::{
    draw::{WEIGHT_NORMAL, label_width, text_size},
    layout::{Constraints, Size},
    tokens,
};
impl<A> Command<A> {
    pub(crate) fn measure(&self, limits: Constraints) -> Size {
        use Kind::*;
        let height = crate::style::control_height();
        let size = match self.kind {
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
                    CheckBox(_) => (32., WEIGHT_NORMAL),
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
