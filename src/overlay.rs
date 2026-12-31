use crate::picker::{Picker, Response};
use crate::{
    capture, common::*, draw::Canvas, export, host::*, model::*, paint, toolbar::*, video,
};
use anyhow::{ensure, Context, Result};
use std::{
    path::PathBuf,
    sync::{mpsc, Arc},
    time::Instant,
};
use tiny_skia::Pixmap;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
const WHITE: u32 = 0xffffff;
#[derive(Clone)]
enum Drag {
    New,
    Edit,
    Move(Scene, i32, Option<usize>),
    Crop,
}
struct Preview {
    decoded: Option<Pixmap>,
    image: Pixmap,
    data: Vec<u8>,
    path: PathBuf,
    replace: bool,
    q: u8,
}
struct Editor {
    h: HWND,
    cfg: Config,
    base: Arc<Pixmap>,
    image: ID2D1Bitmap,
    tile: Option<(Box2, ID2D1Bitmap)>,
    dirty: bool,
    all: Box2,
    mon: Box2,
    pos: Pt,
    origin: Pt,
    history: History,
    selected: Option<usize>,
    drag: Option<Drag>,
    shape: &'static str,
    tool: &'static str,
    edit: bool,
    more: bool,
    op: i32,
    polygon: bool,
    typing: bool,
    video: bool,
    record: bool,
    window: usize,
    buttons: Vec<Button>,
    hover: &'static str,
    pressed: &'static str,
    hover_at: Instant,
    shown: Instant,
    zoom: i32,
    tip: String,
    ink: u32,
    picker: Option<Picker>,
    thickness: i32,
    opacity: i32,
    quit: bool,
    preview: Option<Preview>,
    rx: Option<mpsc::Receiver<Result<Preview>>>,
    saving: bool,
    copy_after: bool,
}
fn sound(c: &Config) {
    if c.on("Capture sound") {
        unsafe {
            windows_sys::Win32::Media::Audio::PlaySoundW(
                wide("SystemAsterisk").as_ptr(),
                null_mut(),
                0x10000 | 1,
            );
        }
    }
}
pub fn open(
    cfg: Config,
    frame: std::thread::JoinHandle<Result<Pixmap>>,
    quick: Option<Box2>,
) -> Result<()> {
    unsafe {
        let d = capture::desktop();
        let all = Box2(0, 0, d.2, d.3);
        let h = window(
            STAGE,
            Some(proc),
            WS_POPUP,
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            d.0,
            d.1,
            d.2,
            d.3,
        );
        ensure!(!h.is_null(), "Cannot open selection overlay");
        let fast = quick.is_some() && !cfg.on("Preview on save") && cfg.n("Target KiB") == 0;
        let canvas = if fast {
            None
        } else {
            Some(Canvas::new(h, d.2, d.3)?)
        };
        let base = frame
            .join()
            .map_err(|_| anyhow::anyhow!("Capture worker stopped"))??;
        let mut mouse = POINT::default();
        GetCursorPos(&mut mouse);
        let pos = (mouse.x - d.0, mouse.y - d.1);
        let mut history = History::default();
        history.now.scale = cfg.n("Image scale %");
        if let Some(b) = quick {
            history.now.shapes.push(Item {
                kind: "rectangle",
                b,
                ..Default::default()
            });
            if !cfg.on("Preview on save") && cfg.n("Target KiB") == 0 {
                let p = paint::render(&base, &history.now, b, 0).context("Empty capture")?;
                let p = paint::transform(p, 0, history.now.scale);
                drop(base);
                if cfg.on("Copy automatically") || !cfg.on("Save automatically") {
                    export::copy(h, &p)?;
                }
                if cfg.on("Save automatically") {
                    let fmt = cfg.s("Image format").to_ascii_lowercase();
                    let (bytes, _) = export::compressed(&p, &fmt, &cfg)?;
                    export::write(&cfg.filename(&fmt), &bytes, false)?;
                }
                sound(&cfg);
                DestroyWindow(h);
                return Ok(());
            }
        }
        let canvas = canvas.context("Render target unavailable")?;
        let image = canvas.bitmap(base.width(), base.height(), base.data())?;
        let mut v = Editor {
            h,
            ink: cfg.rgb("Ink RGB"),
            picker: None,
            thickness: cfg.n("Stroke (px)"),
            opacity: cfg.n("Opacity %"),
            cfg,
            base: Arc::new(base),
            image,
            tile: None,
            dirty: true,
            all,
            mon: capture::monitor(pos),
            pos,
            origin: pos,
            history,
            selected: None,
            drag: None,
            shape: "rectangle",
            tool: "pointer",
            edit: quick.is_some(),
            more: false,
            op: 0,
            polygon: false,
            typing: false,
            video: false,
            record: false,
            window: 0,
            buttons: vec![],
            hover: "",
            pressed: "",
            hover_at: Instant::now(),
            shown: Instant::now(),
            zoom: 8,
            tip: String::new(),
            quit: false,
            preview: None,
            rx: None,
            saving: false,
            copy_after: false,
        };
        v.animate();
        if quick.is_some() {
            v.export("confirm");
        }
        run(h, canvas, &mut v)?;
        if v.record {
            let scene = v.history.now.clone();
            let cfg = v.cfg.clone();
            let target = v.window;
            drop(v);
            let mut m = MSG::default();
            PeekMessageW(&mut m, null_mut(), WM_QUIT, WM_QUIT, PM_REMOVE);
            windows_sys::Win32::Graphics::Dwm::DwmFlush();
            video::show(cfg, scene, target)?;
        }
        Ok(())
    }
}
impl Editor {
    fn animate(&mut self) {
        self.shown = Instant::now();
        self.tick();
        refresh(self.h);
    }
    fn tick(&self) {
        unsafe {
            SetTimer(self.h, 1, 15, None);
        }
    }
    fn bounds(&self) -> Option<Box2> {
        self.history
            .now
            .bounds()
            .map(|b| b.clip(self.all))
            .filter(|b| b.2 * b.3 > 0)
    }
    fn current(&self) -> Option<Box2> {
        self.selected
            .and_then(|i| self.history.now.ink.get(i))
            .map(|s| s.b)
            .or_else(|| self.bounds())
    }
    fn hit(&self, p: Pt) -> &'static str {
        self.buttons
            .iter()
            .find(|t| t.b.has(p))
            .map_or("", |t| t.id)
    }
    fn set_tool(&mut self, id: &'static str) {
        self.tool = id;
        self.typing = false;
        self.selected = None;
        self.edit = true;
        self.tip.clear();
    }
    fn fail(&mut self, e: anyhow::Error) {
        self.tip = "Export failed".into();
        notice(&format!("{e:#}"));
        unsafe {
            SetForegroundWindow(self.h);
        }
    }
    fn export(&mut self, action: &str) {
        if self.rx.is_some() {
            return;
        }
        if self.polygon {
            self.close_polygon();
            return;
        }
        let Some(r) = self.bounds() else {
            self.tip = "Draw a selection first".into();
            return;
        };
        if self.video && action == "confirm" {
            if !home().join("ffmpeg.exe").is_file() {
                self.tip = "Use the full package for video recording".into();
                return;
            }
            self.record = true;
            self.quit = true;
            return;
        }
        let save = action != "copy" && (action != "confirm" || self.cfg.on("Save automatically"));
        self.copy_after = !save || action == "confirm" && self.cfg.on("Copy automatically");
        let replace = action == "save_as";
        let path = if replace {
            let Some(p) = export::save_as(self.h, &self.cfg) else {
                return;
            };
            p
        } else {
            self.cfg
                .filename(&self.cfg.s("Image format").to_ascii_lowercase())
        };
        let base = self.base.clone();
        let scene = self.history.now.clone();
        let cfg = self.cfg.clone();
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.saving = save;
        self.tick();
        self.tip = "Preparing export…".into();
        std::thread::spawn(move || {
            let _ = tx.send((|| -> Result<Preview> {
                let p = paint::render(&base, &scene, r, 0).context("Empty capture")?;
                let image = paint::transform(p, scene.turn, scene.scale);
                let fmt = path
                    .extension()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_ascii_lowercase();
                let (data, q) = if save {
                    export::compressed(&image, &fmt, &cfg)?
                } else {
                    (vec![], 100)
                };
                let decoded = if save
                    && (cfg.on("Preview on save") || cfg.n("Target KiB") > 0 || scene.turn != 0)
                {
                    export::preview(&image, &data, &fmt)?
                } else {
                    None
                };
                Ok(Preview {
                    decoded,
                    image,
                    data,
                    path,
                    replace,
                    q,
                })
            })());
        });
    }
    fn finish(&mut self) {
        if let Some(v) = &self.preview {
            let res = (|| -> Result<()> {
                if self.saving {
                    export::write(&v.path, &v.data, v.replace)?;
                    self.saving = false;
                }
                if self.copy_after {
                    export::copy(self.h, &v.image)?;
                }
                Ok(())
            })();
            match res {
                Ok(()) => {
                    sound(&self.cfg);
                    self.quit = true;
                }
                Err(e) => self.fail(e),
            }
        }
    }
    fn timer(&mut self) {
        if let Some(rx) = &self.rx {
            if let Ok(result) = rx.try_recv() {
                self.rx = None;
                self.tip.clear();
                match result {
                    Ok(p) => {
                        let show = self.saving
                            && (self.cfg.on("Preview on save")
                                || self.cfg.n("Target KiB") > 0
                                || self.history.now.turn != 0);
                        self.preview = Some(p);
                        if !show {
                            self.finish();
                        }
                    }
                    Err(e) => self.fail(e),
                }
                refresh(self.h);
            }
        }
        if self.shown.elapsed().as_millis() < 160 || self.hover_at.elapsed().as_millis() < 160 {
            refresh(self.h);
        } else if self.rx.is_none()
            && (self.hover.is_empty() || self.hover_at.elapsed().as_millis() > 480)
        {
            unsafe {
                KillTimer(self.h, 1);
            }
            refresh(self.h);
        }
    }
    fn toolbar(&mut self, c: &mut Canvas, anim: f32) {
        self.buttons.clear();
        let m = self.mon;
        let r = self.bounds();
        let step = 52.min(((m.2 - 44) / 19).max(25));
        let spec = if self.video && self.edit {
            MOVIE
        } else if self.edit {
            EDIT
        } else {
            SHAPES
        };
        let extra = if self.edit && !self.video {
            "selection_rectangle more"
        } else {
            "more"
        };
        let w = width(spec, step) + width(extra, step) + 7;
        let x = r.map_or(m.mid().0, |r| r.mid().0) - w / 2;
        let height = if self.more
            || self.edit && !self.video && (self.tool != "pointer" || self.selected.is_some())
        {
            step * 2 + 32
        } else {
            step + 12
        };
        let y = r.map_or(m.1 + 42, |b| {
            if b.end().1 + height + 22 < m.end().1 {
                b.end().1 + 16
            } else if b.1 - height - 20 > m.1 {
                b.1 - height - 16
            } else {
                m.end().1 - height - 28
            }
        });
        let panel = fit(Box2(x, y, w, height), m);
        let y = panel.1 + ((1. - anim) * 5.) as i32;
        let active = [
            if self.video { "video" } else { "camera" },
            if self.edit { self.tool } else { self.shape },
            if self.more { "more" } else { "" },
            match self.op {
                1 => "add_selection",
                -1 => "subtract_selection",
                _ => "",
            },
        ];
        let a = if self.cfg.on("Animations") {
            (self.hover_at.elapsed().as_secs_f32() * 10.).min(1.)
        } else {
            1.
        };
        c.fade = anim.max(0.35);
        let bar = row(
            c,
            &mut self.buttons,
            spec,
            (panel.0, y),
            step,
            &active,
            self.hover,
            self.pressed,
            a,
        );
        row(
            c,
            &mut self.buttons,
            extra,
            (bar.end().0 + 7, y),
            step,
            &active,
            self.hover,
            self.pressed,
            a,
        );
        let y2 = y + step + 20;
        if self.more {
            let sub = if self.edit && !self.video { EXTRA } else { SUB };
            row(
                c,
                &mut self.buttons,
                sub,
                (panel.0, y2),
                step,
                &active,
                self.hover,
                self.pressed,
                a,
            );
        } else if self.edit && !self.video && (self.tool != "pointer" || self.selected.is_some()) {
            let style = row(
                c,
                &mut self.buttons,
                "minus plus | opacity eyedropper swatch",
                (panel.0, y2),
                36,
                if self.picker.is_some() {
                    &["swatch"]
                } else {
                    &[]
                },
                self.hover,
                self.pressed,
                a,
            );
            let x = style.end().0 + 8;
            let b = Box2(x, y2, 158, 48);
            c.panel(b, 9);
            let chip = Box2(x + 12, y2 + 14, 20, 20);
            self.buttons.push(Button {
                id: "ink",
                b: chip.pad(10),
            });
            c.fill(
                chip,
                10,
                self.picker.as_ref().map_or(self.ink, Picker::rgb),
                1.,
            );
            c.edge(
                chip,
                10,
                if self.hover == "ink" { WHITE } else { 0x555555 },
                1.,
            );
            c.text(
                &format!("{} px     {}%", self.thickness, self.opacity),
                Box2(x + 36, y2, 114, 48),
                14,
                WHITE,
                true,
            );
        }
        c.fade = 1.;
        if let Some(picker) = &mut self.picker {
            picker.paint(c, "Ink color");
            return;
        }
        if !self.hover.is_empty() && self.hover_at.elapsed().as_millis() > 450 {
            if let Some(btn) = self.buttons.iter().find(|b| b.id == self.hover) {
                let y = if btn.b.1 > m.1 + 45 {
                    btn.b.1 - 44
                } else {
                    btn.b.end().1 + 8
                };
                badge(c, &hint(self.hover), (btn.b.mid().0, y), m);
            }
        }
        if !self.tip.is_empty() {
            badge(c, &self.tip, (m.mid().0, m.1 + 8), m);
        }
    }
    fn render_preview(&mut self, c: &mut Canvas) {
        let v = self.preview.as_ref().unwrap();
        let m = self.mon;
        let (w, h) = (v.image.width(), v.image.height());
        let k = ((m.2 - 100) as f32 / w as f32)
            .min((m.3 - 170) as f32 / h as f32)
            .min(1.);
        let (a, b) = ((w as f32 * k) as i32, (h as f32 * k) as i32);
        let (x, y) = m.mid();
        let r = Box2(x - a / 2, y - b / 2 - 35, a, b);
        c.fill(self.all, 0, 0, 0.9);
        c.panel(r.pad(6), 8);
        if let Ok(img) = c.bitmap(w, h, v.decoded.as_ref().unwrap_or(&v.image).data()) {
            c.image(&img, r, None);
        }
        let s=format!("{} × {}     •     {:.1} KiB     •     {:.2}× compressed     •     Q{}     •     Enter to export",w,h,v.data.len() as f64/1024.,w as f64*h as f64*4./v.data.len().max(1) as f64,v.q);
        badge(c, &s, (x, r.end().1 + 15), m);
        self.buttons.clear();
        row(
            c,
            &mut self.buttons,
            "left play close",
            (x - 67, r.end().1 + 53),
            40,
            &["play"],
            self.hover,
            self.pressed,
            1.,
        );
    }
    fn draw(&mut self, c: &mut Canvas) {
        c.image(&self.image, self.all, None);
        if self.preview.is_some() {
            self.render_preview(c);
            return;
        }
        let anim = if self.cfg.on("Animations") {
            1. - (1. - (self.shown.elapsed().as_secs_f32() / 0.12).min(1.)).powi(3)
        } else {
            1.
        };
        let t = self.cfg.n("Border (px)");
        c.fill(self.all, 0, 0, self.cfg.n("Dimming %") as f32 / 100.);
        if let Some(b) = self.bounds() {
            let simple = self.history.now.shapes.len() == 1
                && matches!(
                    self.history.now.shapes[0].kind,
                    "rectangle" | "square" | "window" | "full"
                );
            if simple && self.history.now.ink.is_empty() {
                c.image(&self.image, b, Some(b));
            } else {
                if self.dirty {
                    // Preview a new color without changing undo history during drags.
                    let mut preview;
                    let scene = if let (Some(picker), Some(i)) = (&self.picker, self.selected) {
                        preview = self.history.now.clone();
                        preview.ink[i].color = picker.rgb();
                        &preview
                    } else {
                        &self.history.now
                    };
                    self.tile = paint::render(&self.base, scene, b, if simple { 0 } else { t })
                        .and_then(|p| {
                            c.bitmap(p.width(), p.height(), p.data())
                                .ok()
                                .map(|v| (b, v))
                        });
                    self.dirty = false;
                }
                if let Some((r, img)) = &self.tile {
                    c.image(img, *r, None);
                }
            }
            if simple {
                c.edge(b, 3, 0, t as f32 + 2.);
                c.edge(b, 3, WHITE, t as f32);
            }
            let sel = self.current().unwrap_or(b);
            if self.selected.is_some() {
                c.edge(sel.pad(4), 2, WHITE, 1.);
            }
            c.handles(sel, t, anim);
            let y = if b.1 >= self.mon.1 + 43 {
                b.1 - 40
            } else {
                b.1 + 10
            };
            badge(c, &format!("{} × {}", b.2, b.3), (b.mid().0, y), self.mon);
        }
        if matches!(self.drag, Some(Drag::Crop)) {
            c.edge(Box2::from(self.origin, self.pos), 0, WHITE, 2.);
        }
        if self.drag.is_none() && !self.polygon {
            self.toolbar(c, anim);
        } else {
            self.buttons.clear();
        }
        if self.picker.is_none()
            && self.cfg.on("Magnifier")
            && (!self.edit
                || self.tool == "eyedropper"
                || matches!(self.drag, Some(Drag::Move(_, _, None))))
            && self.hover.is_empty()
            && self.rx.is_none()
        {
            let (x, y) = self.pos;
            let k = self.zoom;
            let r = fit(
                Box2(
                    if x + k * 13 + 34 < self.mon.end().0 {
                        x + 24
                    } else {
                        x - k * 13 - 24
                    },
                    y + 24,
                    k * 13,
                    k * 13,
                ),
                self.mon,
            );
            c.panel(r.pad(3), 6);
            c.image(&self.image, r, Some(Box2(x - 6, y - 6, 13, 13)));
            let (x, y) = r.mid();
            c.edge(Box2(x - k / 2, y - k / 2, k, k), 0, 0, 3.);
            c.edge(Box2(x - k / 2, y - k / 2, k, k), 0, WHITE, 1.);
        }
    }

    fn new_item(&self, kind: &'static str) -> Item {
        Item {
            kind,
            color: self.ink,
            width: self.thickness,
            alpha: (self.opacity * if kind == "highlighter" { 85 } else { 255 } / 100) as u8,
            radius: self.cfg.n("Corner radius"),
            smooth: self.cfg.n("Lasso smoothing"),
            sub: self.op < 0,
            ..Default::default()
        }
    }
    fn recolor(&mut self) {
        if let Some(i) = self.selected {
            self.history.checkpoint();
            let s = &mut self.history.now.ink[i];
            s.color = self.ink;
            s.width = self.thickness;
            s.alpha = (self.opacity * if s.kind == "highlighter" { 85 } else { 255 } / 100) as u8;
            self.dirty = true;
        }
    }
    fn remove(&mut self) {
        if let Some(i) = self.selected.take() {
            self.history.checkpoint();
            self.history.now.ink.remove(i);
            self.typing = false;
            self.dirty = true;
        }
    }
    fn select_box(&mut self, r: Box2, kind: &'static str) {
        self.history.checkpoint();
        let mut item = self.new_item(kind);
        item.sub = false;
        item.b = r;
        self.history.now.shapes = vec![item];
        self.history.now.crop = None;
        self.history.now.ink.clear();
        self.selected = None;
        self.edit = true;
        self.op = 0;
        self.dirty = true;
        self.more = false;
        self.animate();
    }
    fn close_polygon(&mut self) {
        self.polygon = false;
        if let Some(s) = self.history.now.shapes.last_mut() {
            let pts = s.pts.clone();
            if pts.len() < 4 {
                self.history.travel(false);
                return;
            }
            s.pts = Arc::default();
            for &p in &pts[..pts.len() - 1] {
                s.add(p);
            }
        }
        self.edit = true;
        self.op = 0;
        self.dirty = true;
        self.animate();
    }
    fn history(&mut self, redo: bool) {
        self.history.travel(redo);
        self.selected = None;
        self.typing = false;
        self.edit = self.bounds().is_some();
        self.dirty = true;
    }
    fn action(&mut self, id: &'static str) {
        self.tip.clear();
        if self.rx.is_some() {
            return;
        }
        if self.preview.is_some() {
            match id {
                "play" | "confirm" => self.finish(),
                "left" => {
                    self.preview = None;
                    self.dirty = true;
                }
                "close" => self.quit = true,
                _ => {}
            }
            return;
        }
        match id {
            "camera" | "video" => {
                self.video = id == "video";
                self.more = false;
                self.edit = self.bounds().is_some();
                self.tool = "pointer";
            }
            "timer" => {
                let key = if self.video {
                    "Countdown (s)"
                } else {
                    "Delay (s)"
                };
                let next = match self.cfg.n(key) {
                    0 => 3,
                    3 => 5,
                    5 => 10,
                    _ => 0,
                };
                self.cfg.put(key, &next.to_string());
                if self.video {
                    self.tip = format!("Countdown    {next} s");
                } else {
                    if let Err(e) = self.cfg.save() {
                        self.fail(e.into());
                    } else {
                        self.tip = format!("Next screenshot delay    {next} s");
                    }
                }
            }
            "settings" => {
                launch("settings");
                self.quit = true;
            }
            "close" => self.quit = true,
            "more" => self.more = !self.more,
            "selection_rectangle" => {
                self.edit = false;
                self.more = true;
                self.selected = None;
                self.tool = "pointer";
            }
            "add_selection" | "subtract_selection" => {
                self.op = if id == "add_selection" { 1 } else { -1 };
                self.edit = false;
                self.more = false;
                self.tip = if self.op > 0 {
                    "Add area"
                } else {
                    "Subtract area"
                }
                .into();
            }
            "full" => {
                self.window = 0;
                self.select_box(self.all, "full");
            }
            "window" | "rectangle" | "square" | "polygon" | "heart" | "lasso" | "ellipse"
            | "circle" | "rounded"
                if !self.edit || self.video =>
            {
                self.shape = id;
                self.edit = false;
                self.more = false;
                self.selected = None;
                self.window = 0;
                self.tool = "pointer";
            }
            "confirm" if !self.edit && self.more => {
                self.edit = self.bounds().is_some();
                self.more = false;
            }
            "confirm" | "record" => self.export("confirm"),
            "copy" | "save" | "save_as" => self.export(id),
            "undo" | "redo" => self.history(id == "redo"),
            "delete" => self.remove(),
            "clear" => {
                self.history.checkpoint();
                self.history.now.ink.clear();
                self.selected = None;
                self.dirty = true;
            }
            "rotate_cw" => {
                self.history.checkpoint();
                self.history.now.turn = (self.history.now.turn + 1) % 4;
                self.tip = format!("Export rotation    {}°", self.history.now.turn * 90);
            }
            "resize" => {
                self.history.checkpoint();
                let s = &mut self.history.now.scale;
                *s = match *s {
                    100 => 75,
                    75 => 50,
                    50 => 25,
                    25 => 125,
                    125 => 150,
                    150 => 200,
                    _ => 100,
                };
                self.tip = format!("Export size    {}%", s);
            }
            "swatch" | "ink" => {
                if let Some(button) = self.buttons.iter().find(|b| b.id == "swatch") {
                    let toolbar = self
                        .buttons
                        .iter()
                        .filter(|b| b.id != "ink")
                        .fold(button.b, |r, b| r.union(b.b));
                    let anchor = Box2(button.b.mid().0, toolbar.1 - 6, 0, toolbar.3 + 12);
                    self.picker = Some(Picker::new(anchor, self.mon, self.ink));
                    self.hover = "";
                    self.pressed = "";
                }
            }
            "minus" | "plus" | "opacity" => {
                match id {
                    "minus" => self.thickness = (self.thickness - 1).max(1),
                    "plus" => self.thickness = (self.thickness + 1).min(80),
                    _ => {
                        self.opacity = if self.opacity <= 20 {
                            100
                        } else {
                            self.opacity - 20
                        }
                    }
                }
                self.recolor();
            }
            "rect" => self.set_tool("rect"),
            "oval" => self.set_tool("oval"),
            _ => {
                self.set_tool(id);
                self.more = false;
            }
        }
    }
    fn down_at(&mut self, p: Pt) {
        if self.rx.is_some() {
            return;
        }
        let id = self.hit(p);
        if !id.is_empty() {
            self.pressed = id;
            self.action(id);
            return;
        }
        if self.preview.is_some() {
            return;
        }
        self.hover = "";
        self.tip.clear();
        self.origin = p;
        self.typing = false;
        self.mon = capture::monitor(p);
        if !self.edit {
            if self.shape == "window" {
                if let Some((h, r)) = capture::under(p, self.h) {
                    self.window = h as usize;
                    self.select_box(r, "window");
                }
                return;
            }
            if self.polygon {
                let s = self.history.now.shapes.last_mut().unwrap();
                let start = s.pts[0];
                if s.pts.len() >= 4 && (start.0 - p.0).abs() < 9 && (start.1 - p.1).abs() < 9 {
                    self.close_polygon();
                } else {
                    s.add(p);
                    Arc::make_mut(&mut s.pts).push(p);
                }
                self.dirty = true;
                return;
            }
            self.begin(p);
            return;
        }
        if self.tool == "eyedropper" {
            if let Some(c) = self.base.pixel(p.0 as _, p.1 as _) {
                self.ink = (c.red() as u32) << 16 | (c.green() as u32) << 8 | c.blue() as u32;
                self.recolor();
                self.tool = "pen";
            }
            return;
        }
        if self.tool == "crop" {
            self.drag = Some(Drag::Crop);
            return;
        }
        let hit = self.history.now.ink.iter().rposition(|s| s.b.pad(6).has(p));
        if self.tool == "eraser" {
            self.selected = hit;
            self.remove();
            return;
        }
        if self.tool == "pointer" {
            let selected = self
                .selected
                .filter(|i| self.history.now.ink[*i].b.pad(7).has(p))
                .or(hit);
            self.selected = selected;
            if let Some(i) = selected {
                let it = &self.history.now.ink[i];
                self.ink = it.color;
                self.thickness = it.width;
                self.opacity =
                    it.alpha as i32 * 100 / if it.kind == "highlighter" { 85 } else { 255 };
            }
            if let Some(b) = self.current() {
                let e = b.edge(p);
                if e >= 0 {
                    self.history.checkpoint();
                    self.drag = Some(Drag::Move(self.history.now.clone(), e, self.selected));
                    return;
                }
            }
            self.edit = false;
            self.begin(p);
            return;
        }
        let Some(b) = self.bounds() else {
            return;
        };
        if !b.has(p) {
            return;
        }
        self.history.checkpoint();
        let mut it = self.new_item(match self.tool {
            "rect" => "rectangle",
            "oval" => "ellipse",
            id => id,
        });
        it.add(p);
        self.selected = Some(self.history.now.ink.len());
        if it.kind == "text" {
            self.typing = true;
            it.b = Box2(p.0, p.1, 2, 20 + self.thickness * 3);
            self.tip = "Type text   •   Enter to finish".into();
        } else if it.kind == "number" {
            let d = 26 + self.thickness * 2;
            it.b = Box2(p.0 - d / 2, p.1 - d / 2, d, d);
            it.text = (1 + self
                .history
                .now
                .ink
                .iter()
                .filter(|s| s.kind == "number")
                .count())
            .to_string();
        } else {
            self.drag = Some(Drag::Edit);
        }
        self.history.now.ink.push(it);
        self.dirty = true;
    }
    fn begin(&mut self, p: Pt) {
        self.history.checkpoint();
        if self.op == 0 || self.history.now.shapes.is_empty() {
            self.history.now.shapes.clear();
            self.history.now.ink.clear();
            self.history.now.crop = None;
            self.op = 0;
        }
        let mut item = self.new_item(self.shape);
        item.add(p);
        self.window = 0;
        if self.shape == "polygon" {
            self.polygon = true;
            Arc::make_mut(&mut item.pts).push(p);
        } else {
            self.drag = Some(Drag::New);
        }
        self.history.now.shapes.push(item);
        self.dirty = true;
    }
    fn motion(&mut self, p: Pt) {
        let prev = self.pos;
        self.pos = p;
        if self.polygon {
            if let Some(s) = self.history.now.shapes.last_mut() {
                let pts = Arc::make_mut(&mut s.pts);
                *pts.last_mut().unwrap() = p;
                s.b = pts
                    .iter()
                    .map(|p| Box2(p.0, p.1, 0, 0))
                    .reduce(Box2::union)
                    .unwrap();
                self.dirty = true;
            }
            refresh(self.h);
            return;
        }
        if self.drag.is_none() {
            let hit = self.hit(p);
            if hit != self.hover {
                self.hover = hit;
                self.hover_at = Instant::now();
                self.tick();
                refresh(self.h);
            }
            if !self.edit || self.tool == "eyedropper" {
                if capture::monitor(p) != self.mon && self.bounds().is_none() {
                    self.mon = capture::monitor(p);
                    refresh(self.h);
                }
                invalidate(self.h, Box2(prev.0 - 250, prev.1 - 220, 500, 480));
                invalidate(self.h, Box2(p.0 - 250, p.1 - 220, 500, 480));
            }
            return;
        }
        let d = (p.0 - self.origin.0, p.1 - self.origin.1);
        let lock = down(VK_SHIFT);
        let alt = down(VK_MENU);
        match self.drag.as_ref().unwrap() {
            Drag::New | Drag::Edit => {
                let s = if matches!(self.drag, Some(Drag::New)) {
                    self.history.now.shapes.last_mut()
                } else {
                    self.history.now.ink.last_mut()
                }
                .unwrap();
                match s.kind {
                    "lasso" | "pen" | "pencil" | "highlighter" => s.add(p),
                    "line" | "arrow" => {
                        s.b = Box2::from(self.origin, p);
                        s.pts = Arc::new(vec![self.origin, p]);
                    }
                    _ => {
                        s.b = Box2(self.origin.0, self.origin.1, 0, 0).drag(
                            10,
                            d,
                            lock || matches!(s.kind, "square" | "circle"),
                            alt,
                        );
                    }
                }
            }
            Drag::Move(orig, edge, sel) => {
                let mut scene = orig.clone();
                let a = sel
                    .map(|i| scene.ink[i].b)
                    .or_else(|| scene.bounds())
                    .unwrap();
                let mut b = a.drag(
                    *edge,
                    d,
                    lock || scene.shapes.len() == 1
                        && matches!(scene.shapes[0].kind, "square" | "circle"),
                    alt,
                );
                if *edge == 0 {
                    b.0 = b.0.clamp(0, (self.all.2 - b.2).max(0));
                    b.1 = b.1.clamp(0, (self.all.3 - b.3).max(0));
                }
                if let Some(i) = sel {
                    scene.ink[*i].transform(a, b);
                } else {
                    scene.transform(a, b);
                    self.window = 0;
                }
                self.history.now = scene;
            }
            Drag::Crop => {}
        }
        self.dirty = true;
        refresh(self.h);
    }
    fn up(&mut self, p: Pt) {
        self.pressed = "";
        if self.drag.is_some() {
            self.motion(p);
        }
        match self.drag.take() {
            Some(Drag::New) => {
                if self.bounds().is_none() {
                    self.history.travel(false);
                }
                self.edit = self.bounds().is_some();
                self.op = 0;
                self.more = false;
                self.animate();
            }
            Some(Drag::Crop) => {
                if let Some(b) = self.bounds() {
                    let crop = b.clip(Box2::from(p, self.origin));
                    if crop.2 * crop.3 > 0 {
                        self.history.checkpoint();
                        self.history.now.crop = Some(crop);
                        self.dirty = true;
                        self.tool = "pointer";
                    }
                }
            }
            Some(Drag::Move(..)) => {
                if self.bounds().is_none() {
                    self.history.travel(false);
                }
            }
            _ => {}
        }
        self.dirty = true;
    }
    fn key(&mut self, key: u32) -> bool {
        if self.rx.is_some() {
            return true;
        }
        if hot(self.cfg.s("Cancel")) == Some((mods(), key)) || key == 27 {
            self.quit = true;
            return true;
        }
        if self.preview.is_some() {
            if key == 13 {
                self.finish();
            }
            return true;
        }
        if self.typing && key == 13 {
            self.typing = false;
            self.tip.clear();
            self.tool = "pointer";
            return true;
        }
        if self.typing && !down(VK_CONTROL) {
            return false;
        }
        if self.drag.is_some() {
            return true;
        }
        if down(VK_CONTROL) {
            match key {
                90 => self.history(false),
                89 => self.history(true),
                67 => self.export("copy"),
                83 => self.export(if down(VK_SHIFT) { "save_as" } else { "save" }),
                _ => {}
            }
            return true;
        }
        match key {
            13 => self.export("confirm"),
            46 => self.remove(),
            37..=40 => {
                if let Some(a) = self.current() {
                    let k = if down(VK_SHIFT) { 10 } else { 1 };
                    let (dx, dy) = match key {
                        37 => (-k, 0),
                        38 => (0, -k),
                        39 => (k, 0),
                        _ => (0, k),
                    };
                    let b = a.shift(dx, dy);
                    self.history.checkpoint();
                    if let Some(i) = self.selected {
                        self.history.now.ink[i].transform(a, b);
                    } else if b.clip(self.all) == b {
                        self.history.now.transform(a, b);
                        self.window = 0;
                    }
                    self.dirty = true;
                }
            }
            82 | 67 | 72 | 76 | 87 | 70 | 81 | 69 | 71 => {
                self.edit = false;
                self.action(match key {
                    82 => "rectangle",
                    67 => "circle",
                    72 => "heart",
                    76 => "lasso",
                    87 => "window",
                    70 => "full",
                    81 => "square",
                    69 => "ellipse",
                    _ => "polygon",
                });
            }
            86 => self.action("video"),
            83 => self.action("camera"),
            77 | 80 | 65 | 84 if self.edit => self.set_tool(match key {
                77 => "pointer",
                80 => "pen",
                65 => "arrow",
                _ => "text",
            }),
            _ => return false,
        }
        true
    }
}
impl View for Editor {
    fn done(&self) -> bool {
        self.quit
    }
    fn paint(&mut self, c: &mut Canvas) {
        self.draw(c);
    }
    fn event(&mut self, h: HWND, m: u32, w: usize, l: isize) -> bool {
        let p = xy(l);
        if let Some(picker) = &mut self.picker {
            let previous = picker.rgb();
            let response = picker.event(h, m, w, l);
            match response {
                Response::Pass => (),
                Response::Handled => return true,
                Response::Changed => {
                    self.dirty |= self.selected.is_some() && previous != picker.rgb();
                    refresh(h);
                    return true;
                }
                Response::Accept | Response::Outside | Response::Cancel => {
                    picker.release();
                    if !matches!(response, Response::Cancel) {
                        self.ink = picker.rgb();
                        if let Some(i) = self.selected {
                            if self.history.now.ink[i].color != self.ink {
                                self.history.checkpoint();
                                self.history.now.ink[i].color = self.ink;
                            }
                        }
                    }
                    self.picker = None;
                    self.dirty |= self.selected.is_some();
                    refresh(h);
                    if !matches!(response, Response::Outside) {
                        return true;
                    }
                    if m == WM_LBUTTONDOWN {
                        // Allow the next stroke to start without an extra confirmation click.
                        match self.hit(p) {
                            "swatch" | "ink" => return true,
                            "" if !matches!(
                                self.tool,
                                "pen"
                                    | "pencil"
                                    | "highlighter"
                                    | "line"
                                    | "arrow"
                                    | "rect"
                                    | "oval"
                                    | "circle"
                                    | "rounded"
                                    | "text"
                                    | "number"
                            ) || !self.bounds().is_some_and(|b| b.has(p)) =>
                            {
                                return true
                            }
                            _ => (),
                        }
                    }
                }
            }
        }
        match m {
            WM_TIMER => {
                self.timer();
                return true;
            }
            WM_MOUSEMOVE => {
                self.motion(p);
                return true;
            }
            WM_LBUTTONDOWN => {
                self.down_at(p);
                if self.drag.is_some() {
                    unsafe {
                        SetCapture(h);
                    }
                }
            }
            WM_LBUTTONUP => {
                unsafe {
                    ReleaseCapture();
                }
                self.up(p);
            }
            WM_RBUTTONDOWN => {
                if self.polygon {
                    self.close_polygon();
                } else {
                    self.more = !self.more;
                }
            }
            WM_MOUSEWHEEL => {
                self.zoom = (self.zoom + if (w as i32) > 0 { 2 } else { -2 }).clamp(4, 16)
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                if !self.key(w as _) {
                    return false;
                }
            }
            WM_CHAR if self.typing => {
                if let Some(i) = self.selected {
                    if let Some(it) = self.history.now.ink.get_mut(i) {
                        if w == 8 {
                            it.text.pop();
                        } else if w >= 32 {
                            if let Some(ch) = char::from_u32(w as _) {
                                it.text.push(ch);
                            }
                        }
                        it.b.2 = (it.text.chars().count() as i32 * it.b.3 / 2).max(2);
                        self.dirty = true;
                    }
                }
            }
            x if x == WM_APP + 10 => self.quit = true,
            _ => return false,
        }
        refresh(h);
        true
    }
}
