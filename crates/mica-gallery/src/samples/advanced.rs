//! Data and command handling for the interactive editor and virtualized samples.
use super::{
    Action::{self, Demo as Act},
    Command::*,
    Demo, Env, Example, Kind, SAMPLES, View,
};
use crate::Gallery;
use mica_core::{
    ItemsRepeater, Key, layout::Align, layout::Track, prelude::IntoElement, prelude::column,
    prelude::row, text::TextEdit, window::Context, window::Event,
};
use mica_fluent::{
    AutoSuggestBox, SuggestionKey, SuggestionStatus, TeachingTip, prelude::button,
    prelude::checkbox, widget,
};

const INBOX: Key = Key("messages", 0);
const START: usize = 1_000_000;

pub(super) struct Advanced {
    notes: TextEdit,
    suggest: AutoSuggestBox,
    request: bool,
    fail_next: bool,
    rows: ItemsRepeater,
    first: usize,
    selected: usize,
    grid: bool,
    compact: bool,
}

impl Default for Advanced {
    fn default() -> Self {
        Self {
            notes: TextEdit::multiline("Project notes\nReview the layout\nShare feedback"),
            suggest: AutoSuggestBox::default(),
            request: false,
            fail_next: false,
            rows: ItemsRepeater::new(START, 42.),
            first: START,
            selected: START,
            grid: false,
            compact: false,
        }
    }
}

impl Advanced {
    pub(super) fn apply(&mut self, ctx: &Context<Gallery>) {
        // On pointer-down the host clears focus before dispatching the
        // chosen item on release. Keep that row alive until the click ends.
        let editing = matches!(ctx.input.focus, Some(Act(Query | Match(_))));
        let choosing = ctx.input.captured() && matches!(ctx.input.hover, Some(Act(Match(_))));
        if !(editing || choosing) && self.suggest.status() != SuggestionStatus::Closed {
            self.suggest.dismiss();
            self.request = false;
        }
        if !std::mem::take(&mut self.request) {
            return;
        }
        let wake = ctx.input.repaint_notifier();
        let fail = std::mem::take(&mut self.fail_next);
        self.suggest.start(
            move || {
                if let Some(wake) = &wake {
                    wake()
                }
            },
            move |query, cancel| {
                if fail {
                    return Err("Offline".to_owned());
                }
                let q = query.to_lowercase();
                let titles = SAMPLES
                    .iter()
                    .take_while(|_| !cancel.is_cancelled())
                    .filter(|s| s.title.to_lowercase().contains(&q))
                    .map(|s| s.title.to_owned())
                    .collect();
                Ok(titles)
            },
        );
    }

    pub(super) fn preview(&mut self, env: &Env, kind: Example) -> View<'_> {
        let ink = env.pal.text_secondary;
        match kind {
            Example::TextBox => {
                let rows = self.notes.text().split('\n').count();
                let count = format!(
                    "{rows} lines · {} characters",
                    self.notes.text().chars().count()
                );
                View::stack(
                    12.,
                    [
                        widget::text_box(Act(Field), "Notes", &self.notes).sized(0., 112.),
                        View::row(
                            16.,
                            [
                                (
                                    Track::fixed(118.),
                                    checkbox("Read only")
                                        .checked(self.notes.is_read_only())
                                        .on_change(Act(Toggle)),
                                ),
                                (
                                    Track::flex(1.),
                                    widget::caption(count.clone(), 12., ink).passive(
                                        Act(Result),
                                        count,
                                        Kind::Label,
                                    ),
                                ),
                            ],
                        )
                        .sized(0., 32.),
                    ],
                )
            }
            Example::AutoSuggestBox => {
                self.suggest.poll();
                let value = if self.suggest.query.text().is_empty() {
                    "Try “button” or “view”"
                } else {
                    self.suggest.query.text()
                };
                View::stack(
                    12.,
                    [
                        widget::auto_suggest_box(
                            Act(Query),
                            Act(ClearQuery),
                            "Find a control",
                            &self.suggest,
                            |i| Act(Match(i)),
                        )
                        .sized(344., 32.)
                        .align(Align::Start, Align::Stretch),
                        widget::caption(value.to_owned(), 14., ink)
                            .passive(Act(Result), value, Kind::Label)
                            .sized(0., 28.),
                        checkbox("Simulate a failed search")
                            .checked(self.fail_next)
                            .on_change(Act(Toggle))
                            .sized(240., 32.)
                            .align(Align::Start, Align::Stretch),
                    ],
                )
            }
            Example::ItemsRepeater => {
                let start = self.first;
                let selected = self.selected;
                let grid = self.grid;
                let mode = if grid { "List" } else { "Grid" };
                let menu = row()
                    .gap(8.)
                    .child(button("Insert").on_click(Act(Add)))
                    .child(button("Remove").on_click(Act(Reset)))
                    .child(button("Last").on_click(Act(Expand)))
                    .child(button(mode).on_click(Act(Toggle)))
                    .into_element();
                View::stack(
                    16.,
                    [
                        menu.sized(0., 32.),
                        View::items_repeater(
                            INBOX,
                            "Messages",
                            &mut self.rows,
                            move |i| (start + i) as u64,
                            move |i| {
                                let id = start + i;
                                let title = if id < START {
                                    format!("New message {}", START - id)
                                } else {
                                    format!("Message {}", id - START + 1)
                                };
                                let height = if id.is_multiple_of(3) { 52. } else { 36. };
                                widget::list_row(title, Act(Choice(id)), id == selected)
                                    .sized(180., height)
                                    .inset([0., 0., 6., 2.])
                            },
                        )
                        .sized(0., 204.),
                    ],
                )
            }
            Example::TeachingTip => {
                let pitch = if self.compact { 22. } else { 32. };
                let tip = TeachingTip {
                    trigger: ("Show tip", Act(Menu)),
                    title: if self.compact {
                        "Standard view"
                    } else {
                        "Compact view"
                    },
                    message: if self.compact {
                        "Give each row more room."
                    } else {
                        "Fit more rows into the list."
                    },
                    action: Some(("Try it", Act(Toggle))),
                    close: ("Close", Act(Dismiss)),
                };
                let examples = ["Documents", "Pictures"]
                    .map(|label| widget::caption(label, 14., ink).sized(122., pitch));
                let status = if self.compact { "Compact" } else { "Standard" };
                View::row(
                    28.,
                    [
                        (
                            Track::fixed(116.),
                            widget::teaching_tip(tip).inset([0., 16., 0., 16.]),
                        ),
                        (
                            Track::flex(1.),
                            column().children(examples).into_element().passive(
                                Act(Result),
                                status,
                                Kind::Label,
                            ),
                        ),
                    ],
                )
                .sized(0., 64.)
            }
            _ => unreachable!(),
        }
        .inset([0., 24., 24., 24.])
    }

    fn choose(&mut self, i: usize) {
        if self.suggest.status() == SuggestionStatus::Failed {
            self.request = true;
        } else {
            self.suggest.choose(i);
        }
    }
    fn change_front(&mut self, add: bool) {
        let mut count = self.rows.len();
        if add && self.first > 0 {
            self.first -= 1;
            count += 1;
        } else if !add && count > 1 {
            self.first += 1;
            count -= 1;
            self.selected = self.selected.max(self.first);
        } else {
            return;
        }
        let first = self.first;
        self.rows
            .remap(count, |key| (key as usize).checked_sub(first));
    }
}

impl Demo {
    pub(super) fn current(&self) -> Option<Example> {
        self.page.map(|i| SAMPLES[i].kind)
    }

    pub(super) fn advanced_event(&mut self, event: &Event<Action>) -> Option<bool> {
        match self.current()? {
            Example::TextBox => self.notes_event(event),
            Example::AutoSuggestBox => self.suggest_event(event),
            Example::TeachingTip => match event {
                Event::Activate(Act(Toggle)) => {
                    self.advanced.compact = !self.advanced.compact;
                    Some(true)
                }
                Event::Activate(Act(Dismiss)) => Some(true),
                _ => None,
            },
            Example::ItemsRepeater => {
                let data = &mut self.advanced;
                let next = match event {
                    Event::Activate(Act(Add | Reset)) => {
                        data.change_front(matches!(event, Event::Activate(Act(Add))));
                        return Some(true);
                    }
                    Event::Activate(Act(Toggle)) => {
                        data.grid = !data.grid;
                        data.rows.set_columns(if data.grid { 2 } else { 1 });
                        return Some(true);
                    }
                    Event::Realize(INBOX, index) => return Some(data.rows.reveal(*index)),
                    Event::Activate(Act(Choice(id))) => id.checked_sub(data.first)?,
                    Event::Activate(Act(Expand)) => data.rows.len() - 1,
                    Event::Key { code, .. } => {
                        let Some(Choice(id)) = self.focus else {
                            return None;
                        };
                        data.rows.navigate(id.saturating_sub(data.first), *code)?
                    }
                    _ => return None,
                };
                if !data.rows.reveal(next) {
                    return Some(false);
                }
                let id = data.first + next;
                data.selected = id;
                self.request_focus(Choice(id));
                Some(true)
            }
            _ => None,
        }
    }

    fn notes_event(&mut self, event: &Event<Action>) -> Option<bool> {
        let editor = &mut self.advanced.notes;
        match event {
            Event::Activate(Act(Field)) => self.request_focus(Field),
            Event::Focus(Some(Act(Field))) => {
                self.focus = Some(Field);
                self.next_focus = None;
            }
            Event::Activate(Act(Toggle)) => editor.set_read_only(!editor.is_read_only()),
            Event::PlaceCaret {
                action: Act(Field),
                x,
                y,
                extend,
            } => return Some(editor.place_caret_at(*x, *y, *extend)),
            Event::Text(Act(Field), value) => {
                if !editor.is_read_only() {
                    editor.set_text(value);
                }
            }
            Event::TextSelection(Act(Field), range) => editor.set_selection(range.clone()),
            _ if self.focus != Some(Field) => return None,
            Event::Key { code, ctrl, shift } => {
                return Some(editor.key_modifiers(*code, *ctrl, *shift));
            }
            Event::Composition(composition) => {
                editor.composition(composition);
            }
            Event::Character(c) if !c.is_control() => {
                editor.insert(c.encode_utf8(&mut [0; 4]));
            }
            _ => return None,
        }
        Some(true)
    }

    fn suggest_event(&mut self, event: &Event<Action>) -> Option<bool> {
        let data = &mut self.advanced;
        match event {
            Event::Activate(Act(Toggle)) => data.fail_next = !data.fail_next,
            Event::Activate(Act(Match(i))) => {
                data.choose(*i);
                self.request_focus(Query);
            }
            Event::Activate(Act(Query | ClearQuery)) => {
                if matches!(event, Event::Activate(Act(ClearQuery))) {
                    data.suggest.query.set_text("");
                    data.suggest.dismiss();
                } else {
                    data.request = !data.suggest.query.text().is_empty();
                }
                self.request_focus(Query);
            }
            Event::Text(Act(Query), value) => {
                data.suggest.query.set_text(value);
                data.request = true;
                self.request_focus(Query);
            }
            Event::TextSelection(Act(Query), range) => {
                data.suggest.query.set_selection(range.clone())
            }
            Event::Focus(Some(Act(Match(_) | Query))) => return None,
            Event::Focus(Some(_)) | Event::Blur => {
                data.suggest.dismiss();
                data.request = false;
                return None;
            }
            Event::PlaceCaret {
                action: Act(Query),
                x,
                extend,
                ..
            } => return Some(data.suggest.query.place_caret(*x, *extend)),
            _ if self.focus != Some(Query) => return None,
            Event::Composition(c) => data.request = data.suggest.query.composition(c),
            Event::Character(ch) if !ch.is_control() => {
                data.suggest.query.insert(*ch);
                data.request = true;
            }
            Event::Key { code, ctrl, shift } => match data.suggest.key(*code) {
                SuggestionKey::Retry => data.request = true,
                SuggestionKey::Pass => {
                    let old = data.suggest.query.text().to_owned();
                    let used = data.suggest.query.key_modifiers(*code, *ctrl, *shift);
                    data.request = old != data.suggest.query.text();
                    return Some(used);
                }
                SuggestionKey::Handled | SuggestionKey::Chosen(_) => {}
            },
            _ => return None,
        }
        Some(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Page;

    fn sample(kind: Example) -> Demo {
        let i = SAMPLES.iter().position(|s| s.kind == kind).unwrap();
        let found = crate::catalog::Library::default().items(Page::Results, SAMPLES[i].title);
        assert_eq!(found[0], i);
        let mut demo = Demo::default();
        demo.select_page(i);
        demo
    }

    fn key(code: u32) -> Event<Action> {
        Event::Key {
            code,
            ctrl: false,
            shift: false,
        }
    }

    #[test]
    fn repeater_navigation_editing_and_realization_track_stable_ids() {
        let mut d = sample(Example::ItemsRepeater);
        d.event(Event::Activate(Act(Choice(START))));
        d.event(key(35));
        assert_eq!(d.next_focus, Some(Choice(2 * START - 1)));
        d.event(Event::Activate(Act(Add)));
        assert_eq!(d.advanced.rows.len(), START + 1);
        assert!(d.event(Event::Realize(INBOX, START)));
        d.event(Event::Activate(Act(Reset)));
        assert!(!d.event(Event::Realize(INBOX, START)));
        d.event(Event::Activate(Act(Toggle)));
        assert!(d.advanced.grid);
    }

    #[test]
    fn search_and_multiline_editors_keep_independent_selection() {
        let mut d = sample(Example::AutoSuggestBox);
        d.event(Event::Text(Act(Query), "view".into()));
        d.advanced
            .suggest
            .set_results(Ok(vec!["GridView".to_owned()]));
        d.event(key(40));
        d.event(key(13));
        assert_eq!(d.advanced.suggest.query.text(), "GridView");
        assert!(d.query.text().is_empty());
        let mut d = sample(Example::TextBox);
        d.event(Event::Activate(Act(Field)));
        d.event(Event::Text(Act(Field), "中文".into()));
        d.event(Event::TextSelection(Act(Field), 0..3));
        d.event(Event::Character('汉'));
        d.event(key(13));
        d.event(Event::Character('字'));
        assert_eq!(d.advanced.notes.text(), "汉\n字文");
        d.event(Event::Activate(Act(Toggle)));
        d.event(Event::Character('!'));
        assert_eq!(d.advanced.notes.text(), "汉\n字文");
    }

    #[test]
    fn only_the_tip_action_changes_density() {
        let mut d = sample(Example::TeachingTip);
        d.event(Event::Activate(Act(Dismiss)));
        assert!(!d.advanced.compact);
        d.event(Event::Activate(Act(Toggle)));
        assert!(d.advanced.compact);
    }
}
