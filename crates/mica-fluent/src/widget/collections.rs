//! Declarative collections with content-driven extents.
use super::settings::in_card;
use crate::{
    Element, Key, Surface,
    collections::{GridViewport, ListItem, ListViewport, TreeItem},
    controls::{
        collections::grid::GridControls, collections::list::ListControls,
        collections::thumbnail::ThumbnailControls,
    },
    draw::{WEIGHT_NORMAL, label_width, rect_f},
    element::Rect,
    input::{ButtonState, Drag},
    layout::{Constraints, Size},
    rendering::{Interaction, Retained},
    style::control_height,
    tokens::BODY,
    uia::Kind,
};
use std::{borrow::Cow, rc::Rc};
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F as Color;
type Label<'a> = Cow<'a, str>;

fn row_height() -> f32 {
    control_height() + 4.
}
fn row_width(name: &str) -> f32 {
    label_width(name, BODY, WEIGHT_NORMAL).ceil() + 20.
}
fn tree_width<A>(row: &TreeItem<'_, A>) -> f32 {
    row_width(row.name) + 16. * row.depth as f32 + 32.
}
#[derive(Clone, PartialEq)]
struct ListRow {
    name: Rc<str>,
    selected: bool,
}
impl Retained for ListRow {
    type Visual = ButtonState;
    fn measure(&self, limits: Constraints) -> Size {
        let width = if limits.min_size().width == limits.max_size().width {
            limits.min_size().width
        } else {
            row_width(&self.name)
        };
        Size::new(width, row_height())
    }
    fn same_layout(&self, previous: &Self, limits: Constraints) -> bool {
        limits.min_size().width == limits.max_size().width || self.name == previous.name
    }
    fn interaction(&self) -> Option<Drag> {
        Some(Drag::Click)
    }
    fn describe(&self) -> (String, Kind) {
        (self.name.to_string(), Kind::ListItem(self.selected))
    }
    fn project(&self, state: &mut dyn Interaction) -> Self::Visual {
        state.button()
    }
    fn paint(&self, state: &ButtonState, surface: Surface<'_>, area: Rect) {
        crate::collections::list::paint_row(
            surface,
            area,
            &self.name,
            self.selected,
            state.hover,
            state.pressed,
        )
    }
}
pub(crate) fn list_row_value<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    key: Key,
    name: Label<'a>,
    id: A,
    mut read: impl FnMut() -> bool + 'static,
) -> Element<'a, A, P> {
    let name: Rc<str> = name.into();
    Element::bound(key, id, move || ListRow {
        name: name.clone(),
        selected: read(),
    })
}

pub fn list_row<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    name: impl Into<Label<'a>>,
    id: A,
    selected: bool,
) -> Element<'a, A, P> {
    let name: Label<'a> = name.into();
    Element::retained(
        id,
        ListRow {
            name: name.into(),
            selected,
        },
    )
}
pub fn grid_tile<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    name: impl Into<Label<'a>>,
    id: A,
    selected: bool,
    image: impl FnOnce(Surface<'_>, Rect, Color) + 'a,
) -> Element<'a, A, P> {
    Element::control(
        name.into(),
        |name, _| Size::new(row_width(name).max(96.), 64. + control_height()),
        move |name, ui, r| {
            ui.grid_tile(r, &name, id, selected, |ui, slot, ink| {
                image(ui.surface(), slot, ink)
            })
        },
    )
}
pub fn virtual_list<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    count: usize,
    pitch: f32,
    scroll: f32,
    mut item: impl FnMut(usize) -> Element<'a, A, P> + 'a,
) -> Element<'a, A, P> {
    Element::control(
        ListViewport::new(0., count, pitch),
        |view, _| Size::new(0., view.bottom()),
        move |_, ui, r| {
            ui.virtual_list(r, count, pitch, scroll, |ui, i, slot| {
                item(i).present(ui, slot)
            })
        },
    )
}
/// Recompute the column count and scroll extent from the assigned content width.
/// Tile dimensions are (minimum width, height) and gaps are (column, row).
pub fn virtual_grid<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    count: usize,
    tile: (f32, f32),
    gap: (f32, f32),
    scroll: f32,
    item: impl FnMut(usize) -> Element<'a, A, P> + 'a,
) -> Element<'a, A, P> {
    Element::control(
        item,
        move |_, limits| {
            let max = limits.max_size().width;
            let width = if max.is_finite() { max } else { tile.0 };
            let grid = GridViewport::new((0., 0., width), count, tile, gap);
            Size::new(width, grid.bottom())
        },
        move |mut item, ui, r| {
            let grid = GridViewport::new((r.left, r.top, r.right - r.left), count, tile, gap);
            ui.virtual_grid(grid, scroll, |ui, i, slot| item(i).present(ui, slot))
        },
    )
}
/// Visible tree nodes in depth-first order. The tree allocates a row per node
/// and derives the accessible parent from its depth. Omit collapsed descendants.
pub fn tree<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    key: impl Into<Key>,
    name: &'a str,
    rows: impl IntoIterator<Item = TreeItem<'a, A>>,
) -> Element<'a, A, P> {
    let key = key.into();
    let rows: Vec<_> = rows.into_iter().collect();
    Element::control(
        rows,
        |rows, limits| {
            let width = if limits.min_size().width == limits.max_size().width {
                limits.min_size().width
            } else {
                rows.iter().map(tree_width).fold(0., f32::max)
            };
            Size::new(width, rows.len() as f32 * row_height())
        },
        move |rows, ui, r| {
            let h = row_height();
            let rows = rows.into_iter().enumerate().map(|(index, row)| {
                (
                    rect_f(r.left, r.top + index as f32 * h, r.right - r.left, h),
                    row,
                )
            });
            ui.tree_view(key, name, rows)
        },
    )
}
pub fn tree_item<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    item: TreeItem<'a, A>,
) -> Element<'a, A, P> {
    Element::control(
        item,
        |item, _| Size::new(tree_width(item), row_height()),
        |item, ui, r| ui.tree_item(r, item),
    )
}
pub fn list_item<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    item: ListItem<'_, A>,
    thumbnail: Element<'a, A, P>,
) -> Element<'a, A, P> {
    let name = item.name.to_owned();
    let actions = item
        .actions
        .map(|items| items.map(|(id, title)| (id, title.to_owned())));
    let (id, select) = (item.select.0, item.select.1.to_owned());
    let selected_label = item.selected_label.to_owned();
    let selected = item.selected;
    let custom = actions.is_some();
    thumbnail.wrap_child(
        move |_, _| Size::new(if custom { 352. } else { 192. }, 64.),
        |child, key, r| child.section(key, crate::collections::thumbnail::slot(r)),
        move |thumbnail, ui, r| {
            in_card(ui, r, |ui, r| {
                let tile = ui.list_item(
                    r.top,
                    ListItem {
                        name: &name,
                        actions: actions
                            .as_ref()
                            .map(|a| a.each_ref().map(|(id, s)| (*id, s.as_str()))),
                        select: (id, &select),
                        selected_label: &selected_label,
                        selected,
                    },
                );
                thumbnail.present(ui, tile)
            })
        },
        true,
    )
}
