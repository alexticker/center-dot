//! Live control detail pages. The host owns navigation and scrolling.
mod advanced;
mod catalog;
#[cfg(test)]
mod compile;
mod preview;
mod source;

use super::{Action, Env, View};
pub(super) use catalog::Example;
use mica_core::{
    draw::*, reactive::Signal, text::NumberEdit, text::SearchBox, uia::Kind, window::Event,
};
use mica_fluent::{picker::Channel, picker::PickerColor, picker::Spectrum, widget};
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Family {
    Basic,
    Collections,
    Navigation,
    Feedback,
    Settings,
}

pub(super) struct Sample {
    pub title: &'static str,
    pub description: &'static str,
    pub family: Family,
    pub icon: &'static str,
    pub kind: Example,
    heading: &'static str,
    code: &'static str,
}

pub(super) const SAMPLES: &[Sample] = catalog::ITEMS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Command {
    Description,
    Result,
    Add,
    Reset,
    Toggle,
    Part(usize),
    Choice(usize),
    Expand,
    Dismiss,
    Menu,
    Field,
    Query,
    ClearQuery,
    Match(usize),
    Slider,
    Color,
    Hue,
    Indicator,
    Busy,
    Source,
    Code,
    Copy,
}

const PERCENT: (i32, i32) = (0, 100);

pub(super) struct Demo {
    advanced: advanced::Advanced,
    page: Option<usize>,
    focus: Option<Command>,
    next_focus: Option<Command>,
    opened: bool,
    copied: Option<bool>,
    count: u32,
    clicks: Option<Signal<u32>>,
    checked: bool,
    parts: [bool; 2],
    check_selection: Option<Signal<[bool; 2]>>,
    selected: usize,
    applied: Option<usize>,
    expanded: bool,
    dismissed: bool,
    value: i32,
    edit: Option<NumberEdit>,
    query: SearchBox,
    color: PickerColor,
    spectrum: Spectrum,
    busy: Option<Instant>,
}

impl Default for Demo {
    fn default() -> Self {
        Self {
            advanced: advanced::Advanced::default(),
            page: None,
            focus: None,
            next_focus: None,
            opened: false,
            copied: None,
            count: 0,
            clicks: None,
            checked: true,
            parts: [true, false],
            check_selection: None,
            selected: 0,
            applied: None,
            expanded: true,
            dismissed: false,
            value: 45,
            edit: None,
            query: SearchBox::default(),
            color: PickerColor::from_argb(0xff0067c0),
            spectrum: Spectrum::default(),
            busy: None,
        }
    }
}

impl Demo {
    pub(super) fn reset_page(&mut self) {
        *self = Self::default();
    }
    fn select_page(&mut self, index: usize) {
        if self.page == Some(index) {
            return;
        }
        self.reset_page();
        self.page = Some(index);
        match SAMPLES[index].kind {
            Example::InfoBadge => self.count = 3,
            Example::HyperlinkButton | Example::ToggleButton => self.checked = false,
            Example::ComboBox | Example::Segmented => self.selected = 1,
            Example::RatingControl | Example::BreadcrumbBar => self.selected = 2,
            _ => {}
        }
    }

    #[cfg(test)]
    fn height(&mut self, index: usize, width: f32) -> f32 {
        self.show(&crate::test_context(width), index)
            .height_for(width)
    }

    pub(super) fn apply_focus(&mut self, ctx: &mut mica_core::window::Context<super::Gallery>) {
        if let Some(next) = self.next_focus.take() {
            ctx.input.focus_action(Action::Demo(next));
        }
        self.advanced.apply(ctx);
    }
    pub(super) fn show(&mut self, env: &Env, index: usize) -> View<'_> {
        self.select_page(index);
        self.focus = match env.focus {
            Some(Action::Demo(c)) => Some(c),
            _ => None,
        };
        let sample = &SAMPLES[index];
        let source = source::show(sample.code, self.opened, self.copied);
        let example = View::stack(
            0.,
            [
                self.preview(env, sample.kind).inset([24., 0., 0., 0.]),
                source,
            ],
        );
        View::stack(
            12.,
            [
                widget::caption(sample.description, 14., env.pal.text_primary)
                    .passive(
                        Action::Demo(Command::Description),
                        sample.description,
                        Kind::Label,
                    )
                    .sized(0., 24.),
                View::visual(move |s, r| {
                    draw_text(
                        s.rt,
                        s.dw,
                        sample.heading,
                        r,
                        14.,
                        WEIGHT_SEMIBOLD,
                        s.pal.text_primary,
                        ALIGN_LEFT,
                    )
                })
                .sized(0., 24.),
                View::overlay([
                    View::visual(move |s, r| {
                        fill_rounded_rect(s.rt, r, 8., s.pal.window_bg);
                        stroke_rounded_rect(
                            s.rt,
                            rect_f(
                                r.left + 0.5,
                                r.top + 0.5,
                                r.right - r.left - 1.,
                                r.bottom - r.top - 1.,
                            ),
                            7.5,
                            1.,
                            s.pal.surface_border,
                        );
                    }),
                    example,
                ]),
            ],
        )
    }

    pub(super) fn editing(&self) -> bool {
        self.focus == Some(Command::Query)
            || self.edit.is_some()
            || (self.focus == Some(Command::Field) && self.current() == Some(Example::TextBox))
    }

    pub(super) fn event(&mut self, e: Event<Action>) -> bool {
        use Action::Demo as Act;
        use Command::*;
        if let Some(used) = self.advanced_event(&e) {
            return used;
        }
        match e {
            Event::Activate(Act(command)) => self.activate(command),
            Event::Set(Act(Slider | Field), v) => {
                self.edit = None;
                self.value = v.clamp(PERCENT.0, PERCENT.1);
            }
            Event::Set(Act(Hue), v) => self.color.set_channel(Channel::Hue, v),
            Event::Point(Act(Color), x, y) => self.color.spectrum(x, y),
            Event::Text(Act(Query), text) => self.query.set_text(&text),
            Event::TextSelection(Act(Query), selection) => self.query.set_selection(selection),
            Event::Focus(Some(Act(c))) => {
                self.next_focus = None;
                self.focus = Some(c);
                self.finish_number(true);
                if c == Field {
                    self.edit = Some(NumberEdit::new(self.value));
                }
            }
            Event::Focus(_) | Event::Blur => {
                self.next_focus = None;
                self.focus = None;
                self.finish_number(true);
                return false;
            }
            Event::PlaceCaret {
                action: Act(Query),
                x,
                extend,
                ..
            } => return self.query.place_caret(x, extend),
            Event::PlaceCaret {
                action: Act(Field),
                x,
                extend,
                ..
            } => {
                return self
                    .edit
                    .as_mut()
                    .is_some_and(|edit| edit.place_caret(x, extend));
            }
            Event::Composition(event) if self.focus == Some(Query) => {
                self.query.composition(&event);
            }
            Event::Composition(event) => {
                let Some(edit) = &mut self.edit else {
                    return false;
                };
                edit.composition(&event, PERCENT);
            }
            Event::Character(ch) if self.focus == Some(Query) => self.query.insert(ch),
            Event::Character(ch) => {
                let Some(edit) = &mut self.edit else {
                    return false;
                };
                edit.character(ch, PERCENT);
            }
            Event::Key { code, ctrl, shift } => return self.key(code, ctrl, shift),
            _ => return false,
        }
        true
    }

    fn finish_number(&mut self, save: bool) {
        if let Some(edit) = self.edit.take() {
            self.value = edit.finish(self.value, PERCENT, save);
        }
    }

    fn activate(&mut self, c: Command) {
        use Command::*;
        let kind = self.page.map(|i| SAMPLES[i].kind);
        if c != Field {
            self.finish_number(true);
        }
        match c {
            Source => {
                self.opened = !self.opened;
                self.copied = None;
            }
            Copy => {
                if let Some(i) = self.page
                    && self.opened
                {
                    self.copied = Some(source::copy(SAMPLES[i].code));
                }
            }
            Add if kind == Some(Example::SplitButton) => self.applied = Some(self.selected),
            Add | Reset => {
                let update = |n: &mut u32| *n = if c == Add { n.saturating_add(1) } else { 0 };
                if let Some(clicks) = &self.clicks {
                    clicks.update(update);
                } else {
                    update(&mut self.count);
                }
            }
            Expand => self.expanded = !self.expanded,
            Toggle
                if self
                    .page
                    .is_some_and(|i| SAMPLES[i].kind == Example::CheckBox) =>
            {
                self.parts = [self.parts != [true, true]; 2]
            }
            Toggle if kind == Some(Example::ToggleButton) && self.dismissed => {}
            Toggle => self.checked = !self.checked,
            Part(i) => self.parts[i] = !self.parts[i],
            Choice(i) if kind == Some(Example::CommandBar) => self.applied = Some(i),
            Choice(i)
                if matches!(kind, Some(Example::DropDownButton | Example::SplitButton))
                    && i >= 3 => {}
            Choice(i) => {
                self.selected = i;
                self.dismissed = false;
            }
            Dismiss => self.dismissed = !self.dismissed,
            Field => {
                self.edit = Some(NumberEdit::new(self.value));
                self.request_focus(Field);
            }
            Query | ClearQuery => {
                if c == ClearQuery {
                    self.query.set_text("");
                }
                self.request_focus(Query);
            }
            Color => self.request_focus(Color),
            Busy => {
                self.busy = if self.busy.is_some() {
                    None
                } else {
                    Some(Instant::now())
                }
            }
            Description | Result | Indicator | Slider | Menu | Match(_) | Hue | Code => {}
        }
        if matches!(c, Toggle | Part(_))
            && let Some(selection) = &self.check_selection
        {
            selection.set(self.parts);
        }
    }

    fn request_focus(&mut self, target: Command) {
        self.focus = Some(target);
        self.next_focus = Some(target);
    }

    fn key(&mut self, code: u32, ctrl: bool, shift: bool) -> bool {
        if self.focus == Some(Command::Query) {
            if code == 27 {
                self.query.set_text("");
                return true;
            }
            return self.query.key_modifiers(code, ctrl, shift);
        }
        if let Some(edit) = &mut self.edit {
            let result = edit.handle_key_modifiers(code, ctrl, shift, self.value, PERCENT);
            return result.dispatch(|save| self.finish_number(save));
        }
        if self.focus == Some(Command::Color) && (37..=40).contains(&code) {
            let channel = if matches!(code, 37 | 39) {
                Channel::Saturation
            } else {
                Channel::Value
            };
            let step = if matches!(code, 37 | 40) { -1 } else { 1 };
            self.color
                .set_channel(channel, self.color.channel(channel) + step);
            return true;
        }
        let (Some(i), Some(Command::Choice(item))) = (self.page, self.focus) else {
            return false;
        };
        use Example::*;
        // Slider, combo and segmented controls have built-in keyboard handling.
        let (total, columns) = match SAMPLES[i].kind {
            GridView => (6, 3),
            RadioButtons | ListView => (3, 1),
            TreeView if self.expanded => (3, 1),
            RatingControl => (5, 5),
            TabView => (3, 3),
            InfoBar => (4, 4),
            _ => return false,
        };
        let next = match code {
            36 => 0,
            35 => total - 1,
            37 if columns > 1 => item.saturating_sub(1),
            39 if columns > 1 => (item + 1).min(total - 1),
            38 if total > columns => item.saturating_sub(columns),
            40 if total > columns => (item + columns).min(total - 1),
            _ => return false,
        };
        let target = Command::Choice(next);
        self.activate(target);
        self.request_focus(target);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Action::Demo as Act;
    use Command::*;

    fn page(kind: Example) -> usize {
        SAMPLES
            .iter()
            .position(|sample| sample.kind == kind)
            .unwrap()
    }

    fn key(code: u32) -> Event<Action> {
        Event::Key {
            code,
            ctrl: false,
            shift: false,
        }
    }

    #[test]
    fn command_samples_keep_their_indexes_and_only_commit_explicit_actions() {
        let mut demo = Demo::default();
        for (i, kind) in [
            Example::ToggleButton,
            Example::DropDownButton,
            Example::SplitButton,
            Example::CommandBar,
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(page(kind), 24 + i);
        }
        demo.select_page(24);
        demo.event(Event::Activate(Act(Toggle)));
        assert!(demo.checked);
        demo.event(Event::Activate(Act(Dismiss)));
        demo.event(Event::Activate(Act(Toggle)));
        assert!(demo.checked);
        demo.select_page(25);
        demo.event(Event::Activate(Act(Choice(2))));
        demo.event(Event::Activate(Act(Choice(3))));
        assert_eq!(demo.selected, 2);
        demo.select_page(26);
        demo.event(Event::Activate(Act(Choice(1))));
        assert!(demo.applied.is_none());
        demo.event(Event::Activate(Act(Add)));
        demo.event(Event::Activate(Act(Choice(2))));
        assert_eq!(demo.applied, Some(1));
        demo.select_page(27);
        assert!(demo.applied.is_none());
        demo.event(Event::Activate(Act(Choice(4))));
        assert_eq!(demo.applied, Some(4));
    }

    #[test]
    fn disclosure_fits_minimum_width_and_resets_on_navigation() {
        let mut demo = Demo::default();
        for (i, sample) in SAMPLES.iter().enumerate() {
            demo.select_page(i);
            assert!(!demo.opened);
            let base = demo.height(i, 470.);
            assert!(demo.event(Event::Activate(Act(Source))));
            assert!(demo.height(i, 470.) > base);
            // 56 columns of 13 DIP Consolas fit between the two code insets.
            assert!(
                sample.code.lines().all(|line| line.chars().count() <= 56),
                "{}",
                sample.title
            );
        }
        demo.reset_page();
        assert!(!demo.opened);
        let i = page(Example::SettingsExpander);
        demo.select_page(i);
        let expanded = demo.height(i, 470.);
        demo.event(Event::Activate(Act(Expand)));
        assert_eq!(
            expanded - demo.height(i, 470.),
            2. * (mica_fluent::ROW + 1.)
        );
    }

    #[test]
    fn query_is_separate_from_the_window_search_and_number_editor() {
        let mut demo = Demo::default();
        demo.select_page(page(Example::SearchBox));
        assert!(!demo.event(Event::Text(Action::Search, "window".into())));
        assert!(demo.event(Event::Text(Act(Query), "mu".into())));
        demo.event(Event::Activate(Act(Query)));
        demo.event(Event::Character('s'));
        assert_eq!(demo.query.text(), "mus");
        demo.event(Event::Focus(None));
        assert!(!demo.event(Event::Character('x')));
        assert_eq!(demo.query.text(), "mus");
        demo.event(Event::Activate(Act(ClearQuery)));
        assert_eq!(demo.query.text(), "");
        demo.select_page(page(Example::NumberBox));
        demo.event(Event::Set(Act(Field), 110));
        assert_eq!(demo.value, 100);
        demo.event(Event::Focus(Some(Act(Field))));
        demo.event(Event::Character('5'));
        assert!(demo.event(key(27)));
        assert_eq!(demo.value, 100);
        demo.event(Event::Activate(Act(Field)));
        demo.event(Event::Character('7'));
        assert!(!demo.event(key(9)));
        assert_eq!(demo.value, 7);
    }

    #[test]
    fn inline_composition_is_transient_and_uses_the_focused_editor() {
        use mica_core::{
            text::Composition::Cancel, text::Composition::Commit, text::Composition::Update,
        };
        let mut demo = Demo::default();
        demo.select_page(page(Example::SearchBox));
        demo.event(Event::Activate(Act(Query)));
        let preedit = || {
            Event::Composition(Update {
                text: "han".into(),
                caret: 3,
            })
        };
        assert!(demo.event(preedit()));
        assert_eq!(demo.query.text(), "");
        assert!(demo.query.composing());
        demo.event(Event::Composition(Cancel));
        assert!(!demo.query.composing());
        demo.event(preedit());
        demo.event(Event::Composition(Commit("汉😀".into())));
        demo.event(Event::Key {
            code: 37,
            ctrl: false,
            shift: true,
        });
        demo.event(Event::Character('字'));
        assert_eq!(demo.query.text(), "汉字");
        demo.event(Event::Key {
            code: 90,
            ctrl: true,
            shift: false,
        });
        assert_eq!(demo.query.text(), "汉😀");
        demo.select_page(page(Example::NumberBox));
        demo.event(Event::Activate(Act(Field)));
        demo.event(preedit());
        demo.event(Event::Composition(Commit("汉".into())));
        assert_eq!(demo.edit.as_ref().unwrap().text(), "45");
        demo.event(Event::Composition(Commit("80".into())));
        demo.event(key(13));
        assert_eq!(demo.value, 80);
        assert!(!demo.event(preedit()));
    }

    #[test]
    fn grouped_controls_and_collection_navigation_keep_selection() {
        let mut demo = Demo::default();
        demo.select_page(page(Example::CheckBox));
        demo.event(Event::Activate(Act(Toggle)));
        assert_eq!(demo.parts, [true, true]);
        demo.event(Event::Activate(Act(Part(1))));
        assert_eq!(demo.parts, [true, false]);
        demo.select_page(page(Example::GridView));
        demo.event(Event::Focus(Some(Act(Choice(1)))));
        demo.event(key(40));
        assert_eq!(demo.next_focus, Some(Choice(4)));
        assert_eq!(demo.selected, 4);
        demo.event(key(35));
        assert_eq!(demo.selected, 5);
        demo.select_page(page(Example::RatingControl));
        assert_eq!(demo.selected, 2);
        assert!(demo.next_focus.is_none());
    }
}
