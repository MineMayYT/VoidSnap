use crate::{common::HWND, model::*};
use std::collections::HashMap;
use windows::{
    core::{w, Result},
    Win32::{
        Foundation::HWND as Handle,
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Dxgi::Common::*,
        },
    },
};
use windows_numerics::Vector2;
include!(concat!(env!("OUT_DIR"), "/icons.rs"));
pub struct Canvas {
    pub rt: ID2D1HwndRenderTarget,
    brush: ID2D1SolidColorBrush,
    dw: IDWriteFactory,
    fonts: HashMap<(i32, bool), IDWriteTextFormat>,
    icons: HashMap<(String, bool), ID2D1Bitmap>,
    pub fade: f32,
}
fn rc(b: Box2) -> D2D_RECT_F {
    D2D_RECT_F {
        left: b.0 as _,
        top: b.1 as _,
        right: b.end().0 as _,
        bottom: b.end().1 as _,
    }
}
fn point(p: Pt) -> Vector2 {
    Vector2 {
        X: p.0 as _,
        Y: p.1 as _,
    }
}
fn color(c: u32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: (c >> 16 & 255) as f32 / 255.,
        g: (c >> 8 & 255) as f32 / 255.,
        b: (c & 255) as f32 / 255.,
        a,
    }
}
impl Canvas {
    pub fn new(h: HWND, w: i32, height: i32) -> Result<Self> {
        unsafe {
            let f: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let rt = f.CreateHwndRenderTarget(
                &D2D1_RENDER_TARGET_PROPERTIES {
                    dpiX: 96.,
                    dpiY: 96.,
                    ..Default::default()
                },
                &D2D1_HWND_RENDER_TARGET_PROPERTIES {
                    hwnd: Handle(h),
                    pixelSize: D2D_SIZE_U {
                        width: w as _,
                        height: height as _,
                    },
                    presentOptions: D2D1_PRESENT_OPTIONS_RETAIN_CONTENTS,
                },
            )?;
            let brush = rt.CreateSolidColorBrush(&color(0, 1.), None)?;
            let dw = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            Ok(Self {
                rt,
                brush,
                dw,
                fonts: HashMap::new(),
                icons: HashMap::new(),
                fade: 1.,
            })
        }
    }
    pub fn start(&self, b: Box2) {
        unsafe {
            self.rt.BeginDraw();
            self.rt
                .PushAxisAlignedClip(&rc(b), D2D1_ANTIALIAS_MODE_ALIASED);
            self.rt.Clear(Some(&color(0, 1.)));
        }
    }
    pub fn finish(&self) -> Result<()> {
        unsafe {
            self.rt.PopAxisAlignedClip();
            self.rt.EndDraw(None, None)
        }
    }
    pub fn bitmap(&self, w: u32, h: u32, rgba: &[u8]) -> Result<ID2D1Bitmap> {
        unsafe {
            self.rt.CreateBitmap(
                D2D_SIZE_U {
                    width: w,
                    height: h,
                },
                Some(rgba.as_ptr().cast()),
                w * 4,
                &D2D1_BITMAP_PROPERTIES {
                    pixelFormat: D2D1_PIXEL_FORMAT {
                        format: DXGI_FORMAT_R8G8B8A8_UNORM,
                        alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                    },
                    dpiX: 96.,
                    dpiY: 96.,
                },
            )
        }
    }
    pub fn image(&self, img: &ID2D1Bitmap, dst: Box2, src: Option<Box2>) {
        unsafe {
            self.rt.DrawBitmap(
                img,
                Some(&rc(dst)),
                1.,
                D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                src.map(rc).as_ref().map(|r| r as _),
            );
        }
    }
    pub fn fill(&self, b: Box2, r: i32, c: u32, alpha: f32) {
        unsafe {
            self.brush.SetColor(&color(c, alpha * self.fade));
            self.rt.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: rc(b),
                    radiusX: r as _,
                    radiusY: r as _,
                },
                &self.brush,
            );
        }
    }
    pub fn edge(&self, b: Box2, r: i32, c: u32, t: f32) {
        unsafe {
            self.brush.SetColor(&color(c, self.fade));
            self.rt.DrawRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: rc(b),
                    radiusX: r as _,
                    radiusY: r as _,
                },
                &self.brush,
                t,
                None,
            );
        }
    }
    pub fn line(&self, a: Pt, b: Pt, c: u32, t: f32) {
        unsafe {
            self.brush.SetColor(&color(c, self.fade));
            self.rt.DrawLine(point(a), point(b), &self.brush, t, None);
        }
    }
    pub fn panel(&self, b: Box2, r: i32) {
        self.fill(b.shift(0, 3).pad(2), r + 2, 0, 0.22);
        self.fill(b, r, 0x090909, 0.99);
        self.edge(b, r, 0x383838, 1.);
    }
    pub fn text(&mut self, s: &str, b: Box2, n: i32, c: u32, center: bool) {
        unsafe {
            let fmt = self.fonts.entry((n, center)).or_insert_with(|| {
                let f = self
                    .dw
                    .CreateTextFormat(
                        w!("Segoe UI"),
                        None,
                        DWRITE_FONT_WEIGHT_MEDIUM,
                        DWRITE_FONT_STYLE_NORMAL,
                        DWRITE_FONT_STRETCH_NORMAL,
                        n as _,
                        w!("en-us"),
                    )
                    .unwrap();
                let _ = f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
                let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
                if center {
                    let _ = f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
                }
                f
            });
            self.brush.SetColor(&color(c, self.fade));
            self.rt.DrawText(
                &s.encode_utf16().collect::<Vec<_>>(),
                &*fmt,
                &rc(b),
                &self.brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }
    pub fn icon(&mut self, name: &str, b: Box2, dark: bool) {
        let key = (name.to_owned(), dark);
        if !self.icons.contains_key(&key) {
            let data: Vec<_> = glyph(name)
                .iter()
                .flat_map(|&a| {
                    let v = if dark { 0 } else { a };
                    [v, v, v, a]
                })
                .collect();
            if data.is_empty() {
                return;
            }
            if let Ok(img) = self.bitmap(48, 48, &data) {
                self.icons.insert(key.clone(), img);
            }
        }
        if let Some(img) = self.icons.get(&key) {
            unsafe {
                self.rt.DrawBitmap(
                    img,
                    Some(&rc(b)),
                    self.fade,
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                    None,
                );
            }
        }
    }
    pub fn handles(&self, b: Box2, t: i32, anim: f32) {
        let (x, y) = b.mid();
        let (u, v) = b.end();
        let len = ((9. + anim * 12.) as i32).min(b.2.min(b.3) / 2);
        for (a, c, dx, dy) in [
            (b.0, b.1, 1, 1),
            (u, b.1, -1, 1),
            (b.0, v, 1, -1),
            (u, v, -1, -1),
        ] {
            for (extra, col) in [(2, 0), (0, 0xffffff)] {
                let q = (t + 2 + extra).min(len.max(1));
                let r = q / 2;
                self.fill(
                    Box2(a.min(a + len * dx) - r, c - r, len + q, q),
                    r,
                    col,
                    anim,
                );
                self.fill(
                    Box2(a - r, c.min(c + len * dy) - r, q, len + q),
                    r,
                    col,
                    anim,
                );
            }
        }
        for (a, c) in [(x, b.1), (x, v), (b.0, y), (u, y)] {
            self.fill(Box2(a - 5, c - 5, 10, 10), 5, 0, anim);
            self.fill(Box2(a - 4, c - 4, 8, 8), 4, 0xffffff, anim);
        }
    }
}
