use crate::{Element, IntoElement, draw::*, layout::Size, style, tokens};
use std::borrow::Cow;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F as Color;
#[derive(Clone, Copy)]
pub enum Typography {
    Caption,
    Body,
    Subtitle,
    Title,
}

#[derive(Clone, Copy)]
enum TextLayout {
    Wrap,
    SingleLine,
    Centered,
}

/// A wrapping paragraph. The foreground follows the current theme unless
/// [TextBuilder::color] is set explicitly.
pub fn text<'a>(label: impl Into<Cow<'a, str>>) -> TextBuilder<'a> {
    TextBuilder {
        label: label.into(),
        size: tokens::BODY,
        color: None,
        layout: TextLayout::Wrap,
        semibold: false,
    }
}

#[must_use = "insert the text into a parent or call into_element"]
pub struct TextBuilder<'a> {
    label: Cow<'a, str>,
    size: f32,
    color: Option<Color>,
    layout: TextLayout,
    semibold: bool,
}

impl TextBuilder<'_> {
    pub fn typography(mut self, typography: Typography) -> Self {
        self.size = match typography {
            Typography::Caption => tokens::CAPTION,
            Typography::Body => tokens::BODY,
            Typography::Subtitle => tokens::SUBTITLE,
            Typography::Title => tokens::TITLE,
        };
        self.semibold = matches!(typography, Typography::Title | Typography::Subtitle);
        self
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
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
}

impl<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a> IntoElement<'a, A, P>
    for TextBuilder<'a>
{
    fn into_element(self) -> Element<'a, A, P> {
        let Self {
            label,
            size,
            color,
            layout,
            semibold,
        } = self;
        let weight = if semibold {
            WEIGHT_SEMIBOLD
        } else if matches!(layout, TextLayout::Centered) {
            WEIGHT_MEDIUM
        } else {
            WEIGHT_NORMAL
        };
        Element::custom(
            label,
            move |label, c| match layout {
                TextLayout::Wrap => text_size_with_weight(label, size, weight, c.max_size().width),
                _ => Size::new(
                    label_width(label, size, weight),
                    style::text_size(size) + 8.,
                ),
            },
            move |label, control| {
                control.paint(|s, r| {
                    let color = color.unwrap_or(s.pal.text_primary);
                    match layout {
                        TextLayout::Wrap => {
                            draw_wrapped_text(s.rt, s.dw, &label, r, size, weight, color)
                        }
                        _ => {
                            let alignment = if matches!(layout, TextLayout::Centered) {
                                windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_ALIGNMENT_CENTER
                            } else {
                                ALIGN_LEFT
                            };
                            draw_text(s.rt, s.dw, &label, r, size, weight, color, alignment);
                        }
                    }
                })
            },
        )
    }
}
