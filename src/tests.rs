use super::*;
use tiny_skia::{Color, Pixmap};
fn base() -> Pixmap {
    let mut p = Pixmap::new(320, 180).unwrap();
    p.fill(Color::from_rgba8(52, 88, 200, 255));
    for (i, c) in p.data_mut().chunks_exact_mut(4).enumerate() {
        if i / 15 % 2 == 0 {
            c[0] = 210;
        }
    }
    p
}
fn scene(kind: &'static str) -> Scene {
    let mut item = Item {
        kind,
        b: Box2(0, 0, 320, 180),
        radius: 20,
        smooth: 2,
        ..Default::default()
    };
    if matches!(kind, "square" | "circle") {
        item.b.2 = 180;
    }
    if matches!(kind, "polygon" | "lasso") {
        item.pts = std::sync::Arc::new(vec![(160, 0), (320, 90), (160, 180), (0, 90)]);
        item.smooth = 0;
    }
    Scene {
        shapes: vec![item],
        scale: 100,
        ..Default::default()
    }
}
#[test]
fn shapes_and_alpha() {
    let p = base();
    for kind in [
        "rectangle",
        "square",
        "circle",
        "ellipse",
        "heart",
        "lasso",
        "polygon",
        "rounded",
        "full",
        "window",
    ] {
        let s = scene(kind);
        let r = s.bounds().unwrap();
        let out = paint::render(&p, &s, r, 0).unwrap();
        assert_eq!(out.pixel(90, 90).unwrap().alpha(), 255, "{kind}");
        if matches!(
            kind,
            "circle" | "ellipse" | "heart" | "lasso" | "polygon" | "rounded"
        ) {
            assert_eq!(out.pixel(0, 0).unwrap().alpha(), 0, "{kind}");
        }
    }
    let mut s = scene("full");
    s.shapes.push(Item {
        kind: "circle",
        b: Box2(0, 0, 120, 120),
        sub: true,
        ..Default::default()
    });
    let out = paint::render(&p, &s, s.bounds().unwrap(), 0).unwrap();
    assert_eq!(&out.data()[(60 * 320 + 60) * 4..][..4], &[0; 4]);
}
#[test]
fn tools() {
    let p = base();
    let mut h = History::default();
    h.now = scene("full");
    for kind in [
        "line",
        "arrow",
        "rect",
        "rounded",
        "circle",
        "ellipse",
        "number",
        "text",
        "pen",
        "pencil",
        "highlighter",
        "redact",
        "blur",
        "pixelate",
    ] {
        h.checkpoint();
        h.now.ink.push(Item {
            kind,
            b: Box2(50, 50, 80, 40),
            pts: std::sync::Arc::new(vec![(50, 50), (130, 90)]),
            text: "7".into(),
            width: 4,
            color: 0xffffff,
            alpha: 255,
            radius: 14,
            ..Default::default()
        });
        let out = paint::render(&p, &h.now, h.now.bounds().unwrap(), 0).unwrap();
        assert!(out.data() != p.data(), "{kind}");
        if kind == "redact" {
            assert_eq!(&out.data()[(60 * 320 + 60) * 4..][..4], &[0, 0, 0, 255]);
        }
        h.travel(false);
        assert!(h.now.ink.is_empty());
        h.travel(true);
        assert_eq!(h.now.ink.len(), 1);
        h.travel(false);
    }
    let r = paint::transform(p, 1, 50);
    assert_eq!((r.width(), r.height()), (90, 160));
}
#[test]
fn compression() -> Result<()> {
    let p = base();
    let mut c = Config::load();
    c.put("Target KiB", "0");
    c.put("Preset", "Balanced");
    for fmt in ["png", "jpeg", "webp"] {
        let (bytes, q) = export::compressed(&p, fmt, &c)?;
        assert!(!bytes.is_empty());
        println!("{fmt}: {} bytes at {q}", bytes.len());
    }
    c.put("Preset", "Lossless");
    let (bytes, _) = export::compressed(&p, "webp", &c)?;
    let decoded = webp::Decoder::new(&bytes).decode().unwrap();
    assert_eq!(decoded.width(), 320);
    assert!(export::compressed(&p, "jpeg", &c).is_err());
    Ok(())
}
#[test]
#[ignore = "uses the local display and optional codecs"]
fn integration() -> Result<()> {
    let dir = home().join("checks");
    std::fs::create_dir_all(&dir)?;
    let mut c = Config::load();
    c.put("Save directory", &dir.to_string_lossy());
    c.put("Countdown (s)", "0");
    c.put("Target KiB", "0");
    c.put("Preset", "Balanced");
    c.put("Frames / second", "30");
    let p = base();
    let s = scene("heart");
    let out = paint::render(&p, &s, s.bounds().unwrap(), 0).unwrap();
    for fmt in ["png", "webp", "avif"] {
        let (data, _) = export::compressed(&out, fmt, &c)?;
        std::fs::write(dir.join(format!("heart.{fmt}")), &data)?;
        export::preview(&out, &data, fmt)?;
        println!("encoded {fmt}: {} bytes", data.len());
    }
    for i in 0..5 {
        let d = capture::desktop();
        let start = std::time::Instant::now();
        let mut g = capture::Grab::new(d, true)?;
        let buf = g.frame(false, false)?;
        assert_eq!(buf.len(), (d.2 * d.3 * 4) as usize);
        println!("capture {i} {} {:?} {:?}", g.backend(), d, start.elapsed());
    }
    for (fmt, codec, system) in [
        ("MP4", "H.264", "50"),
        ("MKV", "HEVC", "0"),
        ("WebM", "AV1", "0"),
    ] {
        c.put("Container", fmt);
        c.put("Codec", codec);
        c.put("System volume %", system);
        c.put("Mic volume %", "0");
        let mut area = scene("heart");
        area.shapes[0].b = Box2(50, 50, 320, 180);
        let start = std::time::Instant::now();
        match video::record(&c, &area, 0, &video::Signal::default(), Some(36)) {
            Ok(path) => {
                let status = export::ff()
                    .arg("-i")
                    .arg(&path)
                    .args(["-f", "null", "-"])
                    .output()?;
                println!(
                    "video {fmt} {} {} {:?} decoded {}",
                    path.display(),
                    std::fs::metadata(&path)?.len(),
                    start.elapsed(),
                    status.status.success()
                );
                assert!(status.status.success());
            }
            Err(e) => return Err(e),
        }
    }
    Ok(())
}
#[test]
fn coords_and_targets() -> Result<()> {
    let a = Box2(-720, 480, 500, 200);
    assert_eq!(a.clip(Box2(-300, 0, 800, 600)), Box2(-300, 480, 80, 120));
    assert_eq!(
        a.drag(10, (100, 40), true, false),
        Box2(-720, 480, 600, 240)
    );
    let p = base();
    let mut c = Config::load();
    c.put("Target KiB", "1");
    c.put("Preset", "High Quality");
    assert!(export::compressed(&p, "jpeg", &c).is_err());
    let (v, _) = export::compressed(&p, "png", &c)?;
    assert!(v.len() <= 1024);
    Ok(())
}

#[test]
#[ignore = "writes the Windows clipboard only if it is empty"]
fn clipboard_empty_only() -> Result<()> {
    use windows_sys::Win32::System::{DataExchange::*, Memory::*};
    unsafe {
        let h = window(
            "VoidSnap.ClipboardTest",
            Some(host::proc),
            WS_POPUP,
            WS_EX_TOOLWINDOW,
            0,
            0,
            1,
            1,
        );
        anyhow::ensure!(!h.is_null(), "Clipboard owner creation failed");
        anyhow::ensure!(
            CountClipboardFormats() == 0,
            "Clipboard already contains data. Nothing was changed."
        );
        let p = base();
        let s = scene("heart");
        let img = paint::render(&p, &s, s.bounds().unwrap(), 0).unwrap();
        export::copy(h, &img)?;
        anyhow::ensure!(OpenClipboard(h) != 0, "Cannot reopen clipboard");
        let v = GetClipboardData(17);
        let png = GetClipboardData(RegisterClipboardFormatW(wide("PNG").as_ptr()));
        let valid = !v.is_null() && !png.is_null() && GlobalSize(v) >= 124 + 320 * 180 * 4;
        if GetClipboardOwner() == h {
            EmptyClipboard();
        }
        CloseClipboard();
        DestroyWindow(h);
        assert!(valid);
    }
    Ok(())
}
