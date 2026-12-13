//! Indexes are process-local. On disk use titles so adding a sample cannot
//! silently change the user's favorites or history.
use super::{
    Page,
    samples::{Family, SAMPLES},
};
use std::{fs, path::PathBuf};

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
        Page::Basics => "Inputs",
        Page::Picker => "Color picker",
        Page::More => "Components",
        Page::Performance => "Performance",
        Page::Settings => "Settings",
    }
}

#[derive(Default)]
pub(super) struct Library {
    pub favorites: Vec<usize>,
    pub recent: Vec<usize>,
    pub starred: bool,
    path: Option<PathBuf>,
}
impl Library {
    pub fn load() -> Self {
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
        if page == Page::Home {
            if self.starred {
                return self.favorites.clone();
            }
            if !self.recent.is_empty() {
                return self.recent.clone();
            }
            return [
                "Button",
                "ColorSpectrum",
                "ComboBox",
                "GridView",
                "InfoBar",
                "NumberBox",
                "RatingControl",
                "Slider",
                "ToggleSwitch",
            ]
            .iter()
            .filter_map(|name| SAMPLES.iter().position(|s| s.title == *name))
            .collect();
        }
        let keyword = query.trim().to_lowercase();
        let mut result: Vec<_> = SAMPLES
            .iter()
            .enumerate()
            .filter(|(_, s)| match page {
                Page::Group(f) => s.family == f,
                Page::Results => {
                    let name = format!("{} {} {}", s.title, s.description, family_title(s.family))
                        .to_lowercase();
                    keyword.split_whitespace().all(|word| name.contains(word))
                }
                _ => true,
            })
            .map(|(i, _)| i)
            .collect();
        result.sort_by_cached_key(|i| {
            let name = SAMPLES[*i].title.to_lowercase();
            (!name.starts_with(&keyword), !name.contains(&keyword), name)
        });
        result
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
