//! Composable declarations. Builders are consumed as children are inserted, so
//! layout, input, and rendering share the same [Element] tree.
use crate::{
    Element,
    layout::{Align, FlowLayout, Justify, arrange_taffy, taffy},
};

/// A component can return `impl IntoElement<'a, Action>` to hide its builder.
/// Elements themselves pass through without another allocation or wrapper.
pub trait IntoElement<'a, A, P = ()> {
    fn into_element(self) -> Element<'a, A, P>;
}

impl<'a, A, P> IntoElement<'a, A, P> for Element<'a, A, P> {
    fn into_element(self) -> Self {
        self
    }
}

/// A vertical list with natural heights. Its children use the same retained
/// projection as children in grids, overlays and other panels.
pub fn column<'a, A, P>() -> Flow<'a, A, P> {
    Flow::new(true)
}

/// A horizontal list using the preferred width of each child. Narrow rows
/// shrink proportionally and remeasure wrapping children at their final width.
/// Use [Element::row] for explicit fixed, content, or weighted tracks.
pub fn row<'a, A, P>() -> Flow<'a, A, P> {
    Flow::new(false)
}

#[must_use = "add the flow to a parent or call into_element"]
pub struct Flow<'a, A, P> {
    layout: FlowLayout,
    padding: f32,
    children: Vec<Element<'a, A, P>>,
}

impl<'a, A, P> Flow<'a, A, P> {
    fn new(vertical: bool) -> Self {
        Self {
            layout: FlowLayout {
                vertical,
                ..FlowLayout::default()
            },
            padding: 0.,
            children: Vec::new(),
        }
    }

    pub fn child(mut self, child: impl IntoElement<'a, A, P>) -> Self {
        self.children.push(child.into_element());
        self
    }

    /// Add a flex item with its own sizing, margins or alignment. Items added
    /// with [Self::child] keep Mica's intrinsic sizing and collapse when empty.
    pub fn item(mut self, style: taffy::Style, child: impl IntoElement<'a, A, P>) -> Self {
        if style.display == taffy::Display::None {
            return self;
        }
        self.layout.styles.push((self.children.len(), style));
        self.child(child)
    }

    pub fn children<C: IntoElement<'a, A, P>>(
        mut self,
        children: impl IntoIterator<Item = C>,
    ) -> Self {
        self.children
            .extend(children.into_iter().map(IntoElement::into_element));
        self
    }

    pub fn gap(mut self, gap: f32) -> Self {
        self.layout.gap = gap.max(0.);
        self
    }

    pub fn padding(mut self, padding: f32) -> Self {
        self.padding = padding.max(0.);
        self
    }

    /// Position or stretch each child along the cross axis.
    pub fn align(mut self, align: Align) -> Self {
        self.layout.align = align;
        self
    }

    /// Distribute extra space along the main axis, preserving the minimum gap.
    pub fn justify(mut self, justify: Justify) -> Self {
        self.layout.justify = justify;
        self
    }
}

impl<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a> IntoElement<'a, A, P>
    for Flow<'a, A, P>
{
    fn into_element(self) -> Element<'a, A, P> {
        let Self {
            layout,
            padding,
            children,
        } = self;
        let flow = Element::panel(children, move |c, nodes| {
            layout.arrange(
                c,
                nodes.len(),
                |i| nodes[i].can_measure_children(),
                |i, limits| nodes[i].measure(limits),
            )
        });
        if padding > 0. {
            flow.inset([padding; 4])
        } else {
            flow
        }
    }
}

impl<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a> Element<'a, A, P> {
    /// Arrange direct children with Taffy Flexbox or CSS Grid. Each style
    /// belongs to its child slot. Nested elements still measure and arrange
    /// their own contents, so grids and flows can contain arbitrary controls.
    /// Each panel forms its own containing block for absolute or fixed slots.
    /// A child occupies its slot's content box, inside padding and borders.
    /// A panel or child with `Display::None` is unmounted, including its
    /// focus targets, shortcuts and accessibility nodes.
    /// Coordinates stay in logical pixels until rendering.
    ///
    /// ```
    /// use mica_core::{Element, layout::taffy::prelude::*};
    /// let grid = Style {
    ///     display: Display::Grid,
    ///     grid_template_columns: vec![length(72.), fr(1.)],
    ///     gap: length(8.),
    ///     ..Style::default()
    /// };
    /// let view = Element::<u8>::taffy(grid, [
    ///     (Style::default(), Element::empty().sized(72., 32.)),
    ///     (Style::default(), Element::empty().sized(32., 24.)),
    /// ]);
    /// assert_eq!(view.height_for(220.), 32.);
    /// ```
    pub fn taffy(
        style: taffy::Style,
        children: impl IntoIterator<Item = (taffy::Style, Self)>,
    ) -> Self {
        if style.display == taffy::Display::None {
            return Self::empty();
        }
        // A zero-size box still participates in component preparation and
        // absolute children may escape it. Omit hidden subtrees at declaration.
        let (styles, children): (Vec<_>, Vec<_>) = children
            .into_iter()
            .filter(|(style, _)| style.display != taffy::Display::None)
            .unzip();
        Self::panel(children, move |limits, nodes| {
            arrange_taffy(limits, &style, &styles, |i, c| nodes[i].measure(c))
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::rect_f;
    use crate::layout::{Constraints, Size};

    type View = Element<'static, u8>;

    #[test]
    fn display_none_removes_the_entire_input_and_automation_subtree() {
        use crate::{
            input::{Navigation, Shortcut},
            testing::TestApp,
            uia::Kind,
        };
        use taffy::prelude::{Display, Style};

        let mut app = TestApp::new(140., 60., |_| {
            let hidden = || Style {
                display: Display::None,
                ..Style::default()
            };
            let control = |id| {
                View::interactive(id, "Hidden", Kind::Button, |_, _, _, _| {})
                    .shortcut(Shortcut::new(83).ctrl())
            };
            Element::overlay([
                View::taffy(Style::default(), [(hidden(), control(1))]),
                View::taffy(
                    hidden(),
                    [(Style::default(), control(2).at(rect_f(0., 0., 80., 30.)))],
                ),
                row()
                    .item(hidden(), control(3).at(rect_f(0., 0., 80., 30.)))
                    .item(
                        Style::default(),
                        View::interactive(4, "Visible", Kind::Button, |_, _, _, _| {})
                            .at(rect_f(88., 0., 40., 30.)),
                    )
                    .into_element(),
            ])
        });
        assert_eq!(app.semantics(|a| a.to_string()).len(), 1);
        assert_eq!(app.click(8., 8.), None);
        assert_eq!(app.shortcut(Shortcut::new(83).ctrl()), Navigation::Pass);
        assert_eq!(app.tab(), app.node_at(0));
        assert_eq!(app.enter(), Some(4));
        assert_eq!(app.click(92., 8.), Some(4));
    }

    #[test]
    fn flex_items_redistribute_surplus_after_a_maximum_is_reached() {
        use taffy::prelude::{Style, auto, length};
        let first = Style {
            flex_grow: 1.,
            flex_basis: length(0.),
            min_size: taffy::Size {
                width: length(36.),
                height: auto(),
            },
            max_size: taffy::Size {
                width: length(60.),
                height: auto(),
            },
            ..Style::default()
        };
        let second = Style {
            flex_grow: 2.,
            flex_basis: length(0.),
            ..Style::default()
        };
        let row = row()
            .gap(8.)
            .child(View::empty().sized(24., 20.))
            .item(first, View::empty().key("one"))
            .item(second, View::empty().key("two"))
            .into_element();
        for (width, one, two) in [(100., 36., 24.), (190., 50., 100.), (280., 60., 180.)] {
            let frame = rect_f(10., 4., width, 32.);
            assert_eq!(
                row.section("one".into(), frame),
                Some(rect_f(42., 4., one, 32.))
            );
            assert_eq!(
                row.section("two".into(), frame),
                Some(rect_f(50. + one, 4., two, 32.))
            );
        }
    }

    #[test]
    fn grid_has_fractional_tracks_spans_and_padding_at_nonzero_origins() {
        use taffy::prelude::{Display, Style, fr, length, line, span};
        let grid = Style {
            display: Display::Grid,
            grid_template_columns: vec![length(40.), fr(1.), fr(2.)],
            grid_template_rows: vec![length(20.), fr(1.)],
            padding: length(8.),
            gap: length(4.),
            ..Style::default()
        };
        let span = Style {
            grid_column: taffy::Line {
                start: line(2),
                end: span(2),
            },
            grid_row: line(2),
            ..Style::default()
        };
        let cell = Style {
            grid_column: line(3),
            grid_row: line(1),
            ..Style::default()
        };
        let panel = View::taffy(
            grid,
            [
                (span, View::empty().key("both")),
                (cell, View::empty().key("last")),
            ],
        );
        let frame = rect_f(12., 6., 244., 80.);
        assert_eq!(
            panel.section("both".into(), frame),
            Some(rect_f(64., 38., 184., 40.))
        );
        assert_eq!(
            panel.section("last".into(), frame),
            Some(rect_f(128., 14., 120., 20.))
        );
    }

    #[test]
    fn percent_width_aspect_ratio_margin_and_absolute_insets_are_resolved_by_the_parent() {
        use taffy::prelude::{AlignItems, Position, Style, auto, length, percent};
        let parent = Style {
            align_items: AlignItems::CENTER,
            ..Style::default()
        };
        let image = Style {
            size: taffy::Size {
                width: percent(0.5),
                height: auto(),
            },
            margin: length(4.),
            aspect_ratio: Some(2.),
            ..Style::default()
        };
        let badge = Style {
            position: Position::Absolute,
            inset: taffy::Rect {
                top: length(4.),
                right: length(6.),
                left: auto(),
                bottom: auto(),
            },
            size: length(10.),
            ..Style::default()
        };
        let panel = View::taffy(
            parent,
            [
                (image, View::empty().key("image")),
                (badge, View::empty().key("badge")),
            ],
        );
        let frame = rect_f(0., 0., 200., 80.);
        assert_eq!(
            panel.section("image".into(), frame),
            Some(rect_f(4., 15., 100., 50.))
        );
        assert_eq!(
            panel.section("badge".into(), frame),
            Some(rect_f(184., 4., 10., 10.))
        );
    }

    #[test]
    fn flex_padding_and_borders_reduce_both_wrapping_width_and_arranged_content() {
        use taffy::prelude::{Style, length};
        let item = Style {
            padding: length(4.),
            border: length(2.),
            min_size: length(0.),
            ..Style::default()
        };
        let label = View::empty()
            .measured(|c| Size::new(120., if c.max_size().width < 90. { 40. } else { 20. }))
            .key("label");
        let panel = row().item(item, label).into_element();
        assert_eq!(panel.height_for(100.), 52.);
        assert_eq!(
            panel.section("label".into(), rect_f(8., 4., 100., 52.)),
            Some(rect_f(14., 10., 88., 40.))
        );
    }

    #[test]
    fn a_styled_row_uses_the_final_width_to_measure_wrapped_text() {
        use taffy::prelude::{Style, length};
        let style = || Style {
            min_size: length(0.),
            ..Style::default()
        };
        let paragraph = View::empty()
            .measured(|c| Size::new(120., if c.max_size().width < 100. { 40. } else { 20. }));
        let row = View::taffy(
            Style::default(),
            [
                (style(), paragraph),
                (style(), View::empty().sized(80., 12.)),
            ],
        );
        assert_eq!(
            row.measure(Constraints::new(Size::default(), Size::new(150., 300.))),
            Size::new(150., 40.)
        );
        assert_eq!(row.height_for(200.), 20.);
    }

    #[test]
    fn large_columns_measure_ordinary_items_once() {
        let visits = std::cell::Cell::new(0);
        let items = column()
            .gap(4.)
            .children((0..4096).map(|_| {
                Element::<u8>::empty().measured(|_| {
                    visits.set(visits.get() + 1);
                    Size::new(36., 16.)
                })
            }))
            .into_element();
        assert_eq!(items.height_for(240.), 4096. * 20. - 4.);
        assert_eq!(visits.get(), 4096);
    }

    #[test]
    fn nested_styled_flex_rows_only_probe_width_until_the_final_measurement() {
        use taffy::prelude::{Style, length};
        let visits = std::cell::Cell::new(0);
        let mut child = Element::<u8>::empty().measured(|c| {
            visits.set(visits.get() + 1);
            Size::new(256., if c.max_size().width < 1. { 40. } else { 20. })
        });
        for _ in 0..9 {
            let style = || Style {
                min_size: length(0.),
                ..Style::default()
            };
            child = Element::taffy(
                Style::default(),
                [
                    (style(), child),
                    (style(), Element::empty().sized(256., 8.)),
                ],
            );
        }
        assert_eq!(child.height_for(128.), 40.);
        assert!(visits.get() <= 10, "{} leaf measurements", visits.get());
    }

    #[test]
    fn nested_grid_cells_reuse_identical_intrinsic_measurements() {
        use taffy::prelude::{Display, Style, fr};
        let visits = std::cell::Cell::new(0);
        let mut child = Element::<u8>::empty().measured(|_| {
            visits.set(visits.get() + 1);
            Size::new(96., 20.)
        });
        for _ in 0..7 {
            let grid = Style {
                display: Display::Grid,
                grid_template_columns: vec![fr(1.)],
                ..Style::default()
            };
            child = Element::taffy(grid, [(Style::default(), child)]);
        }
        assert_eq!(child.height_for(128.), 20.);
        assert!(visits.get() <= 8, "{} leaf measurements", visits.get());
    }

    #[test]
    fn flow_alignment_and_justification_skip_collapsed_items_on_both_axes() {
        let cells = || {
            [
                View::empty().sized(40., 20.).key("first"),
                View::empty(),
                View::empty().sized(20., 30.).key("last"),
            ]
        };
        let frame = rect_f(18., 12., 120., 96.);
        let buttons = row()
            .align(Align::End)
            .justify(Justify::SpaceBetween)
            .gap(8.)
            .children(cells())
            .into_element();
        assert_eq!(
            buttons.section("first".into(), frame),
            Some(rect_f(18., 88., 40., 20.))
        );
        assert_eq!(
            buttons.section("last".into(), frame),
            Some(rect_f(118., 78., 20., 30.))
        );
        assert_eq!(
            buttons.measure(Constraints::new(Size::default(), Size::new(200., 200.))),
            Size::new(68., 30.)
        );

        let list = column()
            .align(Align::End)
            .justify(Justify::SpaceEvenly)
            .gap(4.)
            .children(cells())
            .into_element();
        assert_eq!(
            list.section("first".into(), frame),
            Some(rect_f(98., 26., 40., 20.))
        );
        assert_eq!(
            list.section("last".into(), frame),
            Some(rect_f(118., 64., 20., 30.))
        );
    }

    #[test]
    fn aligned_content_reflows_and_never_shrinks_past_the_parent() {
        let paragraph = View::empty()
            .measured(|c| Size::new(110., if c.max_size().width < 100. { 60. } else { 30. }))
            .key("paragraph")
            .align(Align::Stretch, Align::Center);
        let area = rect_f(12., 8., 80., 100.);
        assert_eq!(paragraph.height_for(80.), 60.);
        assert_eq!(
            paragraph.section("paragraph".into(), area),
            Some(rect_f(12., 28., 80., 60.))
        );
        let short = rect_f(12., 8., 80., 20.);
        assert_eq!(paragraph.section("paragraph".into(), short), Some(short));
        for (justify, x) in [
            (Justify::Center, 30.),
            (Justify::End, 60.),
            (Justify::SpaceBetween, 0.),
        ] {
            let button = row()
                .justify(justify)
                .child(View::empty().sized(40., 12.).key("one"))
                .into_element();
            assert_eq!(
                button.section("one".into(), rect_f(0., 0., 100., 20.)),
                Some(rect_f(x, 0., 40., 20.))
            );
        }
    }

    #[test]
    fn nested_shrinking_rows_defer_height_until_width_is_known() {
        let visits = std::cell::Cell::new(0);
        let mut child = Element::<u8>::empty().measured(|c| {
            visits.set(visits.get() + 1);
            Size::new(256., if c.max_size().width < 1. { 40. } else { 20. })
        });
        for _ in 0..10 {
            child = row()
                .child(column().align(Align::Center).child(child))
                .child(Element::empty().sized(256., 8.))
                .into_element();
        }
        assert_eq!(child.height_for(128.), 40.);
        assert!(visits.get() <= 11, "{} leaf measurements", visits.get());
    }

    #[test]
    fn narrow_row_remeasures_wrapping_content_and_centers_the_shorter_child() {
        let wrap = View::empty()
            .measured(|c| Size::new(120., if c.max_size().width >= 100. { 20. } else { 40. }));
        let children = [wrap, View::empty().sized(80., 20.)];
        let layout = FlowLayout {
            vertical: false,
            gap: 10.,
            align: Align::Center,
            justify: Justify::Start,
            styles: Vec::new(),
        };
        let (size, cells) = layout.arrange(
            Constraints::for_width(160.),
            children.len(),
            |i| children[i].can_measure_children(),
            |i, c| children[i].measure(c),
        );
        assert_eq!(size, Size::new(160., 40.));
        assert_eq!(
            cells,
            [rect_f(0., 0., 90., 40.), rect_f(100., 10., 60., 20.)]
        );
    }

    #[test]
    fn nested_builders_account_for_padding_gaps_and_collapsed_children() {
        fn pair() -> impl IntoElement<'static, u8> {
            row()
                .gap(4.)
                .children([View::empty().sized(30., 12.), View::empty().sized(20., 20.)])
        }
        let view = column()
            .padding(10.)
            .align(Align::Center)
            .gap(8.)
            .child(pair())
            .child(View::empty())
            .child(pair())
            .into_element();
        assert_eq!(
            view.measure(Constraints::new(Size::default(), Size::new(200., 200.))),
            Size::new(74., 68.)
        );
    }
}
