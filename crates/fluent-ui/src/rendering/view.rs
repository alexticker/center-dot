use super::{Command, Kind, Rect, Scope};
use crate::{
    draw::rect_f,
    layout::{self, Track},
    tokens,
};

pub(super) type Arrange = Box<dyn Fn(Rect, &mut [Rect])>;
pub(super) type Build<A> = Box<dyn FnMut(u64, &Scope) -> View<A>>;

pub(super) enum Slot<A> {
    Leaf(Leaf<A>),
    Collection {
        vertical: bool,
        gap: f32,
        keys: Box<dyn FnMut() -> Vec<u64>>,
        build: Build<A>,
    },
}

pub(super) struct Leaf<A> {
    pub command: Command<A>,
    pub read: Option<Box<dyn FnMut() -> String>>,
    pub state: Option<Box<dyn FnMut() -> Kind>>,
    pub radio_group: Option<(usize, String)>,
}

/// A declaration consumed by [super::Scene]. Each container keeps its child
/// layout functions. A keyed collection occupies one layout slot regardless
/// of the number of commands produced by its current children.
pub struct View<A> {
    pub(super) slots: Vec<Slot<A>>,
    pub(super) arrange: Arrange,
}

impl<A: 'static> View<A> {
    fn leaf(kind: Kind, label: String, action: Option<A>) -> Self {
        let command = Command {
            kind,
            area: Rect::default(),
            label,
            action,
            accent: false,
            secondary: false,
            size: tokens::BODY,
            description: None,
        };
        Self {
            slots: vec![Slot::Leaf(Leaf {
                command,
                read: None,
                state: None,
                radio_group: None,
            })],
            arrange: Box::new(|area, out| out[0] = area),
        }
    }

    pub fn button(label: impl Into<String>, action: A) -> Self {
        Self::leaf(Kind::Button, label.into(), Some(action))
    }
    pub fn hyperlink(label: impl Into<String>, action: A) -> Self {
        Self::leaf(Kind::Hyperlink, label.into(), Some(action))
    }

    /// None represents a mixed selection in a parent checkbox.
    pub fn checkbox(label: impl Into<String>, action: A, checked: impl Into<Option<bool>>) -> Self {
        Self::leaf(Kind::CheckBox(checked.into()), label.into(), Some(action))
    }

    /// Use [Self::radio_group] for arrow navigation and a selection container.
    pub fn radio(label: impl Into<String>, action: A, selected: bool) -> Self {
        Self::leaf(Kind::Radio(selected), label.into(), Some(action))
    }

    /// Stack radio buttons in equal-height rows. The host updates the selected
    /// value on activation or arrow navigation, just like a pointer selection.
    pub fn radio_group<const N: usize>(
        name: impl Into<String>,
        gap: f32,
        items: [Self; N],
    ) -> Self {
        assert!(N > 0, "a radio group requires at least one option");
        let mut group = Self::column(
            gap,
            items.map(|mut item| {
                let leaf = item.single();
                assert!(
                    matches!(leaf.command.kind, Kind::Radio(_)) && leaf.radio_group.is_none(),
                    "radio_group accepts radio buttons"
                );
                (Track::flex(1.), item)
            }),
        );
        let Slot::Leaf(first) = &mut group.slots[0] else {
            unreachable!()
        };
        first.radio_group = Some((N, name.into()));
        group
    }

    pub fn toggle(label: impl Into<String>, action: A, on: bool) -> Self {
        Self::toggle_with_labels(
            label,
            action,
            on,
            crate::ToggleLabels {
                on: "On",
                off: "Off",
            },
        )
    }

    pub fn toggle_with_labels(
        label: impl Into<String>,
        action: A,
        checked: bool,
        labels: crate::ToggleLabels<'static>,
    ) -> Self {
        Self::leaf(
            Kind::Toggle(checked, labels.on, labels.off),
            label.into(),
            Some(action),
        )
    }

    /// Bounds are inclusive. The allocated cell includes both thumb margins.
    pub fn slider(label: impl Into<String>, action: A, bounds: (i32, i32), value: i32) -> Self {
        let (lo, hi) = bounds;
        assert!(lo <= hi, "slider minimum exceeds maximum");
        Self::leaf(
            Kind::Slider(lo, hi, value.clamp(lo, hi)),
            label.into(),
            Some(action),
        )
    }

    /// Read-only percent complete. The action identifies the accessible label.
    pub fn progress(label: impl Into<String>, action: A, percent: i32) -> Self {
        Self::leaf(
            Kind::Progress(percent.clamp(0, 100)),
            label.into(),
            Some(action),
        )
    }
    pub fn progress_ring(label: impl Into<String>, action: A, percent: i32) -> Self {
        Self::leaf(
            Kind::ProgressRing(percent.clamp(0, 100)),
            label.into(),
            Some(action),
        )
    }
    pub fn text(label: impl Into<String>) -> Self {
        Self::leaf(Kind::Text, label.into(), None)
    }
    pub fn divider() -> Self {
        Self::leaf(Kind::Divider, String::new(), None)
    }
    pub fn spacer() -> Self {
        Self {
            slots: Vec::new(),
            arrange: Box::new(|_, _| {}),
        }
    }

    fn style(mut self, apply: fn(&mut Command<A>)) -> Self {
        self.slots = self
            .slots
            .into_iter()
            .map(|slot| match slot {
                Slot::Leaf(mut leaf) => {
                    apply(&mut leaf.command);
                    Slot::Leaf(leaf)
                }
                Slot::Collection {
                    vertical,
                    gap,
                    keys,
                    mut build,
                } => Slot::Collection {
                    vertical,
                    gap,
                    keys,
                    build: Box::new(move |key, scope| build(key, scope).style(apply)),
                },
            })
            .collect();
        self
    }

    /// Apply the accent style to all buttons, including newly inserted items.
    pub fn accent(self) -> Self {
        self.style(|command| {
            if matches!(command.kind, Kind::Button | Kind::DisabledButton) {
                command.accent = true;
            }
        })
    }

    pub fn caption(self) -> Self {
        self.style(|command| {
            if command.kind == Kind::Text {
                command.secondary = true;
                command.size = tokens::CAPTION;
            }
        })
    }

    /// Expose a text leaf with an automation action and a spoken prefix.
    pub fn accessible(mut self, action: A, name: impl Into<String>) -> Self {
        let leaf = self.single();
        assert_eq!(leaf.command.kind, Kind::Text);
        leaf.command.description = Some(name.into());
        leaf.command.action = Some(action);
        self
    }

    /// Follow one control's label or accessible name independently of its
    /// state. Read signals created by the runtime used to mount this view.
    pub fn bind_text(mut self, read: impl FnMut() -> String + 'static) -> Self {
        let leaf = self.single();
        assert_ne!(leaf.command.kind, Kind::Divider);
        leaf.read = Some(Box::new(read));
        self
    }

    fn single(&mut self) -> &mut Leaf<A> {
        let [Slot::Leaf(leaf)] = self.slots.as_mut_slice() else {
            panic!("a property requires exactly one control");
        };
        leaf
    }

    /// Set the initial enabled state of a push button. A disabled button
    /// remains in the accessibility tree and is skipped by keyboard navigation.
    pub fn enabled(mut self, enabled: bool) -> Self {
        let leaf = self.single();
        leaf.command.kind = leaf.command.kind.with_enabled(enabled);
        self
    }

    pub fn bind_enabled(mut self, mut read: impl FnMut() -> bool + 'static) -> Self {
        let leaf = self.single();
        let kind = leaf.command.kind;
        assert!(
            matches!(kind, Kind::Button | Kind::DisabledButton),
            "bind_enabled requires a button"
        );
        leaf.state = Some(Box::new(move || kind.with_enabled(read())));
        self
    }

    /// Bind a checkbox, radio button or switch. For mixed selections use [Self::bind_check_state].
    pub fn bind_checked(mut self, mut read: impl FnMut() -> bool + 'static) -> Self {
        let leaf = self.single();
        leaf.state = Some(match leaf.command.kind {
            Kind::CheckBox(_) => Box::new(move || Kind::CheckBox(Some(read()))),
            Kind::Radio(_) => Box::new(move || Kind::Radio(read())),
            Kind::Toggle(_, on, off) => Box::new(move || Kind::Toggle(read(), on, off)),
            _ => panic!("bind_checked requires a checkbox, radio button or switch"),
        });
        self
    }

    pub fn bind_check_state(mut self, mut read: impl FnMut() -> Option<bool> + 'static) -> Self {
        let leaf = self.single();
        assert!(
            matches!(leaf.command.kind, Kind::CheckBox(_)),
            "bind_check_state requires a checkbox"
        );
        leaf.state = Some(Box::new(move || Kind::CheckBox(read())));
        self
    }

    /// Clamp to the same range used for painting, keyboard input and automation.
    pub fn bind_value(mut self, mut read: impl FnMut() -> i32 + 'static) -> Self {
        let leaf = self.single();
        leaf.state = Some(match leaf.command.kind {
            Kind::Slider(lo, hi, _) => Box::new(move || Kind::Slider(lo, hi, read().clamp(lo, hi))),
            Kind::Progress(_) => Box::new(move || Kind::Progress(read().clamp(0, 100))),
            Kind::ProgressRing(_) => Box::new(move || Kind::ProgressRing(read().clamp(0, 100))),
            _ => panic!("bind_value requires a slider, progress bar or ring"),
        });
        self
    }

    /// Left, top, right and bottom in DIPs. Children stay inside small areas.
    pub fn inset(mut self, [left, top, right, bottom]: [f32; 4]) -> Self {
        let child = self.arrange;
        self.arrange = Box::new(move |area, out| {
            let x = (area.left + left.max(0.)).min(area.right);
            let y = (area.top + top.max(0.)).min(area.bottom);
            child(
                rect_f(
                    x,
                    y,
                    (area.right - right.max(0.) - x).max(0.),
                    (area.bottom - bottom.max(0.) - y).max(0.),
                ),
                out,
            );
        });
        self
    }

    pub fn row<const N: usize>(gap: f32, children: [(Track, Self); N]) -> Self {
        Self::group(gap, children, layout::row)
    }
    pub fn column<const N: usize>(gap: f32, children: [(Track, Self); N]) -> Self {
        Self::group(gap, children, layout::column)
    }

    /// Bind a vertical stack of equal-height children to an ordered set of IDs.
    /// Each distinct ID owns a [Scope] and a subtree. Reordering preserves
    /// bindings and focus on visible controls. Removing an ID on a prepared
    /// frame drops its scope. Reinserting it later mounts a fresh subtree.
    ///
    /// Only `keys` is tracked. `build` runs once per mount, so bind properties
    /// inside it for changes that keep the ID. Use stable model IDs that
    /// survive reordering. Duplicate IDs in one collection panic at preparation.
    /// All children are mounted. For very long lists use the virtualized controls.
    ///
    /// ```
    /// use fluent_ui::{rendering::View, testing::TestApp};
    /// let (mut app, order) = TestApp::with_state(160., 72., |rt| {
    ///     let order = rt.signal(vec![10, 20]);
    ///     let keys = order.clone();
    ///     let list = View::keyed_column(8., move || keys.get(), |id, _scope| {
    ///         View::button(format!("Item {id}"), id)
    ///     });
    ///     (list, order)
    /// });
    /// let first = app.tab();
    /// order.set(vec![20, 10]);
    /// assert!(app.refresh());
    /// assert_eq!(app.node_at(1), first);
    /// assert_eq!(app.enter(), Some(10));
    /// assert_eq!(app.click(16., 16.), Some(20));
    /// ```
    pub fn keyed_column(
        gap: f32,
        keys: impl FnMut() -> Vec<u64> + 'static,
        build: impl FnMut(u64, &Scope) -> Self + 'static,
    ) -> Self {
        Self::collection(true, gap, Box::new(keys), Box::new(build))
    }

    /// Equal-width horizontal counterpart of [Self::keyed_column].
    pub fn keyed_row(
        gap: f32,
        keys: impl FnMut() -> Vec<u64> + 'static,
        build: impl FnMut(u64, &Scope) -> Self + 'static,
    ) -> Self {
        Self::collection(false, gap, Box::new(keys), Box::new(build))
    }

    fn collection(
        vertical: bool,
        gap: f32,
        keys: Box<dyn FnMut() -> Vec<u64>>,
        build: Build<A>,
    ) -> Self {
        Self {
            slots: vec![Slot::Collection {
                vertical,
                gap,
                keys,
                build,
            }],
            arrange: Box::new(|area, out| out[0] = area),
        }
    }

    fn group<const N: usize>(
        gap: f32,
        children: [(Track, Self); N],
        split: fn(Rect, f32, [Track; N]) -> [Rect; N],
    ) -> Self {
        let tracks = children.each_ref().map(|(track, _)| *track);
        let mut slots = Vec::new();
        let plans = children.map(|(_, child)| {
            let start = slots.len();
            slots.extend(child.slots);
            (start..slots.len(), child.arrange)
        });
        let arrange = Box::new(move |area, cells: &mut [Rect]| {
            for ((range, arrange), cell) in plans.iter().zip(split(area, gap, tracks)) {
                arrange(cell, &mut cells[range.clone()]);
            }
        });
        Self { slots, arrange }
    }
}
