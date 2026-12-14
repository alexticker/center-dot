//! Exercise control painting, hit testing and accessibility in the same projection.

pub(crate) mod actions;
pub(crate) mod advanced;
pub(crate) mod canvas;
pub(crate) mod collections;
pub(crate) mod color;
pub(crate) mod editors;
pub(crate) mod feedback;
pub(crate) mod flyouts;
pub(crate) mod navigation;

use crate::{
    ButtonContent, CommandItem as Item, DETAIL, Input, Pointer, ROW, SettingsCard, SettingsGroup,
    ShortcutButtons, ToggleLabels, Ui,
    draw::rect_f,
    input::{Navigation, Phase},
    rgb,
    uia::{Container, Kind, Node},
};
use canvas::{paint, paint_with};

type Window = Input<u8>;
type View<'a> = Ui<'a, u8, ()>;

fn semantics<A: Copy + PartialEq + std::fmt::Debug>(input: &Input<A>) -> Vec<Node> {
    input.semantic_nodes(|a| format!("{a:?}"), |_| false, |_| None)
}

fn node<'a>(nodes: &'a [Node], name: &str) -> &'a Node {
    nodes
        .iter()
        .find(|node| node.name() == name)
        .unwrap_or_else(|| panic!("Missing accessible item: {name}"))
}

fn click<A: Copy + PartialEq>(input: &mut Input<A>, x: f32, y: f32) -> Pointer<A> {
    input.pointer(Phase::Down, (x, y), None, |_| false);
    input.pointer(Phase::Up, (x, y), None, |_| false)
}
