//! Built-in crosshairs shared by the preset page and command handler.
use center_dot::config::{Config, Cross, Preset, Shape, Style};

pub const COUNT: usize = 4;

pub fn builtins(c: &Config) -> [Preset; COUNT] {
    let make = |name: &str, cross: Cross, outline_enabled| Preset {
        name: name.into(),
        style: Style {
            shape: Shape::Cross,
            cross,
            outline_enabled,
            ..Default::default()
        },
    };
    [
        make(c.tr("经典十字", "Classic"), Cross::default(), true),
        make(
            c.tr("紧凑带点", "Compact dot"),
            Cross {
                arm: 4,
                gap: 8,
                dot: true,
                ..Default::default()
            },
            true,
        ),
        make(
            c.tr("T 形", "T shape"),
            Cross {
                arm: 7,
                gap: 4,
                tee: true,
                ..Default::default()
            },
            true,
        ),
        make(
            c.tr("短臂带点", "Short arms"),
            Cross {
                arm: 2,
                thickness: 3,
                gap: 8,
                dot: true,
                diameter: 1,
                ..Default::default()
            },
            false,
        ),
    ]
}
