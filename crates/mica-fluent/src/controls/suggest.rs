//! Async suggestions leave keyboard focus and the IME on the editor.
use crate::{
    Element, NodeId, WidgetContext, WindowRuntime,
    draw::*,
    element::Rect,
    input::{Behavior, ControlEvent, Navigation},
    reactive::{Cancellation, Task},
    search::SearchBox,
    uia::{Container, Kind},
};
use crate::{
    controls::buttons::ButtonsControls, controls::collections::list::ListControls,
    controls::search::SearchControls,
};
use std::ops::Range;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SuggestionStatus {
    #[default]
    Closed,
    Loading,
    Ready,
    Empty,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SuggestionKey {
    Pass,
    Handled,
    Chosen(usize),
    Retry,
}

/// Model for [crate::widget::auto_suggest_box]. Edit `query` just like a
/// [SearchBox]. Call [Self::start] after a committed query change and
/// [Self::poll] on the UI thread before declaring the next view.
#[derive(Default)]
pub struct AutoSuggestBox {
    pub query: SearchBox,
    rows: Vec<String>,
    status: SuggestionStatus,
    selected: Option<usize>,
    task: Task<Vec<String>, String>,
    requested: String,
    message: String,
}

impl AutoSuggestBox {
    pub fn status(&self) -> SuggestionStatus {
        self.status
    }
    pub fn suggestions(&self) -> &[String] {
        &self.rows
    }
    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    /// Starting a new request cancels any previous one. The worker never
    /// receives a reference to this editor or to its window.
    pub fn start(
        &mut self,
        wake: impl Fn() + Send + 'static,
        fetch: impl FnOnce(String, Cancellation) -> Result<Vec<String>, String> + Send + 'static,
    ) {
        if self.query.composing() {
            return;
        }
        let text = self.query.text().to_owned();
        if text.is_empty() {
            self.dismiss();
            return;
        }
        self.requested.clone_from(&text);
        self.status = SuggestionStatus::Loading;
        self.message = "Searching…".to_owned();
        self.selected = None;
        self.rows.clear();
        if !self.task.start(wake, move |cancel| fetch(text, cancel)) {
            self.set_results(Err("Search queue busy".into()));
        }
    }

    pub fn poll(&mut self) {
        if self.status != SuggestionStatus::Loading {
            return;
        }
        if self.requested != self.query.text() {
            self.dismiss();
        } else if let Some(result) = self.task.take() {
            self.set_results(result);
        } else if !self.task.pending() {
            self.set_results(Err("Search interrupted".into()));
        }
    }

    /// Supply local results without spawning a worker. In the error state
    /// the first row is a retry action.
    pub fn set_results(&mut self, result: Result<Vec<String>, String>) {
        self.task.cancel();
        self.selected = None;
        self.rows.clear();
        match result {
            Ok(rows) if rows.is_empty() => {
                self.message = "No results".to_owned();
                self.status = SuggestionStatus::Empty;
            }
            Ok(rows) => {
                self.rows = rows;
                self.status = SuggestionStatus::Ready;
            }
            Err(e) => {
                self.message = format!("{e}   ·   Retry");
                self.status = SuggestionStatus::Failed;
            }
        }
    }
    pub fn dismiss(&mut self) {
        self.task.cancel();
        self.status = SuggestionStatus::Closed;
        self.selected = None;
        self.rows.clear();
    }
    pub fn choose(&mut self, index: usize) -> bool {
        let Some(item) = self.rows.get(index) else {
            return false;
        };
        self.query.set_text(item);
        self.dismiss();
        true
    }
    /// Handle the popup before forwarding unhandled keys to the editor.
    pub fn key(&mut self, code: u32) -> SuggestionKey {
        use SuggestionKey::*;
        if self.query.composing() || self.status == SuggestionStatus::Closed {
            return Pass;
        }
        match code {
            27 | 9 => {
                self.dismiss();
                if code == 9 { Pass } else { Handled }
            }
            13 if self.status == SuggestionStatus::Failed => Retry,
            13 if !self.rows.is_empty() => {
                let index = self.selected.unwrap_or(0);
                self.choose(index);
                Chosen(index)
            }
            38 | 40 if !self.rows.is_empty() => {
                let n = self.rows.len();
                self.selected = Some(match (code, self.selected) {
                    (38, None | Some(0)) => n - 1,
                    (38, Some(i)) => i - 1,
                    (_, None) => 0,
                    (_, Some(i)) => (i + 1) % n,
                });
                Handled
            }
            _ => Pass,
        }
    }
}

#[derive(Default)]
struct Popup {
    anchor: Rect,
    actions: Range<usize>,
    labels: Vec<String>,
    selected: Option<usize>,
    status: SuggestionStatus,
}

const PITCH: f32 = 34.;
const MAX_ROWS: usize = 6;
fn placement(r: Rect, w: f32, h: f32, n: usize) -> Option<(Rect, usize)> {
    let above = r.top - 12.;
    let below = h - r.bottom - 12.;
    let count = ((above.max(below) / PITCH) as usize).min(n);
    if count == 0 || w < 16. {
        return None;
    }
    let height = count as f32 * PITCH + 8.;
    let top = if below >= height - 8. {
        r.bottom + 2.
    } else {
        r.top - height - 2.
    };
    let width = (r.right - r.left).max(128.).min(w - 8.);
    let left = r.left.clamp(4., (w - 4. - width).max(4.));
    Some((rect_f(left, top, width, height), count))
}
impl<A: Copy + PartialEq, P: Copy + PartialEq> Behavior<A, P> for Popup {
    const NONMODAL: bool = true;
    fn event(_: &mut WindowRuntime<A, P>, _: NodeId, _: ControlEvent<A>) -> Navigation<A> {
        Navigation::Pass
    }
    fn paint_layer(ui: &mut WidgetContext<'_, A, P>, owner: NodeId) {
        let state = ui.input.behavior_mut::<Self>(owner);
        let Some((panel, n)) = placement(state.anchor, ui.width, ui.height, state.labels.len())
        else {
            return;
        };
        let popup = std::mem::take(state);
        let first = popup.selected.map_or(0, |i| (i + 1).saturating_sub(n));
        let mut fill = ui.pal.window_bg;
        fill.a = 1.;
        fill_rounded_rect(ui.rt, panel, 8., fill);
        stroke_rounded_rect(ui.rt, panel, 8., 1., ui.pal.control_border);
        ui.group_scope(
            crate::Key("suggestions", owner.bits()),
            "Suggestions",
            Container::List,
            |ui| {
                for (i, label) in popup.labels.iter().enumerate().skip(first).take(n) {
                    let a = ui.input.actions(popup.actions.clone())[i];
                    let r = rect_f(
                        panel.left + 4.,
                        panel.top + 4. + (i - first) as f32 * PITCH,
                        panel.right - panel.left - 8.,
                        PITCH,
                    );
                    match popup.status {
                        SuggestionStatus::Ready => {
                            ui.list_row(r, label, a, popup.selected == Some(i))
                        }
                        SuggestionStatus::Failed => ui.button(r, label, a, false),
                        _ => {
                            ui.input.passive(r, a, || (label.clone(), Kind::Label));
                            ui.centered(label, r, 14., ui.pal.text_secondary);
                        }
                    }
                }
            },
        );
        *ui.input.behavior_mut::<Self>(owner) = popup;
    }
}

/// `choose` maps an index into [AutoSuggestBox::suggestions] to an action.
/// In the failed state, handle `choose(0)` by retrying the request.
pub fn auto_suggest_box<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    id: A,
    clear: A,
    label: &'a str,
    state: &'a AutoSuggestBox,
    choose: impl Fn(usize) -> A + 'a,
) -> Element<'a, A, P> {
    Element::control(
        state,
        |_, _| crate::layout::Size::new(240., crate::style::control_height()),
        move |state, ui, r| {
            let cursor = ui.input.cursor();
            ui.search_box(r, id, clear, label, &state.query);
            if state.status == SuggestionStatus::Closed
                || state.query.composing()
                || ui.input.cursor() == cursor
            {
                return;
            }
            let Some(anchor) = ui
                .input
                .visible_bounds(r, rect_f(0., 0., ui.width, ui.height))
            else {
                return;
            };
            let owner = ui.input.node_at(cursor).unwrap();
            let start = state
                .selected
                .map_or(0, |i| (i + 1).saturating_sub(MAX_ROWS));
            let len = state.rows.len().clamp(1, MAX_ROWS);
            let actions = ui.input.record_actions((start..start + len).map(choose));
            let popup = ui.input.bind_behavior::<Popup>(owner, None);
            popup.anchor = anchor;
            popup.actions = actions;
            popup.status = state.status;
            popup.selected = state.selected.map(|i| i - start);
            if state.rows.is_empty() {
                popup.labels.clear();
                popup.labels.push(state.message.clone());
            } else {
                popup.labels.truncate(len);
                popup.labels.resize_with(len, String::new);
                popup
                    .labels
                    .clone_from_slice(&state.rows[start..start + len]);
            }
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::Composition;
    #[test]
    fn typing_during_preedit_does_not_issue_queries_or_commit_the_menu() {
        let mut s = AutoSuggestBox::default();
        s.set_results(Ok(vec!["first".into(), "second".into()]));
        s.query.composition(&Composition::Update {
            text: "中".into(),
            caret: 3,
        });
        s.start(|| {}, |_, _| panic!("preedit started a search"));
        assert_eq!(s.key(13), SuggestionKey::Pass);
        assert_eq!(s.status(), SuggestionStatus::Ready);
        s.query.composition(&Composition::Cancel);
        assert_eq!(s.key(38), SuggestionKey::Handled);
        assert_eq!(s.selected(), Some(1));
        assert_eq!(s.key(40), SuggestionKey::Handled);
        assert_eq!(s.key(13), SuggestionKey::Chosen(0));
        assert_eq!(s.query.text(), "first");
        assert_eq!(s.status(), SuggestionStatus::Closed);
    }

    #[test]
    fn obsolete_requests_cannot_restore_old_suggestions() {
        use std::sync::mpsc::channel;
        let mut s = AutoSuggestBox::default();
        let (start, wait) = channel();
        let (started, active) = channel();
        let (done, end) = channel();
        s.query.set_text("b");
        s.start(
            || {},
            move |text, stop| {
                started.send(()).unwrap();
                wait.recv().unwrap();
                done.send(stop.is_cancelled()).unwrap();
                Ok(vec![text])
            },
        );
        // Exercise cancellation of an in-flight search. A queued search may
        // legitimately be discarded before the worker invokes its closure.
        active.recv().unwrap();
        let (wake, ready) = channel();
        s.query.set_text("bu");
        s.start(move || wake.send(()).unwrap(), |_, _| Err("Offline".into()));
        ready.recv().unwrap();
        s.poll();
        start.send(()).unwrap();
        assert!(end.recv().unwrap());
        assert_eq!(s.status(), SuggestionStatus::Failed);
        assert_eq!(s.key(13), SuggestionKey::Retry);
        s.set_results(Ok(Vec::new()));
        assert_eq!(s.status(), SuggestionStatus::Empty);
        assert_eq!(s.key(27), SuggestionKey::Handled);
        assert_eq!(s.status(), SuggestionStatus::Closed);
    }

    #[test]
    fn suggestions_flip_up_near_edges_and_close_if_too_short() {
        let a = rect_f(400., 300., 144., 32.);
        let (r, n) = placement(a, 500., 380., 6).unwrap();
        assert_eq!(n, 6);
        assert!(r.right <= 496. && r.bottom < a.top);
        assert!(placement(rect_f(20., 20., 128., 30.), 500., 70., 2).is_none());
    }
}
