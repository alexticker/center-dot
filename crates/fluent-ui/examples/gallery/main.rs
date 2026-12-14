#![windows_subsystem = "windows"]
//! Run with cargo run -p fluent-ui --example gallery

mod art;
mod catalog;
mod components;
mod inputs;
mod pages;
mod performance;
mod picker;
mod routing;
mod samples;
mod settings;
mod shell;

use components::Components;
use inputs::Inputs;
use picker::Picker;
use settings::Settings;

use fluent_ui::{
    draw::{fill_rounded_rect, rect_f},
    picker::Channel,
    search::SearchBox,
    window::{self, Application, Context, Event},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum Page {
    #[default]
    Home,
    All,
    Results,
    Group(samples::Family),
    Details(usize),
    Basics,
    Performance,
    Settings,
    Picker,
    More,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Page(Page),
    Search,
    ClearSearch,
    Pane,
    Back,
    Link(Page),
    Featured,
    HomeTab(bool),
    ListMode(bool),
    Open(usize),
    Star(usize),
    Demo(samples::Command),
    Benchmark,
    BenchScale(usize),
    BenchRow(usize),
    BenchStatus,
    BenchProgress,
    Theme(usize),
    Animate,
    Alert,
    Advanced,
    Sound,
    Quiet,
    GoPicker,
    Add,
    Clear,
    Disabled,
    Rename,
    Language,
    Sample(usize),
    Slider,
    Number,
    Hex,
    Spectrum,
    Mode(bool),
    Channel(Channel),
    Swatch(u32),
    // Debug output is the public UI Automation ID for this example.
    Extra(components::Command),
}
type View<'a> = fluent_ui::Element<'a, Action, Page>;
type Env = fluent_ui::ViewContext<Action>;

#[derive(Default)]
struct Gallery {
    page: Page,
    expanded: Option<bool>,
    history: Vec<routing::Visit>,
    search: SearchBox,
    results: Vec<usize>,
    cursor: Option<usize>,
    library: catalog::Library,
    list_mode: bool,
    banner: art::Banner,
    demo: samples::Demo,
    inputs: Inputs,
    settings: Settings,
    performance: performance::Performance,
    picker: Picker,
    components: Components,
}

impl Gallery {
    fn activate(&mut self, c: &mut Context<Self>, action: Action) {
        match action {
            Action::Page(page) | Action::Link(page) => self.go(c, page),
            Action::Open(index) => self.go(c, Page::Details(index)),
            Action::Featured | Action::HomeTab(_) => {
                self.library.shelf = match action {
                    Action::HomeTab(true) => catalog::Shelf::Favorites,
                    Action::HomeTab(false) => catalog::Shelf::Recent,
                    _ => catalog::Shelf::Featured,
                };
                self.refresh();
                c.scroll = 0.;
            }
            Action::ListMode(list) => {
                if self.list_mode != list {
                    self.list_mode = list;
                    c.scroll = 0.;
                    if let Some(pos) = self.cursor {
                        self.reveal_result(c, pos);
                    }
                }
            }
            Action::Star(index) => self.library.toggle(index),
            Action::Pane => {
                self.expanded = Some(!self.layout(c.width).expanded());
            }
            Action::Back => self.back(c),
            Action::Search => {
                c.input.focus = Some(Action::Search);
            }
            Action::ClearSearch => {
                self.search.set_text("");
                self.filter(c);
            }
            Action::Demo(_) => {
                self.demo.event(Event::Activate(action));
                self.demo.apply_focus(c);
            }
            Action::GoPicker => self.activate(c, Action::Page(Page::Picker)),
            Action::Extra(command) => self.components.handle(command),
            Action::Add => self.inputs.count = self.inputs.count.saturating_add(1),
            Action::Clear => self.inputs.count = 0,
            Action::Number => {
                c.input.focus = Some(action);
                self.inputs.begin_edit();
            }
            Action::Sample(index) => self.inputs.sample = index,
            Action::Language | Action::Disabled | Action::Slider | Action::Channel(_) => {}
            Action::Benchmark => self.performance.run_or_cancel(c),
            Action::BenchScale(i) => self.performance.scale(i),
            Action::BenchRow(_) | Action::BenchStatus | Action::BenchProgress => {}
            Action::Theme(n) => self.settings.set_theme(c, n),
            Action::Animate => self.settings.toggle_animation(c),
            Action::Advanced => self.settings.advanced = !self.settings.advanced,
            Action::Alert => self.settings.enabled = !self.settings.enabled,
            Action::Quiet => self.settings.quiet = !self.settings.quiet,
            Action::Sound => self.settings.sound = !self.settings.sound,
            Action::Mode(hsv) => self.picker.hsv = hsv,
            Action::Swatch(rgb) => self.picker.swatch(rgb),
            Action::Spectrum | Action::Hex => self.picker.edit_hex(c),
            Action::Rename => self.inputs.rename(c),
        }
    }

    fn key(&mut self, c: &mut Context<Self>, code: u32, ctrl: bool, shift: bool) -> bool {
        if let Some(handled) = self.inputs.edit_key(code, ctrl, shift) {
            return handled;
        }
        match c.input.focus {
            Some(Action::Extra(command)) => {
                let Some((next, scroll)) = command.move_focus(
                    code,
                    c.scroll,
                    c.height - shell::TOP,
                    self.layout(c.width).content(c.width),
                ) else {
                    return false;
                };
                c.input.focus = Some(Action::Extra(next));
                c.scroll = scroll;
                self.components.handle(next);
                true
            }
            Some(Action::Spectrum) if (37..=40).contains(&code) => {
                self.picker.adjust_spectrum(code);
                true
            }
            _ => false,
        }
    }
}

impl Application for Gallery {
    type Action = Action;
    type Page = Page;
    const TITLE: &'static str = "Fluent UI Gallery";

    const MIN_SIZE: (i32, i32) = (780, 518);
    const INITIAL_SIZE: (i32, i32) = (1220, 780);
    const TITLE_BAR_HEIGHT: i32 = shell::TOP as i32;
    fn title_bar_hit(x: f32, _y: f32, width: f32) -> bool {
        let (left, w) = shell::search_bounds(width);
        x <= 84. || (left..=left + w).contains(&x)
    }
    fn page_top(&self) -> f32 {
        shell::TOP
    }
    fn scroll_bounds(
        &self,
        width: f32,
        height: f32,
    ) -> Option<windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F> {
        let pane = self.layout(width).pane;
        Some(rect_f(pane, shell::TOP, width - pane, height - shell::TOP))
    }

    fn fixed(a: Action) -> bool {
        matches!(
            a,
            Action::Page(_) | Action::Search | Action::Pane | Action::Back | Action::ClearSearch
        )
    }
    fn tooltip(&self, a: Action) -> Option<&str> {
        Some(match a {
            Action::Back => "Back",
            Action::Pane => "Toggle navigation",
            Action::Search if self.search.text().is_empty() => {
                "Search controls and samples (Ctrl+K)"
            }
            Action::Star(i) => {
                if self.library.favorites.contains(&i) {
                    "Remove from favorites"
                } else {
                    "Add to favorites"
                }
            }
            Action::Page(p) => catalog::title(p),
            Action::ListMode(false) => "Grid view",
            Action::ListMode(true) => "List view",
            Action::Add => "Increase the click count",
            Action::Clear => "Reset the click count to zero",
            Action::Rename => "Rename the current profile",
            Action::Hex => "Enter a six- or eight-digit color value",
            Action::Language => "Change the sample text below",
            _ => return None,
        })
    }

    fn editing(&self, input: &fluent_ui::Input<Action, Page>) -> bool {
        input.focus == Some(Action::Search)
            || self.inputs.editing()
            || (matches!(self.page, Page::Details(_)) && self.demo.editing())
    }
    fn content_height(&self, width: f32) -> f32 {
        let area = self.layout(width).content(width);
        match self.page {
            Page::Home | Page::Results | Page::Group(_) | Page::All => self.directory_height(area),
            Page::Details(index) => self.demo.height(index, area),
            Page::Basics => self.inputs.height(area),
            Page::Picker => Picker::HEIGHT,
            Page::More => self.components.height(area),
            Page::Performance => performance::Performance::HEIGHT,
            Page::Settings => self.settings.height(area),
        }
    }

    fn view(&mut self, mut env: Env) -> View<'_> {
        self.performance.poll();
        let layout = self.layout(env.width);
        env.padding = layout.pad;
        env.left = layout.pane + layout.pad;
        let top = shell::chrome(
            &env,
            layout,
            self.page,
            &self.search,
            !self.history.is_empty(),
        );
        let bg = pages::background(&env);
        let panel = rect_f(
            layout.pane,
            shell::TOP,
            env.width - layout.pane + 10.,
            env.height - shell::TOP + 10.,
        );
        let chrome = View::overlay([
            top,
            View::canvas(move |s, r| fill_rounded_rect(s.rt, r, 8., bg)).at(panel),
        ]);
        let (left, pad, bar, offset) = (env.left, env.padding, env.bar, env.scroll);
        env.height -= shell::TOP;
        let body = match self.page {
            Page::Home | Page::All | Page::Results | Page::Group(_) => self.directory(&env),
            p => {
                let heading = self.heading(&env);
                let content = match p {
                    Page::Details(index) => self.demo.show(&env, index),
                    Page::Basics => self.inputs.show(&env),
                    Page::More => self.components.show(&env, offset),
                    Page::Picker => self.picker.show(&env),
                    Page::Performance => self.performance.show(&env),
                    Page::Settings => self.settings.show(&env),
                    _ => unreachable!(),
                };
                View::overlay([heading, content])
            }
        };
        body.scrolling(self.page, Self::fixed, bar, offset, chrome)
            .margins(left, pad)
    }
    fn event(&mut self, c: &mut Context<Self>, e: Event<Action>) -> bool {
        if matches!(e, Event::Back) {
            if self.history.is_empty() {
                return false;
            }
            self.back(c);
            return true;
        }
        if self.search_event(c, &e) {
            return true;
        }
        if matches!(self.page, Page::Details(_)) && !matches!(e, Event::Activate(_)) {
            let used = self.demo.event(e);
            self.demo.apply_focus(c);
            return used;
        }
        match e {
            Event::Activate(a) => self.activate(c, a),
            Event::Focus(a) => {
                self.inputs.finish(true);
                if a == Some(Action::Number) {
                    self.activate(c, Action::Number);
                }
            }
            Event::Blur => self.inputs.finish(true),
            Event::Point(Action::Spectrum, x, y) => self.picker.color.spectrum(x, y),
            Event::Set(Action::Slider | Action::Number, v) => self.inputs.set_volume(v),
            Event::Set(Action::Channel(ch), v) => self.picker.color.set_channel(ch, v),
            Event::Character(ch) => self.inputs.type_character(ch),
            Event::Composition(event) => return self.inputs.compose(&event),
            Event::PlaceCaret {
                action: Action::Number,
                x,
                extend,
                ..
            } => return self.inputs.place_caret(x, extend),
            Event::Key { code, ctrl, shift } => return self.key(c, code, ctrl, shift),
            _ => return false,
        }
        true
    }
}
fn main() -> windows_core::Result<()> {
    let mut gallery = Gallery {
        library: catalog::Library::load(),
        ..Default::default()
    };
    gallery.refresh();
    window::run(gallery)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn window_automation_ids_keep_their_original_spellings() {
        assert_eq!(Gallery::id(Action::Page(Page::More)), "Page(More)");
        assert_eq!(
            Gallery::id(Action::Extra(components::Command::OpenGrid)),
            "Extra(OpenGrid)"
        );
        assert_eq!(
            Gallery::id(Action::Extra(components::Command::Row(999))),
            "Extra(Row(999))"
        );
        assert_eq!(
            Gallery::id(Action::Extra(components::Command::Tile(999))),
            "Extra(Tile(999))"
        );
    }
}
