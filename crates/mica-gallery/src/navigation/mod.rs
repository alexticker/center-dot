//! History records a scroll position and the search that led to a sample.
pub(super) mod catalog;
pub(super) mod shell;
use super::{Action, Gallery, Page};
use mica_core::{window::Context, window::Event};

pub(super) struct Visit {
    page: Page,
    scroll: f32,
    query: String,
}

impl Gallery {
    pub(super) fn layout(&self, width: f32) -> shell::Layout {
        shell::Layout::new(width, self.expanded)
    }

    pub(super) fn refresh(&mut self) {
        self.results = self.library.items(self.page, self.search.text());
        self.cursor = None;
    }

    fn display(&mut self, c: &mut Context<Self>, visit: Visit) {
        self.inputs.finish(true);
        self.demo.reset_page();
        self.page = visit.page;
        self.search.set_text(&visit.query);
        self.refresh();
        c.scroll = visit.scroll;
        c.input.mouse_leave();
        c.input.clear_focus();
        if let Page::Details(index) = self.page {
            self.library.visit(index)
        }
    }

    pub(super) fn go(&mut self, c: &mut Context<Self>, page: Page) {
        if self.page != page {
            self.history.push(Visit {
                page: self.page,
                scroll: c.scroll,
                query: if self.page == Page::Results {
                    self.search.text().into()
                } else {
                    String::new()
                },
            });
            if self.history.len() > 64 {
                self.history.remove(0);
            }
        }
        self.display(
            c,
            Visit {
                page,
                scroll: 0.,
                query: String::new(),
            },
        );
    }
    pub(super) fn back(&mut self, c: &mut Context<Self>) {
        if let Some(last) = self.history.pop() {
            self.display(c, last);
        }
    }

    pub(super) fn filter(&mut self, c: &mut Context<Self>) {
        // Navigation resets the page's search box. Keep the live editor,
        // including its selection and undo history, across result transitions.
        if self.search.text().is_empty() {
            if self.page == Page::Results {
                let editor = std::mem::take(&mut self.search);
                self.back(c);
                self.search = editor;
            }
        } else {
            if self.page != Page::Results {
                let editor = std::mem::take(&mut self.search);
                self.go(c, Page::Results);
                self.search = editor;
            }
            self.refresh();
            c.scroll = 0.;
        }
        c.input.focus = Some(Action::Search);
    }

    pub(super) fn search_event(&mut self, c: &mut Context<Self>, e: &Event<Action>) -> bool {
        match e {
            Event::Key {
                code: 70 | 75,
                ctrl: true,
                ..
            } => {
                self.inputs.finish(true);
                self.demo.event(Event::Blur);
                c.input.focus = Some(Action::Search);
                self.search.select_all();
            }
            Event::Text(Action::Search, value) => {
                self.search.set_text(value);
                self.filter(c);
            }
            Event::TextSelection(Action::Search, range) => self.search.set_selection(range.clone()),
            Event::Character(ch) if c.input.focus == Some(Action::Search) => {
                self.search.insert(*ch);
                self.filter(c);
            }
            Event::PlaceCaret {
                action: Action::Search,
                x,
                extend,
                ..
            } => {
                return self.search.place_caret(*x, *extend);
            }
            Event::Composition(event) if c.input.focus == Some(Action::Search) => {
                if self.search.composition(event) {
                    self.filter(c);
                }
            }
            Event::Key { code, ctrl, shift } if c.input.focus == Some(Action::Search) => {
                match *code {
                    27 => {
                        if self.page == Page::Results {
                            self.back(c)
                        }
                        self.search.set_text("");
                        c.input.clear_focus();
                    }
                    13 if self.page == Page::Results => {
                        if let Some(&index) = self.results.get(self.cursor.unwrap_or(0)) {
                            self.go(c, Page::Details(index))
                        }
                    }
                    38 | 40 if self.page == Page::Results => {
                        if self.results.is_empty() {
                            return true;
                        }
                        let n = self.results.len();
                        let pos = match (self.cursor, *code) {
                            (None, 38) => n - 1,
                            (None, _) => 0,
                            (Some(i), 38) => (i + n - 1) % n,
                            (Some(i), _) => (i + 1) % n,
                        };
                        self.cursor = Some(pos);
                        self.reveal_result(c, pos);
                    }
                    _ => {
                        let previous = self.search.text().to_owned();
                        if !self.search.key_modifiers(*code, *ctrl, *shift) {
                            return false;
                        }
                        if previous != self.search.text() {
                            self.filter(c);
                        }
                    }
                }
            }
            Event::Focus(Some(a)) if *a != Action::Search => {
                self.cursor = None;
                return false;
            }
            _ => return false,
        }
        true
    }
}
