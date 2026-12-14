use crate::{Element, IntoElement, SettingsCard, widget};
use mica_core::builders::{Flow, column};
/// A titled section of individually measured cards.
pub fn settings_group<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    title: &'a str,
) -> Flow<'a, A, P> {
    column().gap(4.).child(widget::section_title(title))
}

pub fn settings_card(title: &str) -> SettingsCardBuilder<'_> {
    SettingsCardBuilder {
        title,
        icon: "",
        description: None,
        compact: false,
        width: 0.,
        adaptive: true,
    }
}

#[must_use = "give this card a trailing control with content"]
pub struct SettingsCardBuilder<'a> {
    title: &'a str,
    icon: &'a str,
    description: Option<&'a str>,
    compact: bool,
    width: f32,
    adaptive: bool,
}

impl<'a> SettingsCardBuilder<'a> {
    pub fn icon(mut self, glyph: &'a str) -> Self {
        self.icon = glyph;
        self
    }

    pub fn description(mut self, description: &'a str) -> Self {
        self.description = Some(description);
        self
    }

    pub fn compact(mut self) -> Self {
        self.compact = true;
        self
    }

    /// Reserve a fixed width for the trailing control.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self.adaptive = false;
        self
    }

    /// Measure the trailing control with a lower bound on its width.
    pub fn min_width(mut self, width: f32) -> Self {
        self.width = width;
        self.adaptive = true;
        self
    }

    pub fn content<A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
        self,
        child: impl IntoElement<'a, A, P>,
    ) -> Element<'a, A, P> {
        let mut card = SettingsCard::new(self.icon, self.title);
        if let Some(description) = self.description {
            card = card.description(description);
        }
        if self.compact {
            card = card.compact();
        }
        let child = child.into_element();
        if self.adaptive {
            widget::adaptive_setting(card, self.width, child)
        } else {
            widget::setting(card, self.width, child)
        }
    }
}
