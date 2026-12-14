//! Indexes are process-local. On disk use titles so adding a sample cannot
//! silently change the user's favorites or history.
use super::{
    Page,
    samples::{Family, SAMPLES},
};
use std::{fs, path::PathBuf, sync::LazyLock};

pub(super) const FAMILIES: [(Family, &str, &str); 5] = [
    (Family::Basic, "Basic input", "\u{E73A}"),
    (Family::Collections, "Collections", "\u{ECA5}"),
    (Family::Navigation, "Navigation", "\u{E8B5}"),
    (Family::Feedback, "Status and info", "\u{E946}"),
    (Family::Settings, "Settings controls", "\u{E9E9}"),
];

pub(super) fn family_title(family: Family) -> &'static str {
    FAMILIES
        .iter()
        .find(|(f, ..)| *f == family)
        .map_or("Controls", |&(_, name, _)| name)
}
pub(super) fn title(page: Page) -> &'static str {
    match page {
        Page::Home => "Home",
        Page::All => "All controls",
        Page::Group(f) => family_title(f),
        Page::Details(i) => SAMPLES[i].title,
        Page::Results => "Search results",
        Page::Basics => "Input form",
        Page::Picker => "Color picker",
        Page::More => "Lists and feedback",
        Page::Performance => "Performance",
        Page::Settings => "Settings",
    }
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Shelf {
    #[default]
    Featured,
    Recent,
    Favorites,
}

// Normalize descriptions and sort once. Updating a query only filters the
// immutable catalog, then ranks matches without allocating a key per sample.
struct Entry {
    index: usize,
    title: String,
    words: String,
}

static INDEX: LazyLock<Vec<Entry>> = LazyLock::new(|| {
    let mut entries: Vec<_> = SAMPLES
        .iter()
        .enumerate()
        .map(|(index, sample)| {
            let title = sample.title.to_lowercase();
            let words = format!(
                "{} {} {}",
                sample.title,
                sample.description,
                family_title(sample.family)
            )
            .to_lowercase();
            Entry {
                index,
                title,
                words,
            }
        })
        .collect();
    entries.sort_unstable_by(|a, b| a.title.cmp(&b.title));
    entries
});

static FEATURED: LazyLock<Vec<usize>> = LazyLock::new(|| {
    [
        "Button",
        "Slider",
        "ToggleSwitch",
        "ColorSpectrum",
        "RatingControl",
        "SplitButton",
        "GridView",
        "InfoBar",
        "CheckBox",
    ]
    .iter()
    .filter_map(|name| SAMPLES.iter().position(|s| s.title == *name))
    .collect()
});

#[derive(Default)]
pub(super) struct Library {
    pub favorites: Vec<usize>,
    pub recent: Vec<usize>,
    pub shelf: Shelf,
    path: Option<PathBuf>,
}
impl Library {
    pub fn load() -> Self {
        // Keep favorites and history from earlier Gallery builds.
        let path = std::env::var_os("LOCALAPPDATA")
            .map(|v| PathBuf::from(v).join("FluentUiGallery").join("library.txt"));
        let mut result = Self {
            path,
            ..Self::default()
        };
        if let Some(ref p) = result.path
            && let Ok(data) = fs::read_to_string(p)
        {
            result.parse(&data);
        }
        result
    }
    fn parse(&mut self, text: &str) {
        for line in text.lines() {
            let Some((kind, title)) = line.split_once('\t') else {
                continue;
            };
            let Some(index) = SAMPLES.iter().position(|s| s.title == title) else {
                continue;
            };
            let items = match kind {
                "favorite" => &mut self.favorites,
                "recent" if self.recent.len() < 9 => &mut self.recent,
                _ => continue,
            };
            if !items.contains(&index) {
                items.push(index)
            }
        }
    }
    fn save(&self) {
        let Some(ref path) = self.path else { return };
        let mut data = String::new();
        for (name, items) in [("favorite", &self.favorites), ("recent", &self.recent)] {
            for &idx in items {
                data += &format!("{}\t{}\n", name, SAMPLES[idx].title);
            }
        }
        if let Some(dir) = path.parent()
            && fs::create_dir_all(dir).is_ok()
        {
            let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
            if fs::write(&tmp, data).is_ok() {
                let _ = fs::rename(tmp, path);
            }
        }
    }
    pub fn visit(&mut self, index: usize) {
        if self.recent.first() == Some(&index) {
            return;
        }
        self.recent.retain(|&i| i != index);
        self.recent.insert(0, index);
        self.recent.truncate(9);
        self.save();
    }
    pub fn toggle(&mut self, index: usize) {
        if let Some(at) = self.favorites.iter().position(|&i| i == index) {
            self.favorites.remove(at);
        } else {
            self.favorites.insert(0, index);
        }
        self.save();
    }
    pub fn items(&self, page: Page, query: &str) -> Vec<usize> {
        match page {
            Page::Home => match self.shelf {
                Shelf::Featured => FEATURED.clone(),
                Shelf::Recent => self.recent.clone(),
                Shelf::Favorites => self.favorites.clone(),
            },
            Page::All => INDEX.iter().map(|e| e.index).collect(),
            Page::Group(family) => INDEX
                .iter()
                .filter(|e| SAMPLES[e.index].family == family)
                .map(|e| e.index)
                .collect(),
            Page::Results => {
                let keyword = query.trim().to_lowercase();
                let words: Vec<_> = keyword.split_whitespace().collect();
                let mut matches: Vec<_> = INDEX
                    .iter()
                    .filter(|e| words.iter().all(|word| e.words.contains(word)))
                    .collect();
                matches
                    .sort_by_key(|e| (!e.title.starts_with(&keyword), !e.title.contains(&keyword)));
                matches.into_iter().map(|e| e.index).collect()
            }
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn index_is_complete_and_search_ranks_names_first() {
        let library = Library::default();
        let results = library.items(Page::Results, "BUTTon");
        assert_eq!(SAMPLES[results[0]].title, "Button");
        assert!(library.items(Page::Results, "xxxnomatchxxx").is_empty());
        assert_eq!(library.items(Page::All, "").len(), SAMPLES.len());
        assert!(library.items(Page::Home, "").len() >= 6);
        for (family, ..) in FAMILIES {
            assert!(!library.items(Page::Group(family), "").is_empty());
        }
    }
    #[test]
    fn shelves_do_not_displace_each_other_and_search_matches_categories() {
        let mut lib = Library::default();
        let featured = lib.items(Page::Home, "");
        lib.visit(7);
        lib.toggle(2);
        assert_eq!(lib.items(Page::Home, ""), featured);
        lib.shelf = Shelf::Recent;
        assert_eq!(lib.items(Page::Home, ""), [7]);
        lib.shelf = Shelf::Favorites;
        assert_eq!(lib.items(Page::Home, ""), [2]);
        assert!(lib.items(Page::Results, "basic   button").contains(&0));
        assert!(lib.items(Page::Details(0), "").is_empty());
    }

    #[test]
    fn library_ignores_unknown_entries_and_tracks_recency() {
        let mut lib = Library::default();
        lib.parse("favorite\tButton\nfavorite\tButton\nfavorite\tMissing");
        assert_eq!(lib.favorites.len(), 1);
        lib.toggle(lib.favorites[0]);
        assert!(lib.favorites.is_empty());
        lib.visit(2);
        lib.visit(1);
        lib.visit(2);
        assert_eq!(lib.recent, [2, 1]);
    }
}
