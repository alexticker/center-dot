//! In-place source disclosure with accessible text and a Unicode clipboard action.
use super::{Action::Demo, Command, Kind, View};
use mica_core::{draw::*, layout::Align};
use mica_fluent::{draw::*, prelude::button};
use windows::Win32::{
    Foundation::{GlobalFree, HANDLE},
    Graphics::{
        Direct2D::{Common::D2D_RECT_F, D2D1_DRAW_TEXT_OPTIONS_CLIP},
        DirectWrite::{
            DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
            DWRITE_LINE_SPACING_METHOD_UNIFORM, DWRITE_TEXT_RANGE, DWRITE_WORD_WRAPPING_NO_WRAP,
        },
    },
    System::{
        DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData},
        Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
    },
    UI::Input::KeyboardAndMouse::GetActiveWindow,
};
use windows_core::w;
use windows_numerics::Vector2;

const HEADER: f32 = 48.;
const LINE: f32 = 19.;
const TOOLS: f32 = 52.;

pub(super) fn show<'a>(code: &'static str, open: bool, copied: Option<bool>) -> View<'a> {
    let caption = "Source code";
    let disclosure = View::interactive(
        Demo(Command::Source),
        caption,
        Kind::Expander(open),
        move |s, r, over, down| {
            let (x, top, right, width) = (r.left - 1., r.top, r.right + 1., r.right - r.left + 2.);
            let p = s.pal;
            let highlighted = p.high_contrast && (down || over > 0.5);
            let bg = if highlighted {
                p.accent
            } else if down {
                p.control_pressed
            } else {
                lerp_color(p.surface_bg, p.surface_hover, over)
            };
            let ink = if highlighted {
                p.accent_text
            } else {
                p.text_primary
            };
            if open {
                fill_rect(s.rt, r, bg);
            } else {
                let mut rounded = r;
                rounded.top -= 7.;
                fill_rounded_rect(s.rt, rounded, 7., bg);
            }
            fill_rect(s.rt, rect_f(x + 1., top, width - 2., 1.), p.surface_border);
            draw_text(
                s.rt,
                s.dw,
                caption,
                rect_f(x + 16., top, width - 64., HEADER),
                14.,
                WEIGHT_NORMAL,
                ink,
                ALIGN_LEFT,
            );
            draw_fluent_icon(
                s.rt,
                s.dw,
                if open { "\u{E70E}" } else { "\u{E70D}" },
                rect_f(right - 38., top, 24., HEADER),
                12.,
                ink,
            );
        },
    )
    // Clip away the upper curves where the disclosure meets the sample.
    .scope(|header, ui, r| ui.viewport(0., 0., r, |ui| header.present(ui, r)))
    .sized(0., HEADER - 1.)
    .inset([1., 0., 1., 1.]);
    if !open {
        return disclosure;
    }
    let label = match copied {
        Some(true) => "Copied",
        Some(false) => "Retry copy",
        None => "Copy",
    };
    View::stack(
        0.,
        [
            disclosure,
            View::overlay([
                View::visual(move |s, r| {
                    let (x, y, width) = (r.left, r.top, r.right - r.left);
                    fill_rect(
                        s.rt,
                        rect_f(x + 1., y - 1., width - 2., 1.),
                        s.pal.surface_border,
                    );
                    draw_text(
                        s.rt,
                        s.dw,
                        "Rust",
                        rect_f(x + 16., y, 80., TOOLS),
                        14.,
                        WEIGHT_SEMIBOLD,
                        s.pal.text_primary,
                        ALIGN_LEFT,
                    );
                    fill_rounded_rect(s.rt, rect_f(x + 16., y + 38., 29., 3.), 1.5, s.pal.accent);
                }),
                button(label)
                    .name(format!("{label} Rust source code"))
                    .on_click(Demo(Command::Copy))
                    .sized(84., 32.)
                    .align(Align::End, Align::Center)
                    .inset([0., 0., 16., 0.]),
            ])
            .sized(0., TOOLS),
            View::visual(move |s, r| {
                if monospace(&s, code, r).is_err() {
                    for (i, line) in code.lines().enumerate() {
                        draw_text(
                            s.rt,
                            s.dw,
                            line,
                            rect_f(r.left, r.top + i as f32 * LINE, r.right - r.left, LINE),
                            13.,
                            WEIGHT_NORMAL,
                            s.pal.text_primary,
                            ALIGN_LEFT,
                        );
                    }
                }
            })
            .passive(Demo(Command::Code), code, Kind::Label)
            .sized(0., LINE * code.lines().count() as f32)
            .inset([16., 0., 16., 16.]),
        ],
    )
}

fn monospace(
    ui: &mica_core::Surface<'_>,
    code: &str,
    bounds: D2D_RECT_F,
) -> windows_core::Result<()> {
    let text = code.encode_utf16().collect::<Vec<_>>();
    unsafe {
        let format = ui.dw.CreateTextFormat(
            w!("Consolas"),
            None,
            WEIGHT_NORMAL,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            13.,
            w!("en-US"),
        )?;
        format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
        format.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, LINE, 14.)?;
        let brush = ui.rt.CreateSolidColorBrush(&ui.pal.text_primary, None)?;
        let layout = ui.dw.CreateTextLayout(
            &text,
            &format,
            bounds.right - bounds.left,
            bounds.bottom - bounds.top,
        )?;
        // These short snippets use plain string literals. DirectWrite indexes
        // ranges by UTF-16 code units, including inside translated labels.
        if !ui.pal.high_contrast {
            let keyword = ui.rt.CreateSolidColorBrush(&ui.pal.accent, None)?;
            let string = ui.rt.CreateSolidColorBrush(&ui.pal.success, None)?;
            let mut at = 0;
            let mut quoted = false;
            for token in code.split_inclusive(|c: char| !c.is_alphanumeric() && c != '_') {
                let n = token.encode_utf16().count() as u32;
                let word = token.trim_end_matches(|c: char| !c.is_alphanumeric() && c != '_');
                if quoted || token.ends_with('"') {
                    layout.SetDrawingEffect(
                        &string,
                        DWRITE_TEXT_RANGE {
                            startPosition: at,
                            length: n,
                        },
                    )?;
                } else if matches!(
                    word,
                    "fn" | "use" | "let" | "mut" | "true" | "false" | "for" | "in" | "as"
                ) {
                    layout.SetDrawingEffect(
                        &keyword,
                        DWRITE_TEXT_RANGE {
                            startPosition: at,
                            length: word.len() as u32,
                        },
                    )?;
                }
                quoted ^= token.ends_with('"');
                at += n;
            }
        }
        ui.rt.DrawTextLayout(
            Vector2 {
                x: bounds.left,
                y: bounds.top,
            },
            &layout,
            &brush,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
        );
    }
    Ok(())
}

pub(super) fn copy(code: &str) -> bool {
    const CF_UNICODETEXT: u32 = 13;
    let text = code
        .replace('\n', "\r\n")
        .encode_utf16()
        .chain([0])
        .collect::<Vec<_>>();
    // Prepare the movable buffer before opening the clipboard. Windows takes
    // ownership only when SetClipboardData succeeds.
    unsafe {
        let owner = GetActiveWindow();
        if owner.0.is_null() {
            return false;
        }
        let Ok(memory) = GlobalAlloc(GMEM_MOVEABLE, std::mem::size_of_val(text.as_slice())) else {
            return false;
        };
        let dest = GlobalLock(memory).cast::<u16>();
        if !dest.is_null() {
            dest.copy_from_nonoverlapping(text.as_ptr(), text.len());
            let _ = GlobalUnlock(memory);
            if OpenClipboard(Some(owner)).is_ok() {
                let copied = EmptyClipboard().is_ok()
                    && SetClipboardData(CF_UNICODETEXT, Some(HANDLE(memory.0))).is_ok();
                let _ = CloseClipboard();
                if copied {
                    return true;
                }
            }
        }
        let _ = GlobalFree(Some(memory));
        false
    }
}
