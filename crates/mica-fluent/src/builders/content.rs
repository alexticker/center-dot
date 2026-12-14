use crate::{
    Element, IntoElement, Surface,
    draw::*,
    element::Rect,
    layout::{Constraints, Size},
    style, tokens,
};
use mica_core::{
    primitives::{Control, Label, Skin, Styled},
    reactive::{IntoProp, Prop},
};
use std::rc::Rc;
use windows::Win32::Graphics::{
    Direct2D::Common::D2D1_COLOR_F as Color,
    DirectWrite::{DWRITE_FONT_WEIGHT, DWRITE_TEXT_ALIGNMENT_CENTER},
};

#[derive(Clone, Copy, PartialEq)]
pub enum Typography {
    Caption,
    Body,
    Subtitle,
    Title,
}
impl IntoProp<Typography> for Typography {
    fn into_prop(self) -> Prop<Typography> {
        Prop::value(self)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum TextLayout {
    Wrap,
    SingleLine,
    Centered,
}

/// A wrapping paragraph. The foreground follows the current theme unless
/// [TextBuilder::color] is set explicitly.
pub fn text(label: impl IntoProp<Rc<str>>) -> TextBuilder {
    TextBuilder {
        label: label.into_prop(),
        font: Prop::value((tokens::BODY, false)),
        color: Prop::value(None),
        layout: TextLayout::Wrap,
    }
}

#[must_use = "insert the text into a parent or call into_element"]
pub struct TextBuilder {
    label: Prop<Rc<str>>,
    font: Prop<(f32, bool)>,
    color: Prop<Option<Color>>,
    layout: TextLayout,
}

impl TextBuilder {
    pub fn typography(mut self, typography: impl IntoProp<Typography>) -> Self {
        self.font = typography.into_prop().map(|value| match value {
            Typography::Caption => (tokens::CAPTION, false),
            Typography::Body => (tokens::BODY, false),
            Typography::Subtitle => (tokens::SUBTITLE, true),
            Typography::Title => (tokens::TITLE, true),
        });
        self
    }

    pub fn size(mut self, size: impl IntoProp<f32>) -> Self {
        self.font = self
            .font
            .zip(size.into_prop())
            .map(|((_, semibold), size)| (size, semibold));
        self
    }

    pub fn color(mut self, color: impl IntoProp<Color>) -> Self {
        self.color = color.into_prop().map(Some);
        self
    }

    pub fn single_line(mut self) -> Self {
        self.layout = TextLayout::SingleLine;
        self
    }

    /// Center a single line of text.
    pub fn centered(mut self) -> Self {
        self.layout = TextLayout::Centered;
        self
    }

    /// Expose this paragraph as a named, read-only accessibility target.
    pub fn on_read<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
        self,
        action: A,
    ) -> Element<'a, A, P> {
        Element::property(action, self.paragraph())
    }

    fn paragraph(self) -> Prop<Styled<Label, TextSkin>> {
        let layout = self.layout;
        self.label
            .zip(self.font.zip(self.color))
            .map(move |(label, ((size, semibold), color))| {
                let weight = if semibold {
                    WEIGHT_SEMIBOLD
                } else if matches!(layout, TextLayout::Centered) {
                    WEIGHT_MEDIUM
                } else {
                    WEIGHT_NORMAL
                };
                Label(label).styled(TextSkin {
                    size,
                    weight,
                    color,
                    layout,
                })
            })
    }
}

impl<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a> IntoElement<'a, A, P> for TextBuilder {
    fn into_element(self) -> Element<'a, A, P> {
        Element::decoration(self.paragraph())
    }
}

#[derive(Clone, PartialEq)]
struct TextSkin {
    size: f32,
    weight: DWRITE_FONT_WEIGHT,
    color: Option<Color>,
    layout: TextLayout,
}
impl Skin<Label> for TextSkin {
    fn measure(&self, label: &Label, limits: Constraints) -> Size {
        match self.layout {
            TextLayout::Wrap => {
                text_size_with_weight(&label.0, self.size, self.weight, limits.max_size().width)
            }
            _ => Size::new(
                label_width(&label.0, self.size, self.weight),
                style::text_size(self.size) + 8.,
            ),
        }
    }
    fn same_layout(&self, label: &Label, previous: &Styled<Label, Self>, _: Constraints) -> bool {
        self.size == previous.skin.size
            && self.layout == previous.skin.layout
            && self.weight == previous.skin.weight
            && *label == previous.control
    }
    fn paint(&self, label: &Label, _: &(), surface: Surface<'_>, area: Rect) {
        let color = self.color.unwrap_or(surface.pal.text_primary);
        match self.layout {
            TextLayout::Wrap => draw_wrapped_text(
                surface.rt,
                surface.dw,
                &label.0,
                area,
                self.size,
                self.weight,
                color,
            ),
            _ => {
                let alignment = if matches!(self.layout, TextLayout::Centered) {
                    DWRITE_TEXT_ALIGNMENT_CENTER
                } else {
                    ALIGN_LEFT
                };
                draw_text(
                    surface.rt,
                    surface.dw,
                    &label.0,
                    area,
                    self.size,
                    self.weight,
                    color,
                    alignment,
                );
            }
        }
    }
}
