use crate::{
    config::*,
    desktop::{Screen, selected},
    draw::*,
    mark::Bitmap,
    motion::{Motion, Track},
    theme::{ThemePalette, rgba},
};
use windows::Win32::Graphics::{
    Direct2D::{Common::*, *},
    DirectWrite::*,
};

pub const WIDTH: i32 = 760;
pub const HEIGHT: i32 = 540;
pub const MIN_WIDTH: i32 = 680;
pub const MIN_HEIGHT: i32 = 340;
pub const MENU_W: i32 = 206;
pub const MENU_H: i32 = 126;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Mark,
    Presets,
    Display,
    General,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Arm,
    Thickness,
    Gap,
    Diameter,
    Size,
    Opacity,
    Outline,
    X,
    Y,
}
impl Field {
    pub fn bounds(self) -> (i32, i32) {
        match self {
            Self::Size => (1, 20),
            Self::Opacity => (10, 100),
            Self::Outline => (1, 3),
            Self::Arm => (1, 24),
            Self::Thickness => (1, 8),
            Self::Gap => (0, 32),
            Self::Diameter => (1, 12),
            Self::X | Self::Y => (-MAX_OFFSET, MAX_OFFSET),
        }
    }
    pub fn slider_bounds(self) -> (i32, i32) {
        match self {
            Self::X | Self::Y => (-256, 256),
            _ => self.bounds(),
        }
    }
    fn fraction(self, value: i32) -> f32 {
        let (lo, hi) = self.slider_bounds();
        (value.clamp(lo, hi) - lo) as f32 / (hi - lo) as f32
    }
    pub fn get(self, c: &Config) -> i32 {
        match self {
            Self::Arm => c.style.cross.arm,
            Self::Thickness => c.style.cross.thickness,
            Self::Gap => c.style.cross.gap,
            Self::Diameter => c.style.cross.diameter,
            Self::Size => c.style.size,
            Self::Opacity => c.style.opacity,
            Self::Outline => c.style.outline,
            Self::X => c.x,
            Self::Y => c.y,
        }
    }
    pub fn set(self, c: &mut Config, value: i32) {
        let (min, max) = self.bounds();
        let field = match self {
            Self::Arm => &mut c.style.cross.arm,
            Self::Thickness => &mut c.style.cross.thickness,
            Self::Gap => &mut c.style.cross.gap,
            Self::Diameter => &mut c.style.cross.diameter,
            Self::Size => &mut c.style.size,
            Self::Opacity => &mut c.style.opacity,
            Self::Outline => &mut c.style.outline,
            Self::X => &mut c.x,
            Self::Y => &mut c.y,
        };
        *field = value.clamp(min, max);
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorTarget {
    Main,
    Outline,
    Center,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Page(Page),
    Show,
    Zoom,
    Background,
    Shape(Shape),
    Color(u32),
    Picker(ColorTarget),
    ToggleT,
    ToggleDot,
    ToggleOutline,
    LinkColor,
    UsePreset(usize),
    SavePreset,
    RenamePreset(usize),
    DeletePreset(usize),
    Slide(Field),
    Number(Field),
    Step(Field, i32),
    Reset,
    Monitor(i32),
    Center,
    Launch,
    StartShown,
    AutoCheck,
    CheckUpdate,
    InstallUpdate,
    Theme(ThemeMode),
    English(bool),
    Record,
    ClearKey,
    ResetKey,
    Open,
    Exit,
}
#[derive(Clone, Copy)]
pub struct Hit {
    pub area: D2D_RECT_F,
    pub action: Action,
}
impl Hit {
    pub fn value(self, x: f32) -> i32 {
        if let Action::Slide(field) = self.action {
            let (a, b) = field.slider_bounds();
            let fraction = (x - self.area.left - 10.) / (self.area.right - self.area.left - 20.);
            a + (fraction.clamp(0., 1.) * (b - a) as f32).round() as i32
        } else {
            0
        }
    }
}

#[derive(Default)]
pub struct Input {
    pub clip_top: f32,
    pub hits: Vec<Hit>,
    pub motion: Motion,
    pub hover: Option<Action>,
    pub down: Option<Hit>,
    pub focus: Option<Action>,
}
impl Input {
    pub fn at(&self, x: f32, y: f32) -> Option<Hit> {
        self.hits
            .iter()
            .copied()
            .find(|h| (y >= self.clip_top || h.action.fixed()) && hit_test(h.area, x, y))
    }
    pub fn advance(&mut self, delta: isize) {
        let n = self.hits.len();
        if n == 0 {
            return;
        }
        let i = self
            .hits
            .iter()
            .position(|h| Some(h.action) == self.focus)
            .map(|i| (i as isize + delta).rem_euclid(n as isize) as usize)
            .unwrap_or(if delta > 0 { 0 } else { n - 1 });
        self.focus = Some(self.hits[i].action);
    }
}
impl Action {
    pub fn fixed(self) -> bool {
        matches!(
            self,
            Self::Page(_) | Self::Show | Self::Zoom | Self::Background
        )
    }
}

pub fn mark_growth(height: f32) -> f32 {
    ((height - HEIGHT as f32) * 0.4).clamp(0., 210.)
}

const GROUP_GAP: f32 = 12.;
const ROW: f32 = 56.;
const DETAIL: f32 = 46.;

#[derive(Clone, Copy)]
struct MarkGroup {
    top: f32,
    children: usize,
    pitch: f32,
}

impl MarkGroup {
    fn bottom(self) -> f32 {
        self.top + ROW + self.children as f32 * self.pitch
    }

    // Existing controls use the top of a 56 DIP row as their vertical origin.
    fn row(self, index: usize) -> f32 {
        debug_assert!(index <= self.children);
        if index == 0 {
            self.top
        } else {
            self.top + (ROW + self.pitch) / 2. + (index - 1) as f32 * self.pitch
        }
    }
}

struct MarkLayout {
    appearance: MarkGroup,
    geometry: Option<MarkGroup>,
    center: Option<MarkGroup>,
    outline: MarkGroup,
    actions: f32,
}

impl MarkLayout {
    fn new(s: &Style, height: f32) -> Self {
        let mut top = 196. + mark_growth(height);
        let mut group = |children, pitch| {
            let g = MarkGroup {
                top,
                children,
                pitch,
            };
            top = g.bottom() + GROUP_GAP;
            g
        };
        let cross = s.shape == Shape::Cross;
        let appearance = group(if cross { 2 } else { 3 }, ROW);
        let geometry = cross.then(|| group(3, ROW));
        let center = cross.then(|| {
            let rows = if s.cross.dot {
                2 + usize::from(s.cross.dot_color.is_some())
            } else {
                0
            };
            group(rows, DETAIL)
        });
        let outline = group(if s.outline_enabled { 2 } else { 0 }, DETAIL);
        Self {
            appearance,
            geometry,
            center,
            outline,
            actions: top,
        }
    }
}

// All scroll positions and input coordinates are in device-independent pixels.
#[derive(Clone, Copy)]
pub struct ScrollBar {
    pub limit: f32,
    origin: f32,
    pub top: f32,
    length: f32,
    travel: f32,
}

impl ScrollBar {
    fn new(height: f32, content: f32, offset: f32) -> Self {
        let limit = (content - height).max(0.);
        let track = (height - 16.).max(0.);
        let length = track * (height / content).min(1.);
        let travel = track - length;
        let top = 8. + travel * offset.clamp(0., limit) / limit.max(f32::EPSILON);
        Self {
            origin: 8.,
            limit,
            top,
            length,
            travel,
        }
    }

    pub fn grab(self, y: f32) -> f32 {
        let dy = y - self.top;
        if (0. ..=self.length).contains(&dy) {
            dy
        } else {
            self.length / 2.
        }
    }

    pub fn offset(self, y: f32, grab: f32) -> f32 {
        ((y - grab - self.origin) / self.travel.max(f32::EPSILON)).clamp(0., 1.) * self.limit
    }
}

pub struct View {
    pub scroll: f32,
    pub scroll_grab: Option<f32>,
    pub page: Page,
    pub visible: bool,
    pub zoom: bool,
    pub light: bool,
    pub launch: bool,
    pub recording: bool,
    pub number: Option<(Field, crate::edit::Edit)>,
    pub key_ok: bool,
    pub saved: bool,
    pub update: crate::update::State,
    pub overlay_ok: bool,
}
impl View {
    fn updates_y(&self) -> f32 {
        if self.key_ok { 364. } else { 388. }
    }
    pub fn clip_top(&self, height: f32) -> f32 {
        if self.page == Page::Mark {
            192. + mark_growth(height)
        } else {
            0.
        }
    }
    pub fn reveal_group(&mut self, action: Action, style: &Style, height: f32) {
        let layout = MarkLayout::new(style, height);
        let (top, bottom) = match action {
            Action::ToggleOutline if style.outline_enabled => {
                (layout.outline.top, layout.outline.bottom())
            }
            Action::ToggleDot | Action::LinkColor if style.cross.dot => {
                let Some(center) = layout.center else { return };
                if action == Action::LinkColor && style.cross.dot_color.is_some() {
                    (center.row(2), center.bottom())
                } else if action == Action::ToggleDot {
                    (center.top, center.bottom())
                } else {
                    return;
                }
            }
            _ => return,
        };
        let desired = (bottom + 4. - height).min(top - self.clip_top(height) - 4.);
        self.scroll = self.scroll.max(desired);
    }
    pub fn scrollbar(&self, c: &Config, height: f32) -> ScrollBar {
        let content = match self.page {
            Page::Mark => MarkLayout::new(&c.style, height).actions + 32. + 12.,
            Page::Presets => {
                112. + 68. * (crate::presets::COUNT + c.presets.len()) as f32
                    + if c.presets.is_empty() { 0. } else { 36. }
            }
            Page::Display => 434. + 32. + 12.,
            Page::General => self.updates_y() + 71. + 68. + 12.,
        };
        let clip = self.clip_top(height);
        let mut bar = ScrollBar::new(height - clip, content - clip, self.scroll);
        bar.origin += clip;
        bar.top += clip;
        bar
    }
    pub fn new(visible: bool) -> Self {
        Self {
            scroll: 0.,
            scroll_grab: None,
            page: Page::Mark,
            visible,
            zoom: true,
            light: false,
            launch: crate::autostart::is_enabled(),
            recording: false,
            number: None,
            key_ok: true,
            saved: true,
            update: Default::default(),
            overlay_ok: true,
        }
    }
}

pub struct Painter<'a> {
    pub rt: &'a ID2D1DCRenderTarget,
    pub dw: &'a IDWriteFactory,
    pub pal: &'a ThemePalette,
    pub input: &'a mut Input,
    pub scale: f32,
    pub width: f32,
    pub height: f32,
}
const LEFT: f32 = 192.;

type Color = D2D1_COLOR_F;
fn rgb(c: u32) -> Color {
    rgba((c >> 16) as u8, (c >> 8) as u8, c as u8, 1.)
}
fn flag(b: bool) -> f32 {
    if b { 1. } else { 0. }
}

impl Painter<'_> {
    fn right(&self) -> f32 {
        self.width - 24.
    }
    fn card_width(&self) -> f32 {
        self.right() - LEFT
    }
    fn label(&self, text: &str, area: D2D_RECT_F, size: f32, color: Color) {
        draw_text(
            self.rt,
            self.dw,
            text,
            area,
            size,
            WEIGHT_NORMAL,
            color,
            ALIGN_LEFT,
        );
    }
    fn centered(&self, text: &str, area: D2D_RECT_F, size: f32, color: Color) {
        draw_text(
            self.rt,
            self.dw,
            text,
            area,
            size,
            WEIGHT_MEDIUM,
            color,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        );
    }
    fn hit(&mut self, area: D2D_RECT_F, a: Action) -> (f32, bool) {
        self.input.hits.push(Hit { area, action: a });
        (
            self.input
                .motion
                .sample(Track::Hover(a), flag(self.input.hover == Some(a))),
            self.input.down.is_some_and(|h| h.action == a),
        )
    }
    fn button(&mut self, r: D2D_RECT_F, label: &str, a: Action, accent: bool) {
        let (over, down) = self.hit(r, a);
        draw_fluent_button(self.rt, self.dw, r, label, accent, over, down, self.pal);
    }
    fn row(&self, y: f32, icon: &str, name: &str) {
        self.settings_card(y, icon, name, None);
    }
    fn settings_card(&self, y: f32, icon: &str, name: &str, description: Option<&str>) {
        let h = if description.is_some() { 68. } else { 56. };
        draw_fluent_card(
            self.rt,
            rect_f(LEFT, y, self.card_width(), h),
            0.,
            false,
            self.pal,
        );
        draw_fluent_icon(
            self.rt,
            self.dw,
            icon,
            rect_f(LEFT + 16., y, 24., h),
            18.,
            self.pal.text_primary,
        );
        let x = LEFT + 54.;
        let title = if let Some(desc) = description {
            self.label(
                desc,
                rect_f(x, y + 36., 330., 18.),
                12.,
                self.pal.text_secondary,
            );
            rect_f(x, y + 14., 330., 20.)
        } else {
            rect_f(x, y, 180., h)
        };
        self.label(name, title, 14., self.pal.text_primary);
    }
    fn switch(&mut self, c: &Config, y: f32, right: f32, a: Action, state: bool) {
        let (over, down) = self.hit(rect_f(right - 82., y - 19., 86., 38.), a);
        let label = if state {
            c.tr("开", "On")
        } else {
            c.tr("关", "Off")
        };
        draw_fluent_toggle_animated(
            self.rt,
            self.dw,
            rect_f(right - 40., y - 10., 40., 20.),
            label,
            self.input.motion.sample(Track::Position(a), flag(state)),
            over,
            self.input.motion.sample(Track::Press(a), flag(down)),
            self.pal,
        );
    }
    fn segmented(&mut self, y: f32, w: f32, items: &[(&str, Action)], active: Action) {
        let w = w.min((self.right() - 19. - 312.) / items.len() as f32);
        let x = self.right() - 19. - items.len() as f32 * w;
        let outer = rect_f(x - 3., y + 12., w * items.len() as f32 + 6., 32.);
        fill_rounded_rect(self.rt, outer, 4., self.pal.control_recessed);
        stroke_rounded_rect(self.rt, outer, 4., 1., self.pal.control_border);
        let target = items.iter().position(|&(_, a)| active == a).unwrap_or(0) as f32;
        let pos = self
            .input
            .motion
            .sample(Track::Position(items[0].1), target);
        fill_rounded_rect(
            self.rt,
            rect_f(x + pos * w, y + 15., w, 26.),
            3.,
            self.pal.accent,
        );
        for (i, &(label, action)) in items.iter().enumerate() {
            let r = rect_f(x + i as f32 * w, y + 15., w, 26.);
            let (over, down) = self.hit(r, action);
            let selected = (1. - (pos - i as f32).abs()).max(0.);
            let mut hover = self.pal.subtle_hover;
            hover.a *= over.max(flag(down)) * (1. - selected);
            if hover.a > 0. {
                fill_rounded_rect(self.rt, r, 4., hover);
            }
            let color = lerp_color(self.pal.text_primary, self.pal.accent_text, selected);
            draw_text(
                self.rt,
                self.dw,
                label,
                r,
                12.5,
                if selected > 0.5 {
                    WEIGHT_MEDIUM
                } else {
                    WEIGHT_NORMAL
                },
                color,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            );
        }
    }
    fn slider(&mut self, c: &Config, v: &View, field: Field, y: f32) {
        const BOX_WIDTH: f32 = 72.;
        let box_left = self.right() - 16. - BOX_WIDTH;
        // Leave 8 DIPs between the thumb at its maximum and the input.
        let end = box_left - 10. - 8.;
        let x = 380.;
        let value = field.get(c);
        let (over, down) = self.hit(
            rect_f(x - 10., y + 9., end + 20. - x, 38.),
            Action::Slide(field),
        );
        draw_fluent_slider(
            self.rt,
            rect_f(x, y + 18., end - x, 20.),
            field.fraction(value),
            over,
            self.input
                .motion
                .sample(Track::Press(Action::Slide(field)), flag(down)),
            self.pal,
            None,
        );
        let edit = v
            .number
            .as_ref()
            .filter(|(f, _)| *f == field)
            .map(|(_, e)| e);
        self.text_box(
            rect_f(box_left, y + 12., BOX_WIDTH, 32.),
            Action::Number(field),
            &value.to_string(),
            edit,
            if field == Field::Opacity { "%" } else { "px" },
        );
    }

    fn mark_bitmap(&self, b: &Bitmap, cx: f32, cy: f32, zoom: f32) {
        let w = b.width as f32 * zoom;
        let h = b.height as f32 * zoom;
        let r = rect_f(
            (cx * self.scale - w / 2.).round() / self.scale,
            (cy * self.scale - h / 2.).round() / self.scale,
            w / self.scale,
            h / self.scale,
        );
        self.bitmap(b, r, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR);
    }
    fn bitmap(&self, b: &Bitmap, r: D2D_RECT_F, mode: D2D1_BITMAP_INTERPOLATION_MODE) {
        let props = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.,
            dpiY: 96.,
        };
        unsafe {
            if let Ok(src) = self.rt.CreateBitmap(
                D2D_SIZE_U {
                    width: b.width as u32,
                    height: b.height as u32,
                },
                Some(b.pixels.as_ptr().cast()),
                4 * b.width as u32,
                &props,
            ) {
                self.rt.DrawBitmap(&src, Some(&r), 1., mode, None);
            }
        }
    }

    fn preview_growth(&self) -> f32 {
        (self.height - HEIGHT as f32).clamp(0., 320.)
    }

    fn preview(&mut self, c: &Config, v: &View, m: &Screen) {
        let extra = mark_growth(self.height);
        let cy = 124. + extra / 2.;
        let (bg, fg, muted, grid) = if v.light {
            (rgb(0xfafafa), rgb(0x222530), rgb(0x606773), rgb(0xd4d7dd))
        } else {
            (rgb(0x1b2029), rgb(0xf9fafb), rgb(0xb2bdcd), rgb(0x383f4c))
        };
        let area = rect_f(LEFT, 62., self.card_width(), 124. + extra);
        fill_rounded_rect(self.rt, area, 7., bg);
        stroke_rounded_rect(self.rt, area, 7., 1., self.pal.card_border);
        let cx = LEFT + self.card_width() / 2.;
        let columns = ((self.card_width() / 2. - 12.) / 16.) as i32;
        let rows = ((cy - 74.) / 16.) as i32;
        for ix in -columns..=columns {
            for iy in -rows..=rows {
                if ix.abs() <= 3 && iy.abs() <= 3
                    || (ix.abs() > columns - 7 && iy.abs() >= rows - 1)
                {
                    continue;
                }
                fill_rounded_rect(
                    self.rt,
                    rect_f(
                        cx + ix as f32 * 16. - 0.8,
                        cy + iy as f32 * 16. - 0.8,
                        1.6,
                        1.6,
                    ),
                    0.8,
                    grid,
                );
            }
        }
        self.label(
            c.tr("实时预览", "Live preview"),
            rect_f(LEFT + 16., 73., 120., 26.),
            12.,
            muted,
        );
        let bitmap = m.bitmap(c);
        let zoom = if v.zoom {
            ((104. + extra) * self.scale / bitmap.width.max(bitmap.height) as f32)
                .floor()
                .clamp(1., 8.)
        } else {
            1.
        };
        self.mark_bitmap(&bitmap, cx, cy, zoom);
        let res = format!("{} × {}", m.width(), m.height());
        self.label(
            &res,
            rect_f(LEFT + 16., 151. + extra, 138., 26.),
            12.,
            muted,
        );
        for (action, r) in [
            (
                Action::Background,
                rect_f(self.right() - 46., 75., 34., 30.),
            ),
            (
                Action::Zoom,
                rect_f(self.right() - 60., 146. + extra, 48., 30.),
            ),
        ] {
            let (over, _) = self.hit(r, action);
            fill_rounded_rect(
                self.rt,
                r,
                5.,
                Color {
                    a: 0.19 + over * 0.16,
                    ..lerp_color(fg, self.pal.accent, 0.55)
                },
            );
            if action == Action::Zoom {
                self.centered(&format!("{zoom}×"), r, 13., fg);
            } else {
                draw_fluent_icon(
                    self.rt,
                    self.dw,
                    if v.light { "\u{E708}" } else { "\u{E706}" },
                    r,
                    16.,
                    fg,
                );
            }
        }
    }

    fn mark_group(&self, group: MarkGroup) {
        let height = group.bottom() - group.top;
        draw_fluent_card(
            self.rt,
            rect_f(LEFT, group.top, self.card_width(), height),
            0.,
            false,
            self.pal,
        );
        for i in 0..group.children {
            let y = group.top + ROW + i as f32 * group.pitch;
            let inset = if group.pitch == DETAIL && i > 0 {
                54.
            } else {
                16.
            };
            fill_rect(
                self.rt,
                rect_f(LEFT + inset, y - 0.5, self.card_width() - inset - 16., 1.),
                self.pal.card_border,
            );
        }
    }

    fn mark_label(&self, y: f32, icon: &str, name: &str) {
        if !icon.is_empty() {
            draw_fluent_icon(
                self.rt,
                self.dw,
                icon,
                rect_f(LEFT + 16., y, 24., ROW),
                18.,
                self.pal.text_primary,
            );
        }
        self.label(
            name,
            rect_f(LEFT + 54., y, 180., ROW),
            14.,
            self.pal.text_primary,
        );
    }

    fn mark_page(&mut self, c: &Config, v: &View) {
        use Action::*;
        let t = |a, b| c.tr(a, b);
        let s = &c.style;
        let layout = MarkLayout::new(s, self.height);
        let appearance = layout.appearance;
        self.mark_group(appearance);
        self.mark_label(appearance.top, "\u{E9E9}", t("样式", "Style"));
        self.segmented(
            appearance.top,
            84.,
            &[
                (t("圆点", "Dot"), Shape(crate::config::Shape::Dot)),
                (t("空心圆", "Ring"), Shape(crate::config::Shape::Ring)),
                (t("十字", "Cross"), Shape(crate::config::Shape::Cross)),
                (
                    t("圆环加点", "Ring + dot"),
                    Shape(crate::config::Shape::Bullseye),
                ),
            ],
            Shape(c.style.shape),
        );
        let y = appearance.row(1);
        self.mark_label(y, "\u{E790}", t("主色", "Color"));
        for (i, color) in COLORS.into_iter().enumerate() {
            let x = self.right() - 336. + i as f32 * 37.;
            let (hover, _) = self.hit(rect_f(x - 17., y + 10., 34., 36.), Color(color));
            let r = rect_f(x - 10., y + 18., 20., 20.);
            fill_rounded_rect(self.rt, r, 10., rgb(color));
            stroke_rounded_rect(self.rt, r, 10., 1., self.pal.control_border);
            if c.style.color == color || hover > 0. {
                stroke_rounded_rect(
                    self.rt,
                    rect_f(x - 13.5, y + 14.5, 27., 27.),
                    13.5,
                    1.6,
                    if c.style.color == color {
                        self.pal.text_primary
                    } else {
                        self.pal.text_muted
                    },
                );
            }
        }
        self.button(
            rect_f(self.right() - 86., y + 12., 70., 32.),
            t("自定义", "Custom"),
            Picker(ColorTarget::Main),
            !COLORS.contains(&c.style.color),
        );
        let y = appearance.row(2);
        self.mark_label(y, "\u{E793}", t("不透明度", "Opacity"));
        self.slider(c, v, Field::Opacity, y);
        if let Some(geometry) = layout.geometry {
            self.mark_group(geometry);
            let mut y = geometry.top;
            for (field, icon, name) in [
                (Field::Arm, "\u{E740}", t("单臂长度", "Arm length")),
                (Field::Thickness, "", t("线宽", "Thickness")),
                (Field::Gap, "\u{E8AB}", t("中心间隙", "Center gap")),
            ] {
                self.mark_label(y, icon, name);
                if field == Field::Thickness {
                    for (dy, h) in [(-6., 1.), (-2., 2.), (3., 3.)] {
                        fill_rounded_rect(
                            self.rt,
                            rect_f(LEFT + 20., y + 28. + dy, 16., h),
                            h / 2.,
                            self.pal.text_primary,
                        );
                    }
                }
                self.slider(c, v, field, y);
                y += ROW;
            }
            self.mark_label(y, "", t("T 形", "T shape"));
            for (dx, dy, w, h) in [
                (-8., -0.75, 6., 1.5),
                (2., -0.75, 6., 1.5),
                (-0.75, 2., 1.5, 6.),
            ] {
                fill_rounded_rect(
                    self.rt,
                    rect_f(LEFT + 28. + dx, y + 26. + dy, w, h),
                    0.65,
                    self.pal.text_primary,
                );
            }
            self.switch(c, y + 28., self.right() - 16., ToggleT, s.cross.tee);
        } else {
            let y = appearance.row(3);
            self.mark_label(y, "\u{E740}", t("尺寸", "Size"));
            self.slider(c, v, Field::Size, y);
        }

        let right = self.right() - 16.;
        if let Some(center) = layout.center {
            self.mark_group(center);
            self.mark_label(center.top, "\u{EA3B}", t("中心点", "Center dot"));
            self.switch(c, center.top + 28., right, ToggleDot, s.cross.dot);
            if s.cross.dot {
                let y = center.row(1);
                self.mark_label(y, "", t("直径", "Diameter"));
                self.slider(c, v, Field::Diameter, y);
                let y = center.row(2);
                self.mark_label(y, "", t("跟随主色", "Match main color"));
                self.switch(c, y + 28., right, LinkColor, s.cross.dot_color.is_none());
                if let Some(color) = s.cross.dot_color {
                    self.color_row(c, center.row(3), color, ColorTarget::Center);
                }
            }
        }
        let outline = layout.outline;
        self.mark_group(outline);
        self.mark_label(outline.top, "\u{EA3A}", t("描边", "Outline"));
        self.switch(
            c,
            outline.top + 28.,
            right,
            ToggleOutline,
            s.outline_enabled,
        );
        if s.outline_enabled {
            let y = outline.row(1);
            self.mark_label(y, "", t("粗细", "Thickness"));
            self.slider(c, v, Field::Outline, y);
            self.color_row(c, outline.row(2), s.outline_color, ColorTarget::Outline);
        }
        let y = layout.actions;
        self.button(
            rect_f(self.right() - 248., y, 130., 32.),
            t("保存为预设", "Save preset"),
            SavePreset,
            true,
        );
        self.button(
            rect_f(self.right() - 110., y, 110., 32.),
            t("恢复默认", "Reset style"),
            Reset,
            false,
        );
    }

    fn color_row(&mut self, c: &Config, y: f32, color: u32, target: ColorTarget) {
        self.mark_label(y, "", c.tr("颜色", "Color"));
        let cx = self.right() - 36.;
        let action = Action::Picker(target);
        let cy = y + 28.;
        let (hover, down) = self.hit(rect_f(cx - 104., cy - 19., 124., 38.), action);
        draw_text(
            self.rt,
            self.dw,
            &format!("#{color:06X}"),
            rect_f(cx - 104., cy - 14., 80., 28.),
            13.,
            WEIGHT_NORMAL,
            self.pal.text_secondary,
            DWRITE_TEXT_ALIGNMENT_TRAILING,
        );
        let circle = |r: f32| rect_f(cx - r, cy - r, r * 2., r * 2.);
        let press = self.input.motion.sample(Track::Press(action), flag(down));
        let radius = 10. + hover - 1.5 * press;
        fill_rounded_rect(self.rt, circle(radius), radius, rgb(color));
        stroke_rounded_rect(
            self.rt,
            circle(radius),
            radius,
            1.,
            self.pal.control_strong_border,
        );
        let mut ring = self.pal.text_primary;
        ring.a *= if self.input.focus == Some(action) {
            1.
        } else {
            hover * 0.65
        };
        if ring.a > 0. {
            stroke_rounded_rect(self.rt, circle(14.), 14., 1.5, ring);
        }
    }

    fn text_box(
        &mut self,
        r: D2D_RECT_F,
        a: Action,
        value: &str,
        edit: Option<&crate::edit::Edit>,
        unit: &str,
    ) {
        let (over, _) = self.hit(r, a);
        let p = self.pal;
        let surface = if p.is_dark {
            rgb(0x202020)
        } else {
            rgb(0xffffff)
        };
        fill_rounded_rect(
            self.rt,
            r,
            4.,
            if edit.is_some() {
                surface
            } else {
                lerp_color(p.card_bg, p.card_bg_hover, over)
            },
        );
        stroke_rounded_rect(self.rt, r, 4., 1., p.control_border);
        let line = if edit.is_some() { 2. } else { 1. };
        fill_rounded_rect(
            self.rt,
            rect_f(r.left + 2., r.bottom - line, r.right - r.left - 4., line),
            line / 2.,
            if edit.is_some() {
                p.accent
            } else {
                p.control_elevation_edge
            },
        );
        let text = edit.map_or(value, |e| &e.text);
        let advance = 8.;
        let width = text.len() as f32 * advance;
        let start = r.right - 28. - width;
        let selected = edit.is_some_and(|e| e.selected);
        if let Some(e) = edit {
            if selected {
                fill_rounded_rect(
                    self.rt,
                    rect_f(start - 1., r.top + 5., width + 2., 22.),
                    2.,
                    p.accent,
                );
            } else {
                fill_rect(
                    self.rt,
                    rect_f(start + e.caret as f32 * advance, r.top + 7., 1., 18.),
                    p.text_primary,
                );
            }
        }
        for (i, ch) in text.chars().enumerate() {
            self.centered(
                &ch.to_string(),
                rect_f(start + (i as f32 + 0.5) * advance - 6.5, r.top, 13., 32.),
                14.,
                if selected {
                    p.accent_text
                } else {
                    p.text_primary
                },
            );
        }
        self.label(
            unit,
            rect_f(r.right - 24., r.top, 22., 32.),
            13.,
            p.text_secondary,
        );
    }

    fn display(&mut self, c: &Config, v: &View, screens: &[Screen]) {
        let t = |a, b| c.tr(a, b);
        let current = selected(screens, c);
        self.row(70., "\u{E7F4}", t("目标显示器", "Target display"));
        let i = screens
            .iter()
            .position(|m| m.name == current.name)
            .unwrap_or(0)
            + 1;
        let info = format!(
            "{} {i}  ·  {} × {}",
            if current.primary {
                t("主屏", "Primary")
            } else {
                t("屏幕", "Display")
            },
            current.width(),
            current.height()
        );
        let right = self.right() - if screens.len() > 1 { 62. } else { 16. };
        draw_text(
            self.rt,
            self.dw,
            &info,
            rect_f(right - 210., 70., 210., 56.),
            13.,
            WEIGHT_MEDIUM,
            self.pal.text_primary,
            DWRITE_TEXT_ALIGNMENT_TRAILING,
        );
        if screens.len() > 1 {
            self.button(
                rect_f(self.right() - 313., 82., 34., 32.),
                "‹",
                Action::Monitor(-1),
                false,
            );
            self.button(
                rect_f(self.right() - 50., 82., 34., 32.),
                "›",
                Action::Monitor(1),
                false,
            );
        }
        let extra = self.preview_growth();
        let base = rect_f(LEFT, 135., self.card_width(), 154. + extra);
        fill_rounded_rect(self.rt, base, 6., rgb(0x1b2029));
        let cx = LEFT + self.card_width() / 2.;
        let cy = 212. + extra / 2.;
        let w = ((112. + extra) * current.width() as f32 / current.height().max(1) as f32)
            .min((360. + 2. * extra).min(self.card_width() - 48.));
        let h = w * current.height() as f32 / current.width().max(1) as f32;
        let bounds = rect_f(cx - w / 2., cy - h / 2., w, h);
        stroke_rounded_rect(self.rt, bounds, 4., 1.5, rgb(0x8e99a9));
        fill_rect(self.rt, rect_f(cx - w / 2., cy - 0.5, w, 1.), rgb(0x475164));
        fill_rect(self.rt, rect_f(cx - 0.5, cy - h / 2., 1., h), rgb(0x475164));
        let scale = w / current.width().max(1) as f32;
        let dot = rect_f(
            cx + scale * c.x as f32 - 4.,
            cy + scale * c.y as f32 - 4.,
            8.,
            8.,
        );
        let on_screen = (-current.width() / 2..(current.width() + 1) / 2).contains(&c.x)
            && (-current.height() / 2..(current.height() + 1) / 2).contains(&c.y);
        if on_screen {
            fill_rounded_rect(self.rt, dot, 4., rgb(c.style.color));
            stroke_rounded_rect(self.rt, dot, 4., 1., rgb(0xeef0f3));
        }
        for (y, name, field) in [
            (306. + extra, t("水平偏移", "Horizontal offset"), Field::X),
            (365. + extra, t("垂直偏移", "Vertical offset"), Field::Y),
        ] {
            self.row(
                y,
                if field == Field::X {
                    "\u{E8AB}"
                } else {
                    "\u{E8CB}"
                },
                name,
            );
            self.slider(c, v, field, y);
        }
        if !on_screen {
            self.label(
                t(
                    "准星已移出目标显示器，可重新居中",
                    "Marker outside the selected display. Recenter to bring it back.",
                ),
                rect_f(LEFT, 434. + extra, self.card_width() - 122., 32.),
                12.,
                self.pal.text_secondary,
            );
        }
        self.button(
            rect_f(self.right() - 106., 434. + extra, 106., 32.),
            t("重新居中", "Recenter"),
            Action::Center,
            true,
        );
    }
    fn general(&mut self, c: &Config, v: &View) {
        let t = |a, b| c.tr(a, b);
        self.row(60., "\u{E945}", t("开机自动启动", "Launch at sign-in"));
        self.switch(c, 88., self.right() - 16., Action::Launch, v.launch);
        self.row(119., "\u{E890}", t("启动时显示准星", "Show on startup"));
        self.switch(
            c,
            147.,
            self.right() - 16.,
            Action::StartShown,
            c.show_at_launch,
        );
        self.row(181., "\u{E790}", t("应用主题", "Appearance"));
        let modes = [
            (t("跟随系统", "System"), Action::Theme(ThemeMode::System)),
            (t("浅色", "Light"), Action::Theme(ThemeMode::Light)),
            (t("深色", "Dark"), Action::Theme(ThemeMode::Dark)),
        ];
        self.segmented(181., 68., &modes, Action::Theme(c.theme));
        self.row(240., "\u{E774}", t("语言", "Language"));
        self.segmented(
            240.,
            80.,
            &[
                ("简体中文", Action::English(false)),
                ("English", Action::English(true)),
            ],
            Action::English(c.english),
        );
        self.row(302., "\u{E765}", t("显示 / 隐藏准星", "Toggle overlay"));
        let key = if v.recording {
            t("请按快捷键…", "Press keys…").to_string()
        } else {
            c.shortcut
                .map(Shortcut::label)
                .unwrap_or_else(|| t("设置快捷键", "Set shortcut").to_string())
        };
        let record_x = (self.right() - 352.).max(354.);
        self.button(
            rect_f(record_x, 314., self.right() - 188. - record_x, 32.),
            &key,
            Action::Record,
            v.recording,
        );
        self.button(
            rect_f(self.right() - 180., 314., 58., 32.),
            t("清除", "Clear"),
            Action::ClearKey,
            false,
        );
        self.button(
            rect_f(self.right() - 114., 314., 98., 32.),
            t("恢复默认", "Reset"),
            Action::ResetKey,
            false,
        );
        let updates_y = v.updates_y();
        if !v.key_ok {
            self.label(
                t(
                    "快捷键已被占用或不受支持，请重新设置",
                    "Shortcut unavailable. Choose another one.",
                ),
                rect_f(LEFT, 358., self.card_width(), 26.),
                12.,
                self.pal.accent,
            );
        }
        self.button(
            rect_f(self.right() - 105., 17., 105., 32.),
            t("退出应用", "Quit app"),
            Action::Exit,
            false,
        );
        self.settings_card(
            updates_y,
            "\u{E72C}",
            t("启动时检查更新", "Check at launch"),
            Some(t(
                "仅检查正式版本，安装前会先询问",
                "Check for stable releases. You choose when to install.",
            )),
        );
        self.switch(
            c,
            updates_y + 34.,
            self.right() - 16.,
            Action::AutoCheck,
            c.auto_check_updates,
        );
        self.update_card(c, v, updates_y + 71.);
    }

    fn update_card(&mut self, c: &Config, v: &View, y: f32) {
        use crate::update::{ARCH, Error, State, VERSION};
        let t = |a, b| c.tr(a, b);
        let status = match &v.update {
            State::Idle => t("从 GitHub 获取正式版本", "Stable releases on GitHub").into(),
            State::Unpublished => t("暂无正式版本", "No stable releases yet").into(),
            State::Checking => t("正在检查更新…", "Checking for updates…").into(),
            State::Current => t("已是最新版本", "You're up to date").into(),
            State::Available(pkg) => format!("{} {}", t("发现新版本", "Update available"), pkg.tag),
            State::Downloading(percent) => format!("{} {percent}%", t("正在下载", "Downloading")),
            State::Failed(e) => match e {
                Error::Network => t("网络连接失败，请重试", "Connection failed. Try again."),
                Error::RateLimit => t(
                    "GitHub 请求过多，请稍后重试",
                    "GitHub rate limit reached. Try later.",
                ),
                Error::NoAsset | Error::Missing => t(
                    "缺少适用于此系统的安装文件",
                    "No compatible download found.",
                ),
                Error::Invalid => t("版本信息无效", "Invalid release data."),
                Error::Checksum => t(
                    "无法验证文件，已停止更新",
                    "Verification failed. Update stopped.",
                ),
                Error::Install => t(
                    "更新失败，请检查目录写入权限",
                    "Update failed. Check folder permissions.",
                ),
            }
            .into(),
        };
        self.settings_card(
            y,
            "\u{E946}",
            &format!("CenterDot v{VERSION} ({ARCH})"),
            Some(&status),
        );
        let width = if c.english { 128. } else { 96. };
        let r = rect_f(self.right() - 16. - width, y + 18., width, 32.);
        match &v.update {
            State::Available(_) => self.button(
                r,
                t("更新并重启", "Update & restart"),
                Action::InstallUpdate,
                true,
            ),
            State::Checking | State::Downloading(_) => draw_fluent_button(
                self.rt,
                self.dw,
                r,
                t("请稍候…", "Please wait…"),
                false,
                0.,
                false,
                self.pal,
            ),
            _ => self.button(
                r,
                t("检查更新", "Check for updates"),
                Action::CheckUpdate,
                false,
            ),
        }
    }
    fn presets(&mut self, c: &Config, m: &Screen, scroll: f32) {
        let t = |a, b| c.tr(a, b);
        let right = self.right();
        self.button(
            rect_f(right - 148., 17., 148., 32.),
            t("保存当前准星", "Save current"),
            Action::SavePreset,
            true,
        );
        let builtins = crate::presets::builtins(c);
        let mut y = 61.;
        for (i, preset) in c.presets.iter().chain(&builtins).enumerate() {
            let custom = i < c.presets.len();
            if i == 0 || i == c.presets.len() {
                let title = if custom {
                    t("我的预设", "My presets")
                } else {
                    t("内置预设", "Built-in presets")
                };
                self.label(
                    title,
                    rect_f(LEFT, y, 240., 34.),
                    14.,
                    self.pal.text_secondary,
                );
                y += 36.;
            }
            let card = rect_f(LEFT, y, self.card_width(), 64.);
            draw_fluent_card(self.rt, card, 0., false, self.pal);
            let tile = rect_f(LEFT + 12., y + 8., 56., 48.);
            fill_rounded_rect(self.rt, tile, 5., rgb(0x202733));
            if y + 64. >= scroll && y <= self.height + scroll {
                let b = Bitmap::render(&preset.style, m.width(), m.height());
                let zoom = (40. * self.scale / b.width.max(b.height) as f32).min(3. * self.scale);
                self.mark_bitmap(&b, LEFT + 40., y + 32., zoom);
            }
            let available = if custom { right - 270. } else { right - 110. };
            let name_width = available - LEFT - 82.;
            let mut name = String::new();
            let mut used = 0.;
            for ch in preset.name.chars() {
                used += if ch.is_ascii() { 8. } else { 14. };
                if used > name_width - 14. {
                    name.push('…');
                    break;
                }
                name.push(ch);
            }
            self.label(
                &name,
                rect_f(LEFT + 82., y, name_width, 64.),
                14.,
                self.pal.text_primary,
            );
            if custom {
                self.button(
                    rect_f(right - 258., y + 16., 82., 32.),
                    t("重命名", "Rename"),
                    Action::RenamePreset(i),
                    false,
                );
                self.button(
                    rect_f(right - 168., y + 16., 68., 32.),
                    t("删除", "Delete"),
                    Action::DeletePreset(i),
                    false,
                );
            }
            let active = c.style == preset.style;
            let label = if active {
                t("使用中", "In use")
            } else {
                t("应用", "Apply")
            };
            self.button(
                rect_f(right - 92., y + 16., 76., 32.),
                label,
                Action::UsePreset(i),
                active,
            );
            y += 68.;
        }
    }

    fn focus(&self) {
        if matches!(
            self.input.focus,
            Some(Action::Number(_) | Action::Picker(ColorTarget::Center | ColorTarget::Outline))
        ) {
            return;
        }
        if let Some(h) = self.input.hits.iter().find(|h| {
            Some(h.action) == self.input.focus
                && (h.action.fixed() || h.area.top >= self.input.clip_top)
        }) {
            stroke_rounded_rect(self.rt, h.area, 4., 1.5, self.pal.text_primary);
        }
    }
    fn nav_crosshair(&self, area: D2D_RECT_F) {
        // The open ring needs a little more reach than the denser 16 DIP font icons.
        let cx = (area.left + area.right) / 2.;
        let cy = (area.top + area.bottom) / 2.;
        let ink = self.pal.text_primary;
        let radius = 6.30;
        let stroke = 1.35;
        let dot = 1.98;
        let reach = 9.46;
        let cap = stroke / 2.;
        let inner = radius - cap;
        let length = reach - inner;
        stroke_rounded_rect(
            self.rt,
            rect_f(cx - radius, cy - radius, radius * 2., radius * 2.),
            radius,
            stroke,
            ink,
        );
        fill_rounded_rect(
            self.rt,
            rect_f(cx - dot, cy - dot, dot * 2., dot * 2.),
            dot,
            ink,
        );
        for start in [-reach, inner] {
            fill_rounded_rect(
                self.rt,
                rect_f(cx + start, cy - cap, length, stroke),
                cap,
                ink,
            );
            fill_rounded_rect(
                self.rt,
                rect_f(cx - cap, cy + start, stroke, length),
                cap,
                ink,
            );
        }
    }
    pub fn settings(&mut self, c: &Config, v: &View, screens: &[Screen]) {
        self.input.hits.clear();
        let t = |a, b| c.tr(a, b);
        let (slide, opacity) = self.input.motion.begin(v.page);
        let nav = [
            (Page::Mark, "", t("准星", "Crosshair")),
            (Page::Presets, "\u{E734}", t("预设", "Presets")),
            (Page::Display, "\u{E7F4}", t("显示器", "Display")),
            (Page::General, "\u{E713}", t("常规", "General")),
        ];
        for (i, (page, glyph, title)) in nav.into_iter().enumerate() {
            let y = 17. + i as f32 * 42.;
            let r = rect_f(10., y, 158., 38.);
            let (hover, _) = self.hit(r, Action::Page(page));
            if v.page == page {
                fill_rounded_rect(self.rt, r, 5., self.pal.nav_selected_bg);
            } else if hover > 0. {
                let mut ink = self.pal.subtle_hover;
                ink.a *= hover;
                fill_rounded_rect(self.rt, r, 5., ink);
            }
            let icon = rect_f(23., y, 22., 38.);
            if page == Page::Mark {
                self.nav_crosshair(icon);
            } else {
                draw_fluent_icon(self.rt, self.dw, glyph, icon, 16., self.pal.text_primary);
            }
            draw_text(
                self.rt,
                self.dw,
                title,
                rect_f(55., y, 108., 38.),
                14.,
                if v.page == page {
                    WEIGHT_MEDIUM
                } else {
                    WEIGHT_NORMAL
                },
                self.pal.text_primary,
                ALIGN_LEFT,
            );
            if page == Page::General && matches!(v.update, crate::update::State::Available(_)) {
                fill_rounded_rect(self.rt, rect_f(146., y + 15., 8., 8.), 4., self.pal.accent);
            }
        }
        let selected_index = nav
            .iter()
            .position(|(page, _, _)| *page == v.page)
            .unwrap_or(0);
        let target = 28. + selected_index as f32 * 42.;
        let top = self.input.motion.sample(Track::Top, target);
        let bottom = self.input.motion.sample(Track::Bottom, target + 16.);
        fill_rounded_rect(
            self.rt,
            rect_f(11., top, 3., (bottom - top).max(3.)),
            1.5,
            self.pal.accent,
        );
        let status = if !v.saved {
            t("保存失败", "Save failed")
        } else if !v.overlay_ok {
            t("显示失败", "Display error")
        } else if !v.key_ok {
            t("快捷键不可用", "Key unavailable")
        } else if v.visible {
            t("准星已显示", "Visible")
        } else {
            t("准星已隐藏", "Hidden")
        };
        let color = if !v.saved || !v.key_ok || !v.overlay_ok {
            rgb(0xf49b35)
        } else if v.visible {
            self.pal.accent
        } else {
            self.pal.text_muted
        };
        fill_rounded_rect(self.rt, rect_f(24., self.height - 59., 8., 8.), 4., color);
        self.label(
            status,
            rect_f(40., self.height - 70., 142., 30.),
            13.,
            self.pal.text_primary,
        );
        if let Some(key) = c.shortcut {
            self.label(
                &key.label(),
                rect_f(24., self.height - 44., 156., 25.),
                12.,
                self.pal.text_secondary,
            );
        }
        let bar = v.scrollbar(c, self.height);
        let scroll = v.scroll.min(bar.limit);
        let pinned = v.page == Page::Mark;
        self.input.clip_top = v.clip_top(self.height);
        let slide = if pinned { slide } else { slide - scroll };
        let start = self.input.hits.len();
        use windows_numerics::Matrix3x2;
        let layer = if opacity < 1. {
            unsafe { self.rt.CreateLayer(None) }.ok()
        } else {
            None
        };
        if let Some(layer) = &layer {
            let params = D2D1_LAYER_PARAMETERS {
                contentBounds: rect_f(LEFT - 4., 0., self.card_width() + 8., self.height),
                maskTransform: Matrix3x2::identity(),
                opacity,
                ..Default::default()
            };
            unsafe {
                self.rt.PushLayer(&params, layer);
            }
        }
        unsafe {
            self.rt.SetTransform(&Matrix3x2::translation(0., slide));
        }
        draw_text(
            self.rt,
            self.dw,
            nav[selected_index].2,
            rect_f(LEFT, 8., 300., 50.),
            28.,
            WEIGHT_SEMIBOLD,
            self.pal.text_primary,
            ALIGN_LEFT,
        );
        match v.page {
            Page::Mark => {
                self.switch(c, 34., self.right() - 2., Action::Show, v.visible);
                self.preview(c, v, selected(screens, c));
                let first = self.input.hits.len();
                let clip = rect_f(
                    LEFT - 4.,
                    self.input.clip_top,
                    self.card_width() + 8.,
                    self.height - self.input.clip_top,
                );
                unsafe {
                    self.rt
                        .PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_ALIASED);
                    self.rt
                        .SetTransform(&Matrix3x2::translation(0., slide - scroll));
                }
                self.mark_page(c, v);
                unsafe {
                    self.rt.PopAxisAlignedClip();
                }
                for h in &mut self.input.hits[first..] {
                    h.area.top -= scroll;
                    h.area.bottom -= scroll;
                }
            }
            Page::Presets => self.presets(c, selected(screens, c), scroll),
            Page::Display => self.display(c, v, screens),
            Page::General => self.general(c, v),
        }
        unsafe {
            self.rt.SetTransform(&Matrix3x2::identity());
            if layer.is_some() {
                self.rt.PopLayer();
            }
        }
        for hit in &mut self.input.hits[start..] {
            hit.area.top += slide;
            hit.area.bottom += slide;
        }
        if bar.limit > 0. {
            let width = if v.scroll_grab.is_some() { 6. } else { 4. };
            fill_rounded_rect(
                self.rt,
                rect_f(self.width - 9. - width / 2., bar.top, width, bar.length),
                width / 2.,
                self.pal.text_muted,
            );
        }
        self.focus();
    }
    pub fn menu(&mut self, c: &Config, v: &View) {
        self.input.hits.clear();
        let tint = if self.pal.is_dark {
            rgba(44, 44, 44, 0.44)
        } else {
            rgba(253, 253, 253, 0.62)
        };
        fill_rect(self.rt, rect_f(0., 0., MENU_W as f32, MENU_H as f32), tint);
        let show = if v.visible {
            c.tr("隐藏准星", "Hide crosshair")
        } else {
            c.tr("显示准星", "Show crosshair")
        };
        for (i, (glyph, label, a)) in [
            ("\u{E890}", show, Action::Show),
            ("\u{E713}", c.tr("设置", "Settings"), Action::Open),
            ("\u{E7E8}", c.tr("退出", "Quit"), Action::Exit),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 5. + 38. * i as f32 + if i == 2 { 3. } else { 0. };
            let r = rect_f(5., y, 196., 37.);
            let (over, down) = self.hit(r, a);
            if over > 0. || down {
                fill_rounded_rect(self.rt, r, 4., self.pal.subtle_hover);
            }
            draw_fluent_icon(
                self.rt,
                self.dw,
                glyph,
                rect_f(14., y, 24., 37.),
                15.,
                self.pal.text_primary,
            );
            self.label(label, rect_f(48., y, 145., 37.), 14., self.pal.text_primary);
        }
        fill_rect(self.rt, rect_f(8., 81., 190., 1.), self.pal.control_border);
        self.focus();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mark_sections_follow_visibility_and_keep_the_footer_reachable() {
        for height in [340., 540., 770., 1300.] {
            for shape in [Shape::Dot, Shape::Ring, Shape::Cross, Shape::Bullseye] {
                for enabled in [false, true] {
                    let mut s = Style {
                        shape,
                        outline_enabled: enabled,
                        ..Default::default()
                    };
                    s.cross.dot = enabled;
                    let layout = MarkLayout::new(&s, height);
                    assert_eq!(layout.geometry.is_some(), shape == Shape::Cross);
                    assert_eq!(layout.center.is_some(), shape == Shape::Cross);
                    assert_eq!(layout.outline.children, if enabled { 2 } else { 0 });
                    assert_eq!(layout.actions, layout.outline.bottom() + GROUP_GAP);
                    if let Some(center) = layout.center {
                        assert_eq!(center.children, if enabled { 2 } else { 0 });
                        assert_eq!(center.bottom() + GROUP_GAP, layout.outline.top);
                        s.cross.dot_color = Some(0x112233);
                        let independent = MarkLayout::new(&s, height);
                        assert_eq!(
                            independent.actions - layout.actions,
                            if enabled { DETAIL } else { 0. }
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn fixed_preview_blocks_scrolled_controls() {
        let input = Input {
            clip_top: 192.,
            hits: vec![
                Hit {
                    area: rect_f(240., 150., 34., 36.),
                    action: Action::Color(0xff0000),
                },
                Hit {
                    area: rect_f(660., 146., 48., 30.),
                    action: Action::Zoom,
                },
                Hit {
                    area: rect_f(380., 180., 200., 38.),
                    action: Action::Slide(Field::Gap),
                },
            ],
            ..Default::default()
        };
        assert!(input.at(250., 165.).is_none());
        assert!(input.at(390., 185.).is_none());
        assert_eq!(
            input.at(390., 200.).unwrap().action,
            Action::Slide(Field::Gap)
        );
        assert_eq!(input.at(680., 165.).unwrap().action, Action::Zoom);
    }

    #[test]
    fn scroll_drag_preserves_grip_and_stops_at_both_ends() {
        let bar = ScrollBar::new(340., 540., 90.);
        let grab = bar.grab(bar.top + 35.);
        assert!((bar.offset(bar.top + 35., grab) - 90.).abs() < 0.001);
        assert_eq!(bar.offset(-100., grab), 0.);
        assert_eq!(bar.offset(500., grab), 200.);
        assert_eq!(bar.grab(0.), bar.length / 2.);
    }

    #[test]
    fn taller_window_clamps_scroll_and_hides_thumb_when_content_fits() {
        let bar = ScrollBar::new(500., 540., 200.);
        assert_eq!(bar.limit, 40.);
        assert!((bar.top + bar.length - 492.).abs() < 0.001);
        for height in [540., 700.] {
            let bar = ScrollBar::new(height, 540., 200.);
            assert_eq!(bar.limit, 0.);
            assert_eq!(bar.offset(100., 0.), 0.);
        }
    }

    #[test]
    fn sliders_accept_both_ends_and_clamp_dragging() {
        for field in [
            Field::Arm,
            Field::Gap,
            Field::Thickness,
            Field::Diameter,
            Field::Size,
            Field::Opacity,
            Field::Outline,
            Field::X,
            Field::Y,
        ] {
            let hit = Hit {
                area: rect_f(10., 10., 220., 38.),
                action: Action::Slide(field),
            };
            let (lo, hi) = field.slider_bounds();
            for (x, want) in [(-100., lo), (20., lo), (220., hi), (500., hi)] {
                assert_eq!(hit.value(x), want);
            }
            let (lo, hi) = field.bounds();
            assert_eq!(field.fraction(lo), 0.);
            assert_eq!(field.fraction(hi), 1.);
            let mut c = Config::default();
            field.set(&mut c, hi + 1);
            assert_eq!(field.get(&c), hi);
            field.set(&mut c, lo - 1);
            assert_eq!(field.get(&c), lo);
        }
    }

    #[test]
    fn offset_slider_pins_to_the_ends_without_truncating_input() {
        for field in [Field::X, Field::Y] {
            let mut cfg = Config::default();
            assert_eq!(field.slider_bounds(), (-256, 256));
            for (value, t) in [
                (-9999, 0.),
                (-512, 0.),
                (-128, 0.25),
                (0, 0.5),
                (128, 0.75),
                (9999, 1.),
            ] {
                field.set(&mut cfg, value);
                assert_eq!(field.fraction(field.get(&cfg)), t);
                assert_eq!(field.get(&cfg), value);
            }
        }
    }
    #[test]
    fn menu_focus_wraps_in_both_directions() {
        let mut input = Input::default();
        for action in [Action::Show, Action::Open, Action::Exit] {
            input.hits.push(Hit {
                area: rect_f(0., 0., 1., 1.),
                action,
            });
        }
        input.advance(-1);
        assert_eq!(input.focus, Some(Action::Exit));
        input.advance(1);
        assert_eq!(input.focus, Some(Action::Show));
    }
}
