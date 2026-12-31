use std::sync::Arc;
use tiny_skia::*;
pub type Pt = (i32, i32);
#[derive(Default, Debug, Clone, Copy, PartialEq)]
pub struct Box2(pub i32, pub i32, pub i32, pub i32);
impl Box2 {
    pub fn from(a: Pt, b: Pt) -> Self {
        Self(
            a.0.min(b.0),
            a.1.min(b.1),
            (a.0 - b.0).abs(),
            (a.1 - b.1).abs(),
        )
    }
    pub fn end(self) -> Pt {
        (self.0 + self.2, self.1 + self.3)
    }
    pub fn has(self, p: Pt) -> bool {
        p.0 >= self.0 && p.1 >= self.1 && p.0 < self.end().0 && p.1 < self.end().1
    }
    pub fn mid(self) -> Pt {
        (self.0 + self.2 / 2, self.1 + self.3 / 2)
    }
    pub fn shift(self, x: i32, y: i32) -> Self {
        Self(self.0 + x, self.1 + y, self.2, self.3)
    }
    pub fn pad(self, k: i32) -> Self {
        Self(
            self.0 - k,
            self.1 - k,
            (self.2 + k * 2).max(1),
            (self.3 + k * 2).max(1),
        )
    }
    pub fn union(self, b: Self) -> Self {
        let x = self.0.min(b.0);
        let y = self.1.min(b.1);
        Self(
            x,
            y,
            self.end().0.max(b.end().0) - x,
            self.end().1.max(b.end().1) - y,
        )
    }
    pub fn clip(self, b: Self) -> Self {
        let x = self.0.max(b.0);
        let y = self.1.max(b.1);
        Self(
            x,
            y,
            (self.end().0.min(b.end().0) - x).max(0),
            (self.end().1.min(b.end().1) - y).max(0),
        )
    }
    pub fn rect(self) -> Rect {
        Rect::from_xywh(
            self.0 as _,
            self.1 as _,
            self.2.max(1) as _,
            self.3.max(1) as _,
        )
        .unwrap()
    }
    pub fn edge(self, p: Pt) -> i32 {
        if !self.pad(7).has(p) {
            return -1;
        }
        let x = if (p.0 - self.0).abs() < 7 {
            1
        } else if (p.0 - self.end().0).abs() < 7 {
            2
        } else {
            0
        };
        let y = if (p.1 - self.1).abs() < 7 {
            4
        } else if (p.1 - self.end().1).abs() < 7 {
            8
        } else {
            0
        };
        x + y
    }
    pub fn drag(self, e: i32, d: Pt, lock: bool, center: bool) -> Self {
        if e == 0 {
            return self.shift(d.0, d.1);
        }
        let mut a = (self.0, self.1);
        let mut b = self.end();
        if e & 1 != 0 {
            a.0 += d.0;
            if center {
                b.0 -= d.0;
            }
        }
        if e & 2 != 0 {
            b.0 += d.0;
            if center {
                a.0 -= d.0;
            }
        }
        if e & 4 != 0 {
            a.1 += d.1;
            if center {
                b.1 -= d.1;
            }
        }
        if e & 8 != 0 {
            b.1 += d.1;
            if center {
                a.1 -= d.1;
            }
        }
        let mut r = Self::from(a, b);
        if lock {
            let ratio = self.2.max(1) as f32 / self.3.max(1) as f32;
            if e & 3 == 0 || e & 12 != 0 && (r.2 as f32) < r.3 as f32 * ratio {
                let w = (r.3 as f32 * ratio).round() as i32;
                if center || e & 3 == 0 {
                    r.0 += (r.2 - w) / 2;
                } else if (e & 1 != 0) ^ (a.0 > b.0) {
                    r.0 += r.2 - w;
                }
                r.2 = w;
            } else {
                let h = (r.2 as f32 / ratio).round() as i32;
                if center || e & 12 == 0 {
                    r.1 += (r.3 - h) / 2;
                } else if (e & 4 != 0) ^ (a.1 > b.1) {
                    r.1 += r.3 - h;
                }
                r.3 = h;
            }
        }
        r
    }
}
#[derive(Clone, Default)]
pub struct Item {
    pub kind: &'static str,
    pub b: Box2,
    pub pts: Arc<Vec<Pt>>,
    pub text: String,
    pub color: u32,
    pub width: i32,
    pub alpha: u8,
    pub radius: i32,
    pub smooth: i32,
    pub sub: bool,
}
impl Item {
    pub fn add(&mut self, p: Pt) {
        if self.pts.last() == Some(&p) {
            return;
        }
        self.b = if self.pts.is_empty() {
            Box2(p.0, p.1, 0, 0)
        } else {
            self.b.union(Box2(p.0, p.1, 0, 0))
        };
        Arc::make_mut(&mut self.pts).push(p);
    }
    pub fn transform(&mut self, a: Box2, b: Box2) {
        let f = |v: i32, u: i32, w: i32, x: i32, y: i32| {
            x + ((v - u) as f32 * y as f32 / w.max(1) as f32).round() as i32
        };
        let map = |p: Pt| (f(p.0, a.0, a.2, b.0, b.2), f(p.1, a.1, a.3, b.1, b.3));
        let r = self.b;
        self.b = Box2::from(map((r.0, r.1)), map(r.end()));
        for p in Arc::make_mut(&mut self.pts) {
            *p = map(*p);
        }
    }
    pub fn path(&self) -> Option<Path> {
        let r = self.b.rect();
        let (x, y, w, h) = (r.x(), r.y(), r.width(), r.height());
        let mut b = PathBuilder::new();
        match self.kind {
            "circle" | "ellipse" => return PathBuilder::from_oval(r),
            "heart" => {
                b.move_to(x + w * 0.5, y + h * 0.17);
                for dir in [-1., 1.] {
                    let u = |v: f32| x + w * (0.5 + dir * v);
                    if dir < 0. {
                        b.cubic_to(
                            u(0.13),
                            y - h * 0.1,
                            u(0.5),
                            y - h * 0.05,
                            u(0.5),
                            y + h * 0.29,
                        );
                        b.cubic_to(u(0.5), y + h * 0.55, u(0.23), y + h * 0.78, u(0.), y + h);
                    } else {
                        b.cubic_to(
                            u(0.23),
                            y + h * 0.78,
                            u(0.5),
                            y + h * 0.55,
                            u(0.5),
                            y + h * 0.29,
                        );
                        b.cubic_to(
                            u(0.5),
                            y - h * 0.05,
                            u(0.13),
                            y - h * 0.1,
                            u(0.),
                            y + h * 0.17,
                        );
                    }
                }
                b.close();
            }
            "rounded" => {
                let t = (self.radius as f32).min(w.min(h) / 2.);
                b.move_to(x + t, y);
                b.line_to(x + w - t, y);
                b.quad_to(x + w, y, x + w, y + t);
                b.line_to(x + w, y + h - t);
                b.quad_to(x + w, y + h, x + w - t, y + h);
                b.line_to(x + t, y + h);
                b.quad_to(x, y + h, x, y + h - t);
                b.line_to(x, y + t);
                b.quad_to(x, y, x + t, y);
                b.close();
            }
            "pen" | "pencil" | "highlighter" | "lasso" | "polygon" | "line" | "arrow" => {
                let mut pts: Vec<_> = self.pts.iter().map(|p| (p.0 as f32, p.1 as f32)).collect();
                if pts.is_empty() {
                    return None;
                }
                if matches!(self.kind, "pen" | "lasso" | "highlighter") {
                    for _ in 0..self.smooth {
                        for i in 1..pts.len() - 1 {
                            let (a, p, c) = (pts[i - 1], pts[i], pts[i + 1]);
                            pts[i] = ((a.0 + 2. * p.0 + c.0) / 4., (a.1 + 2. * p.1 + c.1) / 4.);
                        }
                    }
                }
                b.move_to(pts[0].0, pts[0].1);
                if pts.len() == 1 {
                    b.line_to(pts[0].0 + 0.1, pts[0].1);
                }
                for &(a, c) in &pts[1..] {
                    b.line_to(a, c);
                }
                if matches!(self.kind, "lasso" | "polygon") {
                    b.close();
                }
                if self.kind == "arrow" && pts.len() > 1 {
                    let (u, v) = pts[0];
                    let (x, y) = pts[1];
                    let k = (y - v).atan2(x - u);
                    for t in [k - 0.52, k + 0.52] {
                        let l = (self.width * 3 + 9) as f32;
                        b.move_to(x, y);
                        b.line_to(x - l * t.cos(), y - l * t.sin());
                    }
                }
            }
            _ => return Some(PathBuilder::from_rect(r)),
        }
        b.finish()
    }
}
#[derive(Clone, Default)]
pub struct Scene {
    pub shapes: Vec<Item>,
    pub ink: Vec<Item>,
    pub crop: Option<Box2>,
    pub turn: usize,
    pub scale: i32,
}
impl Scene {
    pub fn bounds(&self) -> Option<Box2> {
        let r = self
            .shapes
            .iter()
            .filter(|s| !s.sub)
            .map(|s| s.b)
            .reduce(Box2::union)?;
        Some(self.crop.map_or(r, |c| r.clip(c)))
    }
    pub fn transform(&mut self, a: Box2, b: Box2) {
        for item in self.shapes.iter_mut().chain(self.ink.iter_mut()) {
            item.transform(a, b);
        }
        if let Some(c) = self.crop {
            let mut i = Item {
                b: c,
                ..Default::default()
            };
            i.transform(a, b);
            self.crop = Some(i.b);
        }
    }
    pub fn mask(&self, r: Box2) -> Option<Mask> {
        if self.shapes.len() == 1
            && matches!(
                self.shapes[0].kind,
                "rectangle" | "square" | "window" | "full"
            )
        {
            return None;
        }
        let mut pix = Pixmap::new(r.2 as _, r.3 as _)?;
        for s in &self.shapes {
            if let Some(path) = s.path() {
                let mut paint = Paint::default();
                if s.sub {
                    paint.blend_mode = BlendMode::Clear;
                }
                pix.fill_path(
                    &path,
                    &paint,
                    FillRule::EvenOdd,
                    Transform::from_translate(-r.0 as f32, -r.1 as f32),
                    None,
                );
            }
        }
        Some(Mask::from_pixmap(pix.as_ref(), MaskType::Alpha))
    }
}
#[derive(Default)]
pub struct History {
    pub now: Scene,
    past: Vec<Scene>,
    future: Vec<Scene>,
}
impl History {
    pub fn checkpoint(&mut self) {
        if self.past.len() >= 100 {
            self.past.remove(0);
        }
        self.past.push(self.now.clone());
        self.future.clear();
    }
    pub fn travel(&mut self, redo: bool) {
        let (from, to) = if redo {
            (&mut self.future, &mut self.past)
        } else {
            (&mut self.past, &mut self.future)
        };
        if let Some(s) = from.pop() {
            to.push(std::mem::replace(&mut self.now, s));
        }
    }
}
