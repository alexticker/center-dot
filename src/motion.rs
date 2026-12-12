use crate::ui::{Action, Page};
use std::{
    sync::mpsc::{SyncSender, sync_channel},
    thread,
    time::{Duration, Instant},
};
use windows::Win32::{Foundation::HWND, Graphics::Dwm::DwmFlush, UI::WindowsAndMessaging::*};

pub fn enabled() -> bool {
    let mut value = windows_core::BOOL(0);
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&raw mut value).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
    }
    value.as_bool()
}

// The UI thread only requests a frame while something is moving. The worker
// sleeps on the channel between transitions, including while the app is hidden.
pub fn frames(hwnd: HWND) -> SyncSender<()> {
    let (tx, rx) = sync_channel(1);
    let handle = hwnd.0 as usize;
    thread::spawn(move || {
        while rx.recv().is_ok() {
            if unsafe { DwmFlush() }.is_err() {
                thread::sleep(Duration::from_millis(16));
            }
            crate::repaint(HWND(handle as _));
        }
    });
    tx
}

#[derive(PartialEq, Clone, Copy)]
pub enum Track {
    Hover(Action),
    Position(Action),
    Press(Action),
    Top,
    Bottom,
}

#[derive(Default)]
pub struct Motion {
    pub enabled: bool,
    pub active: bool,
    last: Option<Instant>,
    dt: f32,
    page: Option<Page>,
    entered: Option<Instant>,
    tracks: Vec<(Track, f32)>,
}

impl Motion {
    pub fn begin(&mut self, page: Page) -> (f32, f32) {
        let now = Instant::now();
        self.dt = self
            .last
            .replace(now)
            .map_or(0., |t| now.duration_since(t).as_secs_f32().min(0.025));
        if self.page != Some(page) {
            self.page = Some(page);
            self.entered = Some(now);
            self.tracks.retain(|(id, _)| {
                matches!(
                    id,
                    Track::Top | Track::Bottom | Track::Hover(Action::Page(_))
                )
            });
        }
        let t = self
            .entered
            .map_or(1., |start| now.duration_since(start).as_secs_f32() / 0.25);
        self.active = self.enabled && t < 1.;
        if !self.active {
            self.entered = None;
            return (0., 1.);
        }
        (24. * (1. - ease(t)), (t / 0.58).min(1.))
    }
    pub fn sample(&mut self, id: Track, target: f32) -> f32 {
        let Some((_, v)) = self.tracks.iter_mut().find(|(key, _)| *key == id) else {
            self.tracks.push((id, target));
            return target;
        };
        let nav = matches!(id, Track::Top | Track::Bottom);
        if !self.enabled || (target - *v).abs() < if nav { 0.12 } else { 0.003 } {
            *v = target;
        } else {
            let rate = match id {
                Track::Top if target > *v => 11.5,
                Track::Bottom if target < *v => 11.5,
                Track::Position(_) => 19.,
                Track::Press(_) => 34.,
                _ => 24.,
            };
            *v += (target - *v) * (1. - (-rate * self.dt).exp());
            self.active = true;
        }
        *v
    }
}

// Solve the x component of cubic-bezier(0.1, 0.9, 0.2, 1) for elapsed time.
fn ease(t: f32) -> f32 {
    let mut u = t;
    for _ in 0..6 {
        u = (u - (0.3 * u + 0.7 * u * u * u - t) / (0.3 + 2.1 * u * u)).clamp(0., 1.);
    }
    u * (2.7 + u * (-2.4 + 0.7 * u))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn motion_settles_and_honors_reduced_motion() {
        let mut m = Motion::default();
        assert_eq!(m.begin(Page::Mark), (0., 1.));
        assert_eq!(m.sample(Track::Top, 28.), 28.);
        m.enabled = true;
        assert_eq!(m.begin(Page::Display), (24., 0.));
        m.dt = 1. / 60.;
        assert!((28.1..69.9).contains(&m.sample(Track::Top, 70.)));
        for _ in 0..60 {
            m.active = false;
            m.sample(Track::Top, 70.);
        }
        assert!(!m.active);
        m.enabled = false;
        assert_eq!(m.sample(Track::Top, 28.), 28.);
    }
}
