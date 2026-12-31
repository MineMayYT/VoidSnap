use crate::{common::*, draw::Canvas, host::xy, model::*, toolbar::fit};
use std::f32::consts::TAU;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;

const WIDTH: i32 = 320;
const HEIGHT: i32 = 236;
const R: i32 = 84;
const WHITE: u32 = 0xffffff;
const SWATCHES: [u32; 10] = [
    WHITE, 0, 0xff4040, 0xff922b, 0xffde33, 0x37d879, 0x28d7fc, 0x3388ff, 0x9b68ff, 0xff55ac,
];

#[derive(Clone, Copy)]
struct Hsv {
    // Hue is measured in turns, starting at red and going counterclockwise.
    h: f32,
    s: f32,
    v: f32,
}
impl Hsv {
    fn from_rgb(rgb: u32) -> Self {
        let [r, g, b] = crate::paint::rgba(rgb).map(|x| x as f32 / 255.);
        let v = r.max(g).max(b);
        let d = v - r.min(g).min(b);
        let h = if d == 0. {
            0.
        } else if v == r {
            (g - b) / d
        } else if v == g {
            2. + (b - r) / d
        } else {
            4. + (r - g) / d
        };
        Self {
            h: (h / 6.).rem_euclid(1.),
            s: if v == 0. { 0. } else { d / v },
            v,
        }
    }
    fn rgb(self) -> u32 {
        let channel = |n: f32| {
            let k = (n + self.h * 6.) % 6.;
            let a = k.min(4. - k).clamp(0., 1.);
            (255. * self.v * (1. - self.s * a)).round() as u32
        };
        channel(5.) << 16 | channel(3.) << 8 | channel(1.)
    }
    fn at(x: f32, y: f32, v: f32) -> Self {
        Self {
            h: ((-y).atan2(x) / TAU).rem_euclid(1.),
            s: (x.hypot(y) / R as f32).min(1.),
            v,
        }
    }
}

// One premultiplied texture per open popup. Only the handles and value strip
// change when the user drags, so there is no continuous wheel rasterization.
fn wheel() -> Vec<u8> {
    let mut pixels = Vec::with_capacity((R * R * 16) as usize);
    for y in -R..R {
        for x in -R..R {
            let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
            let coverage = (R as f32 + 0.5 - x.hypot(y)).clamp(0., 1.);
            let [r, g, b] = crate::paint::rgba(Hsv::at(x, y, coverage).rgb());
            pixels.extend_from_slice(&[r, g, b, (coverage * 255.).round() as u8]);
        }
    }
    pixels
}

#[derive(Clone, Copy)]
enum Drag {
    Wheel,
    Value,
}

pub enum Response {
    Pass,
    Handled,
    Changed,
    Accept,
    Outside,
    Cancel,
}

pub struct Picker {
    panel: Box2,
    hsv: Hsv,
    bitmap: Option<ID2D1Bitmap>,
    drag: Option<Drag>,
    hover: Pt,
}
impl Picker {
    pub fn new(anchor: Box2, area: Box2, rgb: u32) -> Self {
        let x = anchor.mid().0 - WIDTH / 2;
        let y = if anchor.end().1 + HEIGHT + 16 <= area.end().1 {
            anchor.end().1 + 10
        } else {
            anchor.1 - HEIGHT - 10
        };
        Self {
            panel: fit(Box2(x, y, WIDTH, HEIGHT), area),
            hsv: Hsv::from_rgb(rgb),
            bitmap: None,
            drag: None,
            hover: (-1, -1),
        }
    }
    pub fn rgb(&self) -> u32 {
        self.hsv.rgb()
    }
    fn center(&self) -> Pt {
        (self.panel.0 + 101, self.panel.1 + 134)
    }
    fn rail(&self) -> Box2 {
        Box2(self.panel.0 + 204, self.panel.1 + 50, 16, R * 2)
    }
    fn done(&self) -> Box2 {
        Box2(self.panel.0 + 239, self.panel.1 + 10, 66, 28)
    }
    fn swatch(&self, i: usize) -> Box2 {
        Box2(
            self.panel.0 + 243 + (i % 2) as i32 * 36,
            self.panel.1 + 52 + (i / 2) as i32 * 35,
            24,
            24,
        )
    }
    fn adjust(&mut self, p: Pt) {
        let (x, y) = self.center();
        match self.drag {
            Some(Drag::Wheel) => {
                // Starting on black must not leave the whole disc looking inert.
                let v = if self.hsv.v == 0. { 1. } else { self.hsv.v };
                self.hsv = Hsv::at((p.0 - x) as f32, (p.1 - y) as f32, v);
            }
            Some(Drag::Value) => {
                self.hsv.v = ((self.rail().end().1 - p.1) as f32 / (2 * R) as f32).clamp(0., 1.);
            }
            None => (),
        }
    }
    pub fn event(&mut self, h: HWND, m: u32, w: usize, l: isize) -> Response {
        use Response::*;
        let p = xy(l);
        match m {
            WM_KEYDOWN | WM_SYSKEYDOWN => match w {
                27 => Cancel,
                13 => Accept,
                _ if down(VK_CONTROL) && matches!(w, 67 | 83 | 89 | 90) => Outside,
                _ => Handled,
            },
            WM_CHAR => Handled,
            WM_RBUTTONDOWN => Cancel,
            WM_MOUSEWHEEL => {
                let delta = (w >> 16) as i16 as f32 / 120.;
                self.hsv.v = (self.hsv.v + delta * 0.04).clamp(0., 1.);
                Changed
            }
            WM_LBUTTONDOWN => {
                if !self.panel.has(p) {
                    return Outside;
                }
                if self.done().has(p) {
                    return Accept;
                }
                for (i, &rgb) in SWATCHES.iter().enumerate() {
                    if self.swatch(i).pad(4).has(p) {
                        self.hsv = Hsv::from_rgb(rgb);
                        return Changed;
                    }
                }
                let (x, y) = self.center();
                self.drag = if (x - p.0).pow(2) + (y - p.1).pow(2) <= (R + 6).pow(2) {
                    Some(Drag::Wheel)
                } else if self.rail().pad(9).has(p) {
                    Some(Drag::Value)
                } else {
                    return Handled;
                };
                unsafe {
                    SetCapture(h);
                }
                self.adjust(p);
                Changed
            }
            WM_MOUSEMOVE | WM_LBUTTONUP => {
                if self.drag.is_some() {
                    self.adjust(p);
                    if m == WM_LBUTTONUP {
                        self.release();
                    }
                    return Changed;
                }
                let old = self.hover;
                self.hover = p;
                if self.done().has(p) != self.done().has(old)
                    || (0..SWATCHES.len())
                        .any(|i| self.swatch(i).pad(4).has(old) != self.swatch(i).pad(4).has(p))
                {
                    Changed
                } else {
                    Handled
                }
            }
            _ => Pass,
        }
    }
    pub fn release(&mut self) {
        if self.drag.take().is_some() {
            unsafe {
                ReleaseCapture();
            }
        }
    }
    pub fn paint(&mut self, c: &mut Canvas, title: &str) {
        let Box2(x, y, _, _) = self.panel;
        let rgb = self.rgb();
        c.panel(self.panel, 14);
        c.text(title, Box2(x + 17, y + 6, 108, 36), 15, WHITE, false);
        let chip = Box2(x + 126, y + 13, 22, 22);
        c.fill(chip, 6, rgb, 1.);
        c.edge(chip, 6, 0x646464, 1.);
        c.text(
            &format!("#{rgb:06X}"),
            Box2(x + 156, y + 6, 80, 36),
            14,
            0xeeeeee,
            false,
        );
        let done = self.done();
        c.fill(
            done,
            8,
            if done.has(self.hover) {
                0xdadada
            } else {
                WHITE
            },
            1.,
        );
        c.text("Done", done, 14, 0, true);

        let (cx, cy) = self.center();
        if self.bitmap.is_none() {
            self.bitmap = c.bitmap((2 * R) as _, (2 * R) as _, &wheel()).ok();
        }
        if let Some(img) = &self.bitmap {
            c.image(img, Box2(cx - R, cy - R, 2 * R, 2 * R), None);
        }
        let angle = self.hsv.h * TAU;
        let d = self.hsv.s * R as f32;
        let ring = Box2(
            cx + (angle.cos() * d).round() as i32 - 7,
            cy - (angle.sin() * d).round() as i32 - 7,
            14,
            14,
        );
        c.fill(ring, 7, rgb, 1.);
        c.edge(ring, 7, 0, 4.);
        c.edge(ring, 7, WHITE, 2.);
        let rail = self.rail();
        for row in 0..rail.3 {
            let v = 1. - row as f32 / (rail.3 - 1) as f32;
            let col = Hsv { v, ..self.hsv }.rgb();
            let h = (row.min(rail.3 - 1 - row) as f32 + 0.5).min(8.);
            let inset = (8. - (64. - (8. - h).powi(2)).sqrt()).round() as i32;
            c.fill(
                Box2(rail.0 + inset, rail.1 + row, rail.2 - 2 * inset, 1),
                0,
                col,
                1.,
            );
        }
        c.edge(rail, 8, 0x555555, 1.);
        let marker = Box2(
            rail.0 - 4,
            rail.end().1 - (self.hsv.v * rail.3 as f32).round() as i32 - 3,
            24,
            6,
        );
        c.fill(marker, 3, WHITE, 1.);
        c.edge(marker, 3, 0, 1.);
        for (i, &col) in SWATCHES.iter().enumerate() {
            let b = self.swatch(i);
            c.fill(b, 12, col, 1.);
            if col == 0 {
                c.edge(b, 12, 0x666666, 1.);
            }
            if rgb == col || b.pad(4).has(self.hover) {
                c.edge(b.pad(3), 15, if rgb == col { WHITE } else { 0x888888 }, 1.5);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rgb_round_trip() {
        for r in (0..256).step_by(5) {
            for g in (0..256).step_by(5) {
                for b in (0..256).step_by(5) {
                    let rgb = r << 16 | g << 8 | b;
                    assert_eq!(Hsv::from_rgb(rgb).rgb(), rgb);
                }
            }
        }
        for rgb in SWATCHES {
            assert_eq!(Hsv::from_rgb(rgb).rgb(), rgb);
        }
    }

    #[test]
    fn wheel_value_and_black_start() {
        let mut picker = Picker::new(Box2(20, 760, 20, 20), Box2(0, 0, 1280, 800), 0);
        let (x, y) = picker.center();
        picker.drag = Some(Drag::Wheel);
        picker.adjust((x + R * 2, y));
        assert_eq!(picker.rgb(), 0xff0000);
        picker.drag = Some(Drag::Value);
        picker.adjust((x, y));
        assert_eq!(picker.rgb(), 0x800000);
        picker.adjust((x, 0));
        assert_eq!(picker.rgb(), 0xff0000);
        picker.drag = Some(Drag::Wheel);
        picker.adjust((x - R, y));
        assert_eq!(picker.rgb(), 0x00ffff);
        picker.adjust((x, y));
        assert_eq!(picker.rgb(), WHITE);
        picker.drag = Some(Drag::Value);
        picker.adjust((x, y + 200));
        assert_eq!(picker.rgb(), 0);
    }

    #[test]
    fn panel_stays_on_current_monitor() {
        for mon in [Box2(1920, 200, 1280, 720), Box2(-1600, 0, 1600, 900)] {
            for (x, y) in [(mon.0, mon.1), mon.end(), mon.mid()] {
                let p = Picker::new(Box2(x, y, 1, 1), mon, 0);
                assert_eq!(p.panel.clip(mon), p.panel);
            }
        }
    }

    #[test]
    fn disk_uses_premultiplied_rgba() {
        let data = wheel();
        assert_eq!(data.len(), (R * R * 16) as usize);
        assert!(data
            .chunks_exact(4)
            .all(|p| p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3]));
        assert_eq!(&data[0..4], &[0; 4]);
    }
}
