use crate::{
    audio::Mixer, capture::*, common::*, draw::Canvas, export::ff, host::*, model::*, paint::rgba,
};
use anyhow::{bail, ensure, Context, Result};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
        mpsc, Arc,
    },
    thread,
    time::{Duration, Instant},
};
#[derive(Default)]
pub struct Signal {
    pub pause: AtomicBool,
    pub stop: AtomicBool,
    pub ms: AtomicU64,
    bytes: AtomicU64,
    phase: AtomicU64,
}
struct Panel {
    sig: Arc<Signal>,
    rx: mpsc::Receiver<Result<PathBuf>>,
    out: Option<Result<PathBuf>>,
    count: u64,
    started: Instant,
}
const W: i32 = 390;
impl View for Panel {
    fn done(&self) -> bool {
        self.out.is_some()
    }
    fn paint(&mut self, c: &mut Canvas) {
        c.panel(Box2(1, 1, W - 2, 56), 11);
        let s = &self.sig;
        let paused = s.pause.load(Relaxed);
        let t = s.ms.load(Relaxed) / 1000;
        let phase = s.phase.load(Relaxed);
        let label = match phase {
            0 => format!(
                "Ready in  {}",
                self.count.saturating_sub(self.started.elapsed().as_secs())
            ),
            1 => "Starting encoder".into(),
            2 => format!(
                "{}     {:02}:{:02}:{:02}",
                if paused { "PAUSED" } else { "REC" },
                t / 3600,
                t / 60 % 60,
                t % 60
            ),
            _ => "Finishing video".into(),
        };
        c.fill(
            Box2(17, 23, 12, 12),
            6,
            if paused { 0x888888 } else { 0xffffff },
            1.,
        );
        c.text(&label, Box2(40, 0, 158, 58), 16, 0xffffff, false);
        c.text(
            &format!("{:.1} MB", s.bytes.load(Relaxed) as f64 / 1e6),
            Box2(191, 0, 87, 58),
            13,
            0xaaaaaa,
            true,
        );
        if phase == 2 {
            c.icon(
                if paused { "play" } else { "pause" },
                Box2(288, 17, 24, 24),
                false,
            );
        }
        if phase < 3 {
            c.fill(Box2(333, 9, 42, 40), 8, 0xffffff, 1.);
            c.icon("stop", Box2(343, 18, 22, 22), true);
        }
    }
    fn event(&mut self, h: HWND, m: u32, w: usize, l: isize) -> bool {
        let s = &self.sig;
        match m {
            WM_TIMER => {
                match self.rx.try_recv() {
                    Ok(v) => self.out = Some(v),
                    Err(mpsc::TryRecvError::Disconnected) => {
                        self.out = Some(Err(anyhow::anyhow!("Recording stopped unexpectedly")))
                    }
                    _ => {}
                }
                refresh(h);
            }
            WM_LBUTTONDOWN => {
                let (x, _) = xy(l);
                if x >= 328 {
                    s.stop.store(true, Relaxed);
                } else if x >= 276 && s.phase.load(Relaxed) == 2 {
                    s.pause.fetch_xor(true, Relaxed);
                } else {
                    drag_window(h);
                }
            }
            WM_KEYDOWN if w == 32 => {
                s.pause.fetch_xor(true, Relaxed);
            }
            WM_KEYDOWN if w == 27 => s.stop.store(true, Relaxed),
            x if x == WM_APP + 10 => s.stop.store(true, Relaxed),
            _ => return false,
        }
        true
    }
}
pub fn show(c: Config, scene: Scene, target: usize) -> Result<()> {
    unsafe {
        let other = find(CTRL);
        if !other.is_null() {
            PostMessageW(other, WM_CLOSE, 0, 0);
            return Ok(());
        }
        ensure!(
            home().join("ffmpeg.exe").is_file(),
            "Recording requires the full portable package."
        );
        let (x, _) = center(W, 58);
        let d = desktop();
        let mut mouse = POINT::default();
        GetCursorPos(&mut mouse);
        let b = monitor((mouse.x - d.0, mouse.y - d.1));
        let h = window(
            CTRL,
            Some(proc),
            WS_POPUP | WS_SYSMENU,
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            x,
            b.1 + d.1 + 28,
            W,
            58,
        );
        ensure!(!h.is_null(), "Cannot open recording controls");
        rounded(h, W, 58);
        SetWindowDisplayAffinity(h, 0x11);
        SetTimer(h, 1, 100, None);
        let canvas = Canvas::new(h, W, 58)?;
        let sig = Arc::new(Signal::default());
        let ss = sig.clone();
        let (tx, rx) = mpsc::channel();
        let count = c.n("Countdown (s)") as u64;
        let mut panel = Panel {
            sig,
            rx,
            out: None,
            count,
            started: Instant::now(),
        };
        let worker = thread::spawn(move || {
            let result = record(&c, &scene, target, &ss, None);
            let _ = tx.send(result);
        });
        let status = run(h, canvas, &mut panel);
        panel.sig.stop.store(true, Relaxed);
        let _ = worker.join();
        status?;
        if let Some(result) = panel.out {
            result?;
        }
        Ok(())
    }
}
fn encoder(c: &Config, w: i32, h: i32) -> Result<String> {
    let codec = match c.s("Codec") {
        "HEVC" => "hevc",
        "AV1" => "av1",
        _ => "h264",
    };
    let lossless = c.s("Preset") == "Lossless";
    if c.on("Hardware encoding") && !lossless && c.s("Rate control") == "Bitrate" {
        let order = match c.s("Preferred encoder") {
            "NVENC" => ["nvenc", "mf", "qsv", "amf"],
            "AMF" => ["amf", "mf", "qsv", "nvenc"],
            "Quick Sync" => ["qsv", "mf", "nvenc", "amf"],
            _ => ["mf", "nvenc", "qsv", "amf"],
        };
        for suffix in order {
            let name = format!("{codec}_{suffix}");
            let mut cmd = ff();
            cmd.args([
                "-f",
                "lavfi",
                "-i",
                &format!("color=black:s={w}x{h}:r={}", c.n("Frames / second")),
                "-frames:v",
                "1",
                "-c:v",
                &name,
            ]);
            if suffix == "mf" {
                cmd.args(["-hw_encoding", "1", "-pix_fmt", "nv12"]);
            }
            cmd.args([
                "-b:v",
                &format!("{}k", c.n("Video kbps")),
                "-f",
                "null",
                "-",
            ]);
            if cmd.output()?.status.success() {
                return Ok(name);
            }
        }
    }
    Ok(match codec {
        "h264" if lossless => "libx264rgb",
        "h264" => "libx264",
        "hevc" => "libx265",
        _ => "libaom-av1",
    }
    .into())
}
fn software(cmd: &mut Command, name: &str) {
    if name == "libaom-av1" {
        cmd.args(["-cpu-used", "8", "-row-mt", "1", "-threads", "6"]);
    } else if name.starts_with("libx") {
        cmd.args(["-preset", "veryfast"]);
    }
}
fn finish(
    c: &Config,
    src: &Path,
    audio: Option<&Path>,
    out: &Path,
    frames: u64,
    fps: u64,
) -> Result<()> {
    let target = c.n("Target KiB") as u64 * 1024;
    let two = c.s("Rate control") == "Two pass";
    let audio_k = c.n("Audio kbps") as u64;
    let reencode =
        two || target > 0 && fs::metadata(src)?.len() + frames * audio_k * 125 / fps > target;
    let lossless = c.s("Preset") == "Lossless";
    ensure!(
        !reencode || !lossless,
        "A lossless capture cannot be shrunk to this target. The original MKV is retained."
    );
    let bitrate = if target == 0 {
        c.n("Video kbps") as u64
    } else {
        (target * 76 * fps / 10000 / frames.max(1)).saturating_sub(if audio.is_some() {
            audio_k
        } else {
            0
        })
    };
    ensure!(
        !reencode || bitrate >= 100,
        "Target too small. Reduce resolution or FPS, or increase target size. Original retained."
    );
    let temp = out.with_extension(format!("partial.{}", c.s("Container").to_lowercase()));
    ensure!(
        !temp.exists(),
        "An earlier partial export exists. Rename {}",
        temp.display()
    );
    if reencode && target > 0 {
        let text=format!("Target: {} KiB\nEstimated video rate: {} kbps\n\nRe-encode to fit this size? Lowering resolution or FPS may preserve more detail. Choose No to keep the original streams.",target/1024,bitrate);
        if unsafe {
            MessageBoxW(
                null_mut(),
                wide(&text).as_ptr(),
                wide("VoidSnap — Target size").as_ptr(),
                MB_YESNO | MB_TOPMOST,
            )
        } != IDYES
        {
            bail!("Original streams kept at {}", src.display());
        }
    }
    let log = src.with_extension("stats");
    for pass in if two { 1..=2 } else { 2..=2 } {
        let mut cmd = ff();
        cmd.arg("-i").arg(src);
        if let Some(path) = audio {
            if pass == 2 {
                cmd.args(["-f", "s16le", "-ar", "48000", "-ac", "2", "-i"])
                    .arg(path)
                    .args([
                        "-c:a",
                        if c.s("Container") == "WebM" {
                            "libopus"
                        } else {
                            "aac"
                        },
                        "-b:a",
                        &format!("{audio_k}k"),
                    ]);
            }
        }
        if reencode {
            let name = match c.s("Codec") {
                "HEVC" => "libx265",
                "AV1" => "libaom-av1",
                _ => "libx264",
            };
            cmd.args(["-c:v", name, "-b:v", &format!("{bitrate}k")]);
            software(&mut cmd, name);
            if two {
                if name == "libx265" {
                    cmd.args([
                        "-x265-params",
                        &format!(
                            "pass={pass}:stats={}",
                            log.to_string_lossy().replace('\\', "/").replace(':', "\\:")
                        ),
                    ]);
                } else {
                    cmd.args(["-pass", &pass.to_string(), "-passlogfile"])
                        .arg(&log);
                }
            }
        } else {
            cmd.args(["-c:v", "copy"]);
        }
        if pass == 1 {
            cmd.args(["-an", "-f", "null", "-"]);
        } else {
            cmd.arg(&temp);
        }
        let res = cmd.output()?;
        ensure!(
            res.status.success(),
            "Mux failed. {}\nOriginal retained at {}",
            String::from_utf8_lossy(&res.stderr),
            src.display()
        );
    }
    for suffix in ["", "-0.log", "-0.log.mbtree", ".cutree"] {
        let _ = fs::remove_file(format!("{}{suffix}", log.display()));
    }
    ensure!(
        target == 0 || fs::metadata(&temp)?.len() <= target,
        "Encoder exceeded target. Try a lower resolution or frame rate. Review {}",
        temp.display()
    );
    ensure!(
        !out.exists(),
        "Destination already exists. Review {}",
        temp.display()
    );
    fs::rename(temp, out)?;
    fs::remove_file(src)?;
    if let Some(path) = audio {
        fs::remove_file(path)?;
    }
    Ok(())
}
pub fn record(
    c: &Config,
    scene: &Scene,
    target: usize,
    s: &Signal,
    limit: Option<u64>,
) -> Result<PathBuf> {
    unsafe {
        windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_MULTITHREADED,
        )
        .ok()?;
    }
    let fps = c.n("Frames / second") as u64;
    let r = scene.bounds().context("Select a region")?;
    let d = desktop();
    let out = c.filename(&c.s("Container").to_ascii_lowercase());
    fs::create_dir_all(out.parent().unwrap())?;
    let src = out.with_extension("recording.mkv");
    let pcm = out.with_extension("recording.pcm");
    ensure!(
        !src.exists() && !pcm.exists(),
        "Interrupted capture with this name exists. Rename it before recording."
    );
    let vol = c.n("System volume %");
    let mic = c.n("Mic volume %");
    let scale = c.n("Video scale %");
    let w = (r.2 * scale / 100 + 1) & !1;
    let h = (r.3 * scale / 100 + 1) & !1;
    ensure!(w >= 2 && h >= 2, "Selection too small");
    ensure!(
        c.s("Container") != "WebM" || c.s("Codec") == "AV1",
        "Choose AV1 for WebM"
    );
    if c.s("Preset") == "Lossless" {
        ensure!(
            c.s("Codec") == "H.264" && scale == 100 && r.2 % 2 == 0 && r.3 % 2 == 0,
            "Lossless video requires H.264 RGB, 100% scale and even dimensions"
        );
    }
    let mask = scene.mask(r);
    let [red, g, b] = rgba(c.rgb("Background RGB"));
    for _ in 0..c.n("Countdown (s)") * 20 {
        if s.stop.load(Relaxed) {
            return Ok(out);
        }
        thread::sleep(Duration::from_millis(50));
    }
    s.phase.store(1, Relaxed);
    let name = encoder(c, w, h)?;
    #[cfg(test)]
    println!("selected encoder {name}");
    if s.stop.load(Relaxed) {
        return Ok(out);
    }
    let mut grab = Grab::new(r.shift(d.0, d.1), c.on("Desktop duplication"))?;
    let mut cmd = ff();
    cmd.args([
        "-f",
        "rawvideo",
        "-pix_fmt",
        "bgra",
        "-s",
        &format!("{}x{}", r.2, r.3),
        "-framerate",
        &fps.to_string(),
        "-i",
        "pipe:0",
        "-c:v",
        &name,
        "-g",
        &(fps * 2).to_string(),
    ]);
    let mut filters = Vec::new();
    if (r.2, r.3) != (w, h) {
        filters.push(if scale == 100 {
            format!("pad={w}:{h}")
        } else {
            format!("scale={w}:{h}")
        });
    }
    if c.s("Static frames") == "Skip" {
        filters.push("mpdecimate=max=10:hi=0:lo=0:frac=0".into());
        cmd.args(["-fps_mode", "vfr"]);
    }
    if !filters.is_empty() {
        cmd.args(["-vf", &filters.join(",")]);
    }
    if name.ends_with("_mf") {
        cmd.args(["-hw_encoding", "1"]);
    }
    if name != "libx264rgb" {
        cmd.args([
            "-pix_fmt",
            if name.ends_with("_mf") {
                "nv12"
            } else {
                "yuv420p"
            },
        ]);
    }
    software(&mut cmd, &name);
    if c.s("Preset") == "Lossless" {
        cmd.args(["-crf", "0"]);
    } else if c.s("Rate control") == "Quality" {
        let crf = match c.s("Preset") {
            "High Quality" => 17,
            "Small" => 30,
            "Extreme" => 37,
            "Custom" => 51 - c.n("Custom quality") / 2,
            _ => 23,
        };
        cmd.args(["-crf", &crf.to_string()]);
    } else {
        cmd.args(["-b:v", &format!("{}k", c.n("Video kbps"))]);
    }
    let mut mixer = if vol + mic > 0 {
        Some(Mixer::open(&pcm, vol, mic)?)
    } else {
        None
    };
    let mut child = cmd
        .args(["-cluster_time_limit", "1000", "-flush_packets", "1"])
        .arg(&src)
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut pipe = child.stdin.take().unwrap();
    let start = Instant::now();
    let mut paused = Duration::ZERO;
    let mut frames = 0u64;
    let mut last = 0;
    s.phase.store(2, Relaxed);
    let status = (|| -> Result<()> {
        loop {
            if s.stop.load(Relaxed) && frames > 0 {
                break;
            }
            if s.pause.load(Relaxed) {
                let a = Instant::now();
                thread::sleep(Duration::from_millis(30));
                paused += a.elapsed();
                if let Some(m) = &mut mixer {
                    m.update(frames * 48000 / fps, true)?;
                }
                continue;
            }
            let t = start.elapsed().saturating_sub(paused);
            let due = Duration::from_secs_f64(frames as f64 / fps as f64);
            if t < due {
                thread::sleep((due - t).min(Duration::from_millis(20)));
                continue;
            }
            if target != 0 {
                let Some(box2) = bounds(target as HWND) else {
                    break;
                };
                if (box2.2, box2.3) != (r.2, r.3) {
                    break;
                }
                if box2.shift(d.0, d.1) != grab.area {
                    grab = Grab::new(box2.shift(d.0, d.1), false)?;
                }
            }
            let data = grab.frame(c.on("Include cursor"), c.on("Show clicks"))?;
            if let Some(mask) = &mask {
                for (px, &alpha) in data.chunks_exact_mut(4).zip(mask.data()) {
                    if alpha != 255 {
                        for (k, bg) in [b, g, red].iter().enumerate() {
                            px[k] = ((px[k] as u32 * alpha as u32
                                + *bg as u32 * (255 - alpha as u32))
                                / 255) as u8;
                        }
                    }
                }
            }
            let goal = (t.as_secs_f64() * fps as f64) as u64 + 1;
            ensure!(
                goal.saturating_sub(frames) < fps * 4 + 8,
                "Encoder cannot keep up. Reduce resolution or FPS."
            );
            while frames < goal {
                pipe.write_all(data)?;
                frames += 1;
                if s.stop.load(Relaxed) {
                    break;
                }
            }
            if let Some(m) = &mut mixer {
                m.update((frames * 48000 / fps).saturating_sub(2400), false)?;
            }
            s.ms.store(frames * 1000 / fps, Relaxed);
            if frames >= last {
                let actual = fs::metadata(&src).map(|v| v.len()).unwrap_or_default();
                s.bytes.store(
                    actual.max(if actual < 1024 {
                        frames * c.n("Video kbps") as u64 * 125 / fps
                    } else {
                        0
                    }) + if mixer.is_some() {
                        frames * c.n("Audio kbps") as u64 * 125 / fps
                    } else {
                        0
                    },
                    Relaxed,
                );
                last = frames + fps / 3 + 1;
            }
            if limit.is_some_and(|n| frames >= n) {
                break;
            }
        }
        Ok(())
    })();
    s.phase.store(3, Relaxed);
    drop(pipe);
    drop(grab);
    if let Some(m) = &mut mixer {
        m.update(frames * 48000 / fps, false)?;
    }
    drop(mixer);
    let res = child.wait_with_output()?;
    ensure!(
        res.status.success(),
        "{} failed. {}",
        name,
        String::from_utf8_lossy(&res.stderr)
    );
    status?;
    if frames == 0 {
        bail!("Window disappeared before recording started");
    }
    finish(
        c,
        &src,
        (vol + mic > 0).then_some(pcm.as_path()),
        &out,
        frames,
        fps,
    )?;
    Ok(out)
}
