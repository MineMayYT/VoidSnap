use crate::model::*;
use ab_glyph::{Font, FontArc, PxScale, ScaleFont};
use std::sync::OnceLock;
use tiny_skia::*;
pub fn rgba(c: u32) -> [u8; 3] {
    [(c >> 16) as _, (c >> 8) as _, c as _]
}
fn label(p: &mut Pixmap, s: &Item, r: Box2) {
    static FONT: OnceLock<Option<FontArc>> = OnceLock::new();
    let Some(f) = FONT.get_or_init(|| {
        FontArc::try_from_vec(
            std::fs::read(
                std::path::PathBuf::from(std::env::var_os("WINDIR")?).join("Fonts/segoeuib.ttf"),
            )
            .ok()?,
        )
        .ok()
    }) else {
        return;
    };
    let b = s.b.shift(-r.0, -r.1);
    let num = s.kind == "number";
    let [red, g, blue] = rgba(s.color);
    let mut paint = Paint::default();
    paint.set_color_rgba8(red, g, blue, s.alpha);
    if num {
        if let Some(path) = PathBuilder::from_oval(b.rect()) {
            p.fill_path(
                &path,
                &paint,
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    }
    let size = b.3 as f32 * if num { 0.72 } else { 1. };
    let font = f.as_scaled(size);
    let width = s
        .text
        .chars()
        .map(|ch| font.h_advance(font.glyph_id(ch)))
        .sum::<f32>()
        .max(1.);
    let font = f.as_scaled(PxScale {
        x: size
            * if num {
                1f32.min(b.2 as f32 * 0.8 / width)
            } else {
                b.2 as f32 / width
            },
        y: size,
    });
    let mut x = b.0 as f32;
    if num {
        x += (b.2 as f32
            - s.text
                .chars()
                .map(|ch| font.h_advance(font.glyph_id(ch)))
                .sum::<f32>())
            / 2.;
    }
    let y = b.1 as f32 + font.ascent() + (b.3 as f32 - size) / 2.;
    let rgb = if num {
        if red as u32 + g as u32 + blue as u32 > 380 {
            [0; 3]
        } else {
            [255; 3]
        }
    } else {
        [red, g, blue]
    };
    let w = p.width() as i32;
    let h = p.height() as i32;
    let pixels = p.data_mut();
    for ch in s.text.chars() {
        let mut glyph = font.scaled_glyph(ch);
        glyph.position = ab_glyph::point(x, y);
        x += font.h_advance(glyph.id);
        if let Some(out) = font.outline_glyph(glyph) {
            let bb = out.px_bounds();
            out.draw(|u, v, a| {
                let i = bb.min.x as i32 + u as i32;
                let j = bb.min.y as i32 + v as i32;
                if i < 0 || i >= w || j < 0 || j >= h {
                    return;
                }
                let c = &mut pixels[((j * w + i) * 4) as usize..];
                let k = a * s.alpha as f32 / 255.;
                for t in 0..3 {
                    c[t] = (c[t] as f32 * (1. - k) + rgb[t] as f32 * k) as u8;
                }
            });
        }
    }
}
fn effect(p: &mut Pixmap, b: Box2, blur: bool, size: i32) {
    let w = p.width() as i32;
    let r = b.clip(Box2(0, 0, w, p.height() as i32));
    if r.2 * r.3 == 0 {
        return;
    }
    let stride = (w * 4) as usize;
    let data = p.data_mut();
    if blur {
        for _ in 0..2 {
            for axis in 0..2 {
                let (n, m, step, inc) = if axis == 0 {
                    (r.2, r.3, 4, stride)
                } else {
                    (r.3, r.2, stride, 4)
                };
                let mut temp = vec![[0i32; 3]; n as usize + 1];
                for j in 0..m {
                    let base = ((r.1 * w + r.0) * 4) as usize + j as usize * inc;
                    for i in 0..n as usize {
                        for c in 0..3 {
                            temp[i + 1][c] = temp[i][c] + data[base + i * step + c] as i32;
                        }
                    }
                    for i in 0..n {
                        let l = (i - size).max(0);
                        let h = (i + size + 1).min(n);
                        for c in 0..3 {
                            data[base + i as usize * step + c] =
                                ((temp[h as usize][c] - temp[l as usize][c]) / (h - l)) as u8;
                        }
                    }
                }
            }
        }
    } else {
        for y in (r.1..r.end().1).step_by(size as usize) {
            for x in (r.0..r.end().0).step_by(size as usize) {
                let mut sum = [0u32; 3];
                let mut n = 0;
                for pass in 0..2 {
                    for j in y..(y + size).min(r.end().1) {
                        for i in x..(x + size).min(r.end().0) {
                            let idx = ((j * w + i) * 4) as usize;
                            if pass == 0 {
                                for c in 0..3 {
                                    sum[c] += data[idx + c] as u32;
                                }
                                n += 1;
                            } else {
                                for c in 0..3 {
                                    data[idx + c] = (sum[c] / n) as u8;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
pub fn render(base: &Pixmap, scene: &Scene, r: Box2, border: i32) -> Option<Pixmap> {
    let mut out = base.clone_rect(IntRect::from_xywh(
        r.0,
        r.1,
        r.2.try_into().ok()?,
        r.3.try_into().ok()?,
    )?)?;
    let tr = Transform::from_translate(-r.0 as f32, -r.1 as f32);
    let mut paint = Paint::default();
    let mut stroke = Stroke {
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Default::default()
    };
    for s in &scene.ink {
        let [red, g, blue] = rgba(s.color);
        paint.set_color_rgba8(red, g, blue, s.alpha);
        match s.kind {
            "text" | "number" => label(&mut out, s, r),
            "blur" | "pixelate" => effect(
                &mut out,
                s.b.shift(-r.0, -r.1),
                s.kind == "blur",
                s.width + 7,
            ),
            "redact" => {
                paint.set_color_rgba8(0, 0, 0, 255);
                out.fill_rect(s.b.rect(), &paint, tr, None);
            }
            _ => {
                if let Some(path) = s.path() {
                    stroke.width = s.width as f32
                        * match s.kind {
                            "highlighter" => 4.,
                            "pencil" => 0.5,
                            _ => 1.,
                        };
                    out.stroke_path(&path, &paint, &stroke, tr, None);
                }
            }
        }
    }
    if let Some(mask) = scene.mask(r) {
        out.apply_mask(&mask);
    }
    if border > 0 {
        for s in &scene.shapes {
            if let Some(path) = s.path() {
                for (c, w) in [(0, border + 3), (255, border)] {
                    paint.set_color_rgba8(c, c, c, 255);
                    stroke.width = w as f32 * 2.;
                    out.stroke_path(&path, &paint, &stroke, tr, None);
                }
            }
        }
    }
    Some(out)
}
pub fn transform(mut p: Pixmap, turn: usize, scale: i32) -> Pixmap {
    let (w, h) = (p.width(), p.height());
    let (a, b) = if turn % 2 == 1 { (h, w) } else { (w, h) };
    if turn % 4 != 0 {
        let mut q = Pixmap::new(a, b).unwrap();
        for y in 0..h {
            for x in 0..w {
                let (i, j) = match turn % 4 {
                    1 => (h - 1 - y, x),
                    2 => (w - 1 - x, h - 1 - y),
                    _ => (y, w - 1 - x),
                };
                q.pixels_mut()[(j * a + i) as usize] = p.pixels()[(y * w + x) as usize];
            }
        }
        p = q;
    }
    if scale != 100 {
        let mut q = Pixmap::new(
            (a * scale as u32 / 100).max(1),
            (b * scale as u32 / 100).max(1),
        )
        .unwrap();
        let tr = Transform::from_scale(q.width() as f32 / a as f32, q.height() as f32 / b as f32);
        q.draw_pixmap(
            0,
            0,
            p.as_ref(),
            &PixmapPaint {
                quality: FilterQuality::Bicubic,
                ..Default::default()
            },
            tr,
            None,
        );
        p = q;
    }
    p
}
pub fn straight(p: &Pixmap, bg: Option<u32>) -> Vec<u8> {
    let mut bytes = p.data().to_vec();
    for c in bytes.chunks_exact_mut(4) {
        if c[3] == 255 {
            continue;
        }
        if let Some(rgb) = bg {
            let bg = rgba(rgb);
            for i in 0..3 {
                c[i] = c[i].saturating_add(((255 - c[3] as u32) * bg[i] as u32 / 255) as u8);
            }
            c[3] = 255;
        } else if c[3] > 0 {
            for i in 0..3 {
                c[i] = (c[i] as u32 * 255 / c[3] as u32).min(255) as u8;
            }
        } else {
            c.fill(0);
        }
    }
    bytes
}
