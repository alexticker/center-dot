//! The decorative navigation stripe has no hit or semantic geometry.
//! Its one visual and one surface last only while the indicator is mounted.
use super::{properties, rect_f};
use crate::{
    draw::{fill_rounded_rect, layers::Accent},
    motion::NORMAL,
};
use std::time::Instant;
use windows::Win32::{
    Foundation::POINT,
    Graphics::{
        Direct2D::{D2D1_ANTIALIAS_MODE_ALIASED, ID2D1DeviceContext},
        DirectComposition::{IDCompositionAnimation, IDCompositionDevice, IDCompositionVisual},
        Dxgi::{
            Common::{DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM},
            IDXGISurface,
        },
    },
};
use windows_core::Result;

pub(super) struct Indicator {
    visual: IDCompositionVisual,
    accent: Accent,
    dpi: u32,
    start: Instant,
    from: [f32; 2],
}
fn size(a: Accent) -> [f32; 2] {
    [a.area.right - a.area.left, a.area.bottom - a.area.top]
}
fn origin(a: Accent, dpi: u32) -> [f32; 2] {
    [a.area.left, a.area.top].map(|v| v * dpi as f32 / 96.)
}

impl Indicator {
    fn position(&self, time: Instant) -> [f32; 2] {
        let to = origin(self.accent, self.dpi);
        if !self.accent.motion {
            return to;
        }
        let t = (time.saturating_duration_since(self.start).as_secs_f32() / NORMAL).min(1.);
        std::array::from_fn(|i| to[i] + (self.from[i] - to[i]) * (1. - t).powi(3))
    }

    pub(super) fn update(
        slot: &mut Option<Self>,
        requested: Option<Accent>,
        device: &IDCompositionDevice,
        root: &IDCompositionVisual,
        dc: &ID2D1DeviceContext,
        dpi: u32,
    ) -> Result<bool> {
        let Some(accent) = requested else {
            if let Some(old) = slot.take() {
                unsafe {
                    root.RemoveVisual(&old.visual)?;
                }
                return Ok(true);
            }
            return Ok(false);
        };
        if slot
            .as_ref()
            .is_some_and(|old| old.accent == accent && old.dpi == dpi)
        {
            return Ok(false);
        }
        let to = origin(accent, dpi);
        let now = Instant::now();
        let from = slot
            .as_ref()
            .filter(|old| old.dpi == dpi)
            .map_or(to, |old| old.position(now));
        let fresh = slot.is_none();
        let visual = unsafe {
            let visual = if let Some(old) = slot.as_ref() {
                old.visual.clone()
            } else {
                let visual = device.CreateVisual()?;
                root.AddVisual(&visual, true, None)?;
                visual
            };
            if slot.as_ref().is_none_or(|old| {
                old.dpi != dpi || size(old.accent) != size(accent) || old.accent.ink != accent.ink
            }) {
                rasterize(device, dc, &visual, accent, dpi)?;
            }
            let opacity = device.CreateEffectGroup()?;
            if accent.motion && from != to {
                visual.SetOffsetX(&curve(device, from[0], to[0])?)?;
                visual.SetOffsetY(&curve(device, from[1], to[1])?)?;
            } else {
                visual.SetOffsetX2(to[0])?;
                visual.SetOffsetY2(to[1])?;
            }
            if accent.motion && fresh {
                opacity.SetOpacity(&curve(device, 0., 1.)?)?;
            } else {
                opacity.SetOpacity2(1.)?;
            }
            visual.SetEffect(&opacity)?;
            visual
        };
        *slot = Some(Self {
            accent,
            visual,
            dpi,
            start: now,
            from,
        });
        Ok(true)
    }
}
fn curve(device: &IDCompositionDevice, from: f32, to: f32) -> Result<IDCompositionAnimation> {
    let delta = to - from;
    unsafe {
        let anim = device.CreateAnimation()?;
        anim.AddCubic(
            0.,
            from,
            3. * delta / NORMAL,
            -3. * delta / NORMAL.powi(2),
            delta / NORMAL.powi(3),
        )?;
        anim.End(f64::from(NORMAL), to)?;
        Ok(anim)
    }
}

fn rasterize(
    device: &IDCompositionDevice,
    dc: &ID2D1DeviceContext,
    visual: &IDCompositionVisual,
    accent: Accent,
    dpi: u32,
) -> Result<()> {
    let scale = dpi as f32 / 96.;
    let [width, height] = size(accent);
    let [w, h] = [width, height].map(|v| (v * scale).ceil().max(1.) as u32);
    unsafe {
        let surface = device.CreateSurface(
            w,
            h,
            DXGI_FORMAT_B8G8R8A8_UNORM,
            DXGI_ALPHA_MODE_PREMULTIPLIED,
        )?;
        let mut offset = POINT::default();
        let source: IDXGISurface = surface.BeginDraw(None, &mut offset)?;
        // The atlas belongs to the compositor. Clip precisely to its offset.
        let draw = (|| -> Result<()> {
            let bitmap = dc.CreateBitmapFromDxgiSurface(&source, Some(&properties(dpi)))?;
            dc.SetTarget(&bitmap);
            let x = offset.x as f32 / scale;
            let y = offset.y as f32 / scale;
            dc.BeginDraw();
            dc.PushAxisAlignedClip(
                &rect_f(x, y, w as f32 / scale, h as f32 / scale),
                D2D1_ANTIALIAS_MODE_ALIASED,
            );
            dc.Clear(None);
            fill_rounded_rect(dc, rect_f(x, y, width, height), width / 2., accent.ink);
            dc.PopAxisAlignedClip();
            let end = dc.EndDraw(None, None);
            dc.SetTarget(None);
            end
        })();
        drop(source);
        let finish = surface.EndDraw();
        draw?;
        finish?;
        visual.SetContent(&surface)
    }
}
