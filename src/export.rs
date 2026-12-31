use crate::{common::*, paint::*};
use anyhow::{bail, ensure, Context, Result};
use std::{
    fs,
    io::Write,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use tiny_skia::Pixmap;
use windows_sys::Win32::{
    System::{DataExchange::*, Memory::*},
    UI::Controls::Dialogs::*,
};
pub fn ff() -> Command {
    let mut cmd = Command::new(home().join("ffmpeg.exe"));
    cmd.creation_flags(0x08000000)
        .args(["-hide_banner", "-loglevel", "error", "-nostdin", "-y"]);
    cmd
}
fn png_bytes(w: u32, h: u32, rgba: &[u8]) -> Result<Vec<u8>> {
    let mut out = vec![];
    let mut enc = png::Encoder::new(&mut out, w, h);
    enc.set_filter(png::Filter::Adaptive);
    enc.set_compression(png::Compression::High);
    let mut colors = std::collections::HashMap::<[u8; 4], u8>::new();
    let mut pal = vec![];
    let mut alpha = vec![];
    let mut ix = Vec::new();
    for px in rgba.chunks_exact(4) {
        let a: [u8; 4] = px.try_into().unwrap();
        if let Some(i) = colors.get(&a) {
            ix.push(*i);
        } else if colors.len() < 256 {
            let i = colors.len() as u8;
            colors.insert(a, i);
            pal.extend_from_slice(&a[..3]);
            alpha.push(a[3]);
            ix.push(i);
        } else {
            break;
        }
    }
    if ix.len() == rgba.len() / 4 && ix.len() > pal.len() {
        enc.set_color(png::ColorType::Indexed);
        enc.set_palette(pal);
        if alpha.iter().any(|a| *a != 255) {
            enc.set_trns(alpha);
        }
        enc.write_header()?.write_image_data(&ix)?;
    } else {
        enc.set_color(png::ColorType::Rgba);
        enc.write_header()?.write_image_data(rgba)?;
    }
    Ok(out)
}
pub fn compressed(p: &Pixmap, fmt: &str, c: &Config) -> Result<(Vec<u8>, u8)> {
    let rgba = straight(
        p,
        (fmt == "jpeg" || fmt == "jpg").then(|| c.rgb("Background RGB")),
    );
    let (w, h) = (p.width(), p.height());
    let mode = c.s("Preset");
    let lossless = mode == "Lossless";
    let (lo, mut hi) = match mode {
        "High Quality" => (88, 96),
        "Balanced" => (68, 86),
        "Small" => (45, 67),
        "Extreme" => (20, 44),
        "Custom" => (c.n("Custom quality") as u8, c.n("Custom quality") as u8),
        _ => (100, 100),
    };
    let target = c.n("Target KiB") as usize * 1024;
    if c.on("Adaptive quality") && target == 0 && hi > lo {
        let mut count = 0;
        let mut edges = 0;
        for pair in rgba.chunks_exact(8).step_by(23) {
            count += 1;
            if pair[..3] == pair[4..7] {
                edges += 1;
            }
        }
        if edges * 3 < count {
            hi -= (hi - lo) / 3;
        }
    }
    let encode = |quality: u8| -> Result<Vec<u8>> {
        match fmt {
            "png" => png_bytes(w, h, &rgba),
            "jpeg" | "jpg" => {
                ensure!(
                    !lossless,
                    "JPEG is lossy. Choose PNG, WebP or a lossy preset."
                );
                let mut out = vec![];
                let mut e = jpeg_encoder::Encoder::new(&mut out, quality);
                e.set_optimized_huffman_tables(true);
                e.set_sampling_factor(jpeg_encoder::SamplingFactor::F_1_1);
                e.encode(
                    &rgba,
                    w.try_into()?,
                    h.try_into()?,
                    jpeg_encoder::ColorType::Rgba,
                )?;
                Ok(out)
            }
            "webp" => {
                let e = webp::Encoder::from_rgba(&rgba, w, h);
                Ok(if lossless {
                    e.encode_lossless()
                } else {
                    e.encode(quality as f32)
                }
                .to_vec())
            }
            "avif" => {
                ensure!(!lossless, "Use PNG or WebP for bit-exact lossless images.");
                let tmp = std::env::temp_dir().join(format!(
                    "VoidSnap-{}-{}.avif",
                    std::process::id(),
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)?
                        .as_nanos()
                ));
                let mut cmd = ff();
                cmd.args([
                    "-f",
                    "rawvideo",
                    "-pix_fmt",
                    "rgba",
                    "-s",
                    &format!("{w}x{h}"),
                    "-i",
                    "pipe:0",
                ]);
                if rgba.chunks_exact(4).any(|p| p[3] != 255) {
                    cmd.args(["-filter_complex","[0:v]format=rgba,split[c][a];[a]alphaextract,setparams=colorspace=bt709[alpha]","-map","[c]","-map","[alpha]","-pix_fmt:v:1","gray","-colorspace:v:1","bt709","-crf:v:1","0"]);
                }
                let mut child = cmd
                    .args([
                        "-c:v",
                        "libaom-av1",
                        "-cpu-used",
                        "7",
                        "-still-picture",
                        "1",
                        "-crf:v:0",
                        &((100 - quality) as u32 * 63 / 100).to_string(),
                        "-pix_fmt:v:0",
                        "yuv444p",
                    ])
                    .arg(&tmp)
                    .stdin(Stdio::piped())
                    .stderr(Stdio::piped())
                    .spawn()
                    .context("AVIF requires ffmpeg.exe beside VoidSnapEngine.exe")?;
                let write = child.stdin.take().unwrap().write_all(&rgba);
                let res = child.wait_with_output()?;
                let bytes = fs::read(&tmp);
                let _ = fs::remove_file(tmp);
                ensure!(
                    res.status.success(),
                    "AVIF encoder failed. {}",
                    String::from_utf8_lossy(&res.stderr)
                );
                write?;
                Ok(bytes?)
            }
            _ => bail!("Choose .png, .jpg, .webp or .avif"),
        }
    };
    let first = encode(hi)?;
    if target == 0 || first.len() <= target {
        return Ok((first, if fmt == "png" { 100 } else { hi }));
    }
    if hi > lo && fmt != "png" {
        let mut a = lo;
        let mut b = hi - 1;
        let mut best = None;
        while a <= b {
            let q = (a + b) / 2;
            let data = encode(q)?;
            if data.len() <= target {
                best = Some((data, q));
                a = q + 1;
            } else {
                b = q - 1;
            }
        }
        if let Some(v) = best {
            return Ok(v);
        }
    }
    bail!("Target of {} KiB is too small for this preset. Choose a smaller image scale, another preset or a larger target.",target/1024)
}
pub fn save_as(hwnd: HWND, c: &Config) -> Option<PathBuf> {
    unsafe {
        let mut path = [0u16; 32768];
        let ext = c.s("Image format").to_ascii_lowercase();
        let p = c.filename(&ext);
        let _ = fs::create_dir_all(p.parent()?);
        for (a, b) in path.iter_mut().zip(p.to_string_lossy().encode_utf16()) {
            *a = b;
        }
        let filter = wide(
            "Image (*.png, *.jpg, *.jpeg, *.webp, *.avif)\0*.png;*.jpg;*.jpeg;*.webp;*.avif\0",
        );
        let def = wide(&ext);
        let mut f = OPENFILENAMEW {
            lStructSize: std::mem::size_of::<OPENFILENAMEW>() as _,
            hwndOwner: hwnd,
            lpstrFile: path.as_mut_ptr(),
            nMaxFile: path.len() as _,
            lpstrFilter: filter.as_ptr(),
            lpstrDefExt: def.as_ptr(),
            Flags: OFN_OVERWRITEPROMPT | OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST,
            ..Default::default()
        };
        if GetSaveFileNameW(&mut f) == 0 {
            return None;
        }
        Some(PathBuf::from(String::from_utf16_lossy(
            &path[..path.iter().position(|v| *v == 0)?],
        )))
    }
}
pub fn write(path: &Path, data: &[u8], replace: bool) -> Result<()> {
    fs::create_dir_all(path.parent().unwrap())?;
    let tmp = path.with_extension(format!("{}.part", std::process::id()));
    let mut file = fs::File::create_new(&tmp)?;
    let res = (|| -> Result<()> {
        file.write_all(data)?;
        file.sync_all()?;
        drop(file);
        if replace {
            fs::rename(&tmp, path)?;
        } else {
            fs::hard_link(&tmp, path)?;
        }
        Ok(())
    })();
    let _ = fs::remove_file(tmp);
    res
}
unsafe fn put(format: u32, data: &[u8]) -> Result<()> {
    let h = GlobalAlloc(GMEM_MOVEABLE, data.len());
    ensure!(!h.is_null(), "Clipboard allocation failed");
    let p = GlobalLock(h);
    if p.is_null() {
        GlobalFree(h);
        bail!("Cannot lock clipboard buffer");
    }
    std::ptr::copy_nonoverlapping(data.as_ptr(), p.cast(), data.len());
    GlobalUnlock(h);
    if SetClipboardData(format, h).is_null() {
        GlobalFree(h);
        bail!("Windows refused clipboard data");
    }
    Ok(())
}
pub fn copy(hwnd: HWND, p: &Pixmap) -> Result<()> {
    unsafe {
        let (w, h) = (p.width(), p.height());
        let mut dib = vec![0u8; 124 + p.data().len()];
        for (i, n) in [
            (0, 124),
            (4, w),
            (8, (-(h as i32)) as u32),
            (12, 0x200001),
            (16, 3),
            (20, w * h * 4),
            (40, 0xff0000),
            (44, 0xff00),
            (48, 0xff),
            (52, 0xff000000),
            (56, 0x73524742),
        ] {
            dib[i..i + 4].copy_from_slice(&n.to_le_bytes());
        }
        dib[124..].copy_from_slice(p.data());
        for b in dib[124..].chunks_exact_mut(4) {
            b.swap(0, 2);
        }
        let png = if p.data().chunks_exact(4).any(|b| b[3] < 255) {
            Some(png_bytes(w, h, &straight(p, None))?)
        } else {
            None
        };
        for _ in 0..15 {
            if OpenClipboard(hwnd) != 0 {
                let result = (|| {
                    ensure!(EmptyClipboard() != 0, "Cannot clear clipboard");
                    if let Some(data) = &png {
                        put(RegisterClipboardFormatW(wide("PNG").as_ptr()), data)?;
                    }
                    put(17, &dib)
                })();
                CloseClipboard();
                return result;
            }
            std::thread::sleep(std::time::Duration::from_millis(8));
        }
        bail!("Clipboard busy. Try again.")
    }
}

// Decode the actual compressed colors for the confirmation view. Alpha is
// lossless in the image profiles offered by this tool.
pub fn preview(p: &Pixmap, data: &[u8], fmt: &str) -> Result<Option<Pixmap>> {
    let mut out = p.clone();
    let size = (p.width() * p.height()) as usize;
    let rgb = match fmt {
        "jpg" | "jpeg" => jpeg_decoder::Decoder::new(data).decode()?,
        "webp" => {
            let image = webp::Decoder::new(data)
                .decode()
                .context("WebP preview unavailable")?;
            if image.len() == size * 4 {
                image
                    .chunks_exact(4)
                    .flat_map(|v| [v[0], v[1], v[2]])
                    .collect()
            } else {
                image.to_vec()
            }
        }
        "avif" => {
            let mut cmd = ff();
            let mut child = cmd
                .args([
                    "-i",
                    "pipe:0",
                    "-map",
                    "0:v:0",
                    "-frames:v",
                    "1",
                    "-pix_fmt",
                    "rgb24",
                    "-f",
                    "rawvideo",
                    "pipe:1",
                ])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()?;
            let mut stdin = child.stdin.take().unwrap();
            let bytes = data.to_vec();
            let sender = std::thread::spawn(move || stdin.write_all(&bytes));
            let res = child.wait_with_output()?;
            let _ = sender.join();
            ensure!(
                res.status.success(),
                "Preview failed: {}",
                String::from_utf8_lossy(&res.stderr)
            );
            res.stdout
        }
        _ => return Ok(None),
    };
    ensure!(rgb.len() == size * 3, "Unexpected preview size");
    for (dst, src) in out.data_mut().chunks_exact_mut(4).zip(rgb.chunks_exact(3)) {
        if matches!(fmt, "jpg" | "jpeg") {
            dst[3] = 255;
        }
        for i in 0..3 {
            dst[i] = ((src[i] as u32 * dst[3] as u32 + 127) / 255) as u8;
        }
    }
    Ok(Some(out))
}
