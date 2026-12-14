//! Components page. IDs are independent of list position within the viewport.
mod view;
use mica_fluent::{collections::GridViewport, collections::ListViewport, feedback::Severity};
use std::{cell::Cell, time::Instant};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Command {
    All,
    Part(usize),
    Severity(usize),
    Notice,
    Close,
    Restore,
    Bar,
    Ring,
    Next,
    Busy,
    Count,
    Tab(usize),
    Crumb(usize),
    Overflow,
    Chip,
    RemoveChip,
    Rate(usize),
    OpenFolder,
    Folder(usize),
    OpenList,
    OpenGrid,
    Row(usize),
    Tile(usize),
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Collection {
    Closed,
    List,
    Grid,
}

pub(super) struct Components {
    parts: [bool; 2],
    severity: usize,
    dismissed: bool,
    progress: u8,
    busy: Option<Instant>,
    chip: Option<bool>,
    rating: usize,
    expanded: bool,
    collection: Collection,
    pub(super) viewport: Cell<(f32, f32)>,
    folder: usize,
    selected: usize,
}

impl Default for Components {
    fn default() -> Self {
        Self {
            parts: [true, false],
            severity: 0,
            dismissed: false,
            progress: 60,
            busy: None,
            chip: Some(true),
            rating: 3,
            expanded: true,
            collection: Collection::Closed,
            viewport: Cell::default(),
            folder: 0,
            selected: 0,
        }
    }
}

const NOTICES: [(&str, Severity, &str); 4] = [
    (
        "Info",
        Severity::Info,
        "Updates are checked when the app starts.",
    ),
    (
        "Success",
        Severity::Success,
        "Your changes have been saved.",
    ),
    (
        "Warning",
        Severity::Caution,
        "Some settings need your attention.",
    ),
    (
        "Error",
        Severity::Error,
        "A connection could not be established.",
    ),
];
const ITEM_COUNT: usize = 1000;
const TILE: (f32, f32) = (112., 88.);
const GAP: (f32, f32) = (8., 8.);
const PITCH: f32 = 36.;
const COLLECTION_GAP: f32 = 16.;

impl Components {
    #[cfg(test)]
    fn height(&self, width: f32) -> f32 {
        self.show(&crate::test_context(width), 0.).height_for(width)
    }

    pub(super) fn handle(&mut self, cmd: Command) {
        match cmd {
            Command::All => self.parts = [!self.parts.iter().all(|&v| v); 2],
            Command::Part(i) => self.parts[i] = !self.parts[i],
            Command::Severity(i) => {
                self.severity = i;
                self.dismissed = false;
            }
            Command::Close => self.dismissed = true,
            Command::Restore => self.dismissed = false,
            Command::Busy => {
                self.busy = if self.busy.is_some() {
                    None
                } else {
                    Some(Instant::now())
                }
            }
            Command::Next => {
                self.busy = None;
                self.progress = (self.progress + 10) % 110;
            }
            Command::OpenFolder => self.expanded = !self.expanded,
            Command::Folder(i) | Command::Crumb(i) | Command::Tab(i) => {
                self.folder = i;
                if i > 0 {
                    self.expanded = true
                }
            }
            Command::Overflow => self.folder = 0,
            Command::Chip => self.chip = Some(!self.chip.unwrap_or(false)),
            Command::RemoveChip => self.chip = None,
            Command::Rate(n) => self.rating = n,
            Command::OpenList | Command::OpenGrid => {
                let chosen = if cmd == Command::OpenList {
                    Collection::List
                } else {
                    Collection::Grid
                };
                self.collection = if self.collection == chosen {
                    Collection::Closed
                } else {
                    chosen
                };
            }
            Command::Row(i) | Command::Tile(i) => self.selected = i,
            Command::Bar | Command::Ring | Command::Count | Command::Notice => {}
        }
    }
}
impl Command {
    pub(super) fn move_focus(
        self,
        key: u32,
        scroll: f32,
        height: f32,
        (top, width): (f32, f32),
    ) -> Option<(Command, f32)> {
        match self {
            Command::Tile(i) => GridViewport::new((0., top, width), ITEM_COUNT, TILE, GAP)
                .navigate(i, key, scroll, height)
                .map(|(n, y)| (Command::Tile(n), y)),
            Command::Row(i) => ListViewport::new(top, ITEM_COUNT, PITCH)
                .navigate(i, key, scroll, height)
                .map(|(n, y)| (Command::Row(n), y)),
            Command::Rate(n) => {
                let next = match key {
                    37 | 40 => n.saturating_sub(1).max(1),
                    38 | 39 => (n + 1).min(5),
                    36 => 1,
                    35 => 5,
                    _ => return None,
                };
                Some((Command::Rate(next), scroll))
            }
            Command::Tab(i) => {
                let next = match key {
                    37 => (i + 2) % 3,
                    39 => (i + 1) % 3,
                    36 => 0,
                    35 => 2,
                    _ => return None,
                };
                Some((Command::Tab(next), scroll))
            }
            Command::Severity(i) => {
                let n = NOTICES.len();
                let next = match key {
                    37 | 38 => (i + n - 1) % n,
                    39 | 40 => (i + 1) % n,
                    _ => return None,
                };
                Some((Command::Severity(next), scroll))
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn collection_keys_and_virtual_list_jump() {
        let mut state = Components::default();
        let collapsed = state.height(480.);
        let top = collapsed + COLLECTION_GAP;
        state.handle(Command::OpenList);
        let (target, offset) = Command::Row(0)
            .move_focus(35, 0., 300., (top, 480.))
            .unwrap();
        assert_eq!(target, Command::Row(ITEM_COUNT - 1));
        assert!(offset > collapsed);
        assert!(offset + 300. <= state.height(480.));
        state.handle(target);
        assert_eq!(state.selected, ITEM_COUNT - 1);
        let (first, offset) = target.move_focus(36, offset, 300., (top, 480.)).unwrap();
        assert_eq!(first, Command::Row(0));
        assert_eq!(offset, top);
        assert_eq!(
            Command::Tab(2)
                .move_focus(39, 0., 500., (top, 480.))
                .unwrap()
                .0,
            Command::Tab(0)
        );
        assert_eq!(
            Command::Rate(5)
                .move_focus(39, 0., 500., (top, 480.))
                .unwrap()
                .0,
            Command::Rate(5)
        );
    }
    #[test]
    fn grid_and_list_share_selection_and_recompute_height() {
        let mut state = Components::default();
        let closed = state.height(480.);
        let top = closed + COLLECTION_GAP;
        state.handle(Command::OpenGrid);
        let grid_height = state.height(480.);
        assert!(grid_height < ListViewport::new(top, ITEM_COUNT, PITCH).bottom());
        assert!(grid_height > state.height(780.));
        let (target, offset) = Command::Tile(0)
            .move_focus(35, 0., 400., (top, 480.))
            .unwrap();
        assert_eq!(target, Command::Tile(ITEM_COUNT - 1));
        assert!(offset + 400. <= grid_height);
        state.handle(target);
        state.handle(Command::OpenList);
        assert_eq!(
            state.height(480.),
            ListViewport::new(top, ITEM_COUNT, PITCH).bottom()
        );
        assert_eq!(state.selected, ITEM_COUNT - 1);
        state.handle(Command::OpenList);
        assert_eq!(state.height(480.), closed);
    }

    #[test]
    fn independent_controls_can_be_restored() {
        let mut state = Components::default();
        state.handle(Command::All);
        assert_eq!(state.parts, [true, true]);
        state.handle(Command::All);
        assert_eq!(state.parts, [false, false]);
        state.handle(Command::Close);
        assert!(state.dismissed);
        state.handle(Command::Severity(2));
        assert!(!state.dismissed);
        state.handle(Command::RemoveChip);
        assert_eq!(state.chip, None);
        state.handle(Command::Chip);
        assert_eq!(state.chip, Some(true));
    }
}
