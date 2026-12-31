use crate::{common::*, model::*};
use windows::{
    core::{Interface, Result},
    Win32::Graphics::{
        Direct3D::*,
        Direct3D11::*,
        Dxgi::{Common::*, *},
    },
};
pub fn desktop() -> Box2 {
    unsafe {
        Box2(
            GetSystemMetrics(76),
            GetSystemMetrics(77),
            GetSystemMetrics(78),
            GetSystemMetrics(79),
        )
    }
}
pub fn bounds(h: HWND) -> Option<Box2> {
    unsafe {
        if IsWindowVisible(h) == 0 || IsIconic(h) != 0 {
            return None;
        }
        let mut r = RECT::default();
        if windows_sys::Win32::Graphics::Dwm::DwmGetWindowAttribute(
            h,
            9,
            (&mut r as *mut RECT).cast(),
            16,
        ) < 0
            && GetWindowRect(h, &mut r) == 0
        {
            return None;
        }
        let d = desktop();
        let b = Box2(
            r.left - d.0,
            r.top - d.1,
            r.right - r.left,
            r.bottom - r.top,
        )
        .clip(Box2(0, 0, d.2, d.3));
        (b.2 > 0 && b.3 > 0).then_some(b)
    }
}
pub fn under(p: Pt, exclude: HWND) -> Option<(HWND, Box2)> {
    unsafe {
        let mut h = GetTopWindow(null_mut());
        while !h.is_null() {
            let mut cloak = 0u32;
            windows_sys::Win32::Graphics::Dwm::DwmGetWindowAttribute(
                h,
                14,
                (&mut cloak as *mut u32).cast(),
                4,
            );
            if h != exclude
                && cloak == 0
                && GetWindowLongW(h, GWL_EXSTYLE) & WS_EX_TRANSPARENT as i32 == 0
            {
                if let Some(b) = bounds(h) {
                    if b.has(p) {
                        return Some((h, b));
                    }
                }
            }
            h = GetWindow(h, GW_HWNDNEXT);
        }
        None
    }
}
pub fn monitor(p: Pt) -> Box2 {
    unsafe {
        let d = desktop();
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as _,
            ..Default::default()
        };
        GetMonitorInfoW(
            MonitorFromPoint(
                POINT {
                    x: p.0 + d.0,
                    y: p.1 + d.1,
                },
                MONITOR_DEFAULTTONEAREST,
            ),
            &mut info,
        );
        let r = info.rcMonitor;
        Box2(
            r.left - d.0,
            r.top - d.1,
            r.right - r.left,
            r.bottom - r.top,
        )
    }
}
// DXGI provides linear scRGB on an HDR output. Apply a luminance shoulder
// in linear space before the standard sRGB transfer curve.
fn tone(rgb: [u16; 3]) -> [u8; 4] {
    fn half(h: u16) -> f32 {
        if h & 0x8000 != 0 {
            return 0.;
        }
        let exp = h >> 10;
        let frac = (h & 1023) as u32;
        match exp {
            0 => frac as f32 / 16777216.,
            31 => 0.,
            _ => f32::from_bits(((exp as u32 + 112) << 23) | (frac << 13)),
        }
    }
    let [r, g, b] = rgb.map(half);
    let l = r * 0.2126 + g * 0.7152 + b * 0.0722;
    let k = if l < 0.7 {
        1.
    } else {
        (1. - 0.09 / (l - 0.4)) / l
    };
    let gamma = |x: f32| {
        let v = (x * k).clamp(0., 1.);
        ((if v < 0.0031308 {
            12.92 * v
        } else {
            1.055 * v.powf(1. / 2.4) - 0.055
        }) * 255.
            + 0.5) as u8
    };
    [gamma(b), gamma(g), gamma(r), 255]
}
struct Output {
    hdr: bool,
    dup: IDXGIOutputDuplication,
    ctx: ID3D11DeviceContext,
    stage: ID3D11Texture2D,
    b: Box2,
    first: bool,
}
impl Output {
    unsafe fn open(a: &IDXGIAdapter1, o: &IDXGIOutput) -> Result<Self> {
        let r = o.GetDesc()?.DesktopCoordinates;
        let b = Box2(r.left, r.top, r.right - r.left, r.bottom - r.top);
        let mut dev = None;
        let mut ctx = None;
        D3D11CreateDevice(
            a,
            D3D_DRIVER_TYPE_UNKNOWN,
            Default::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut dev),
            None,
            Some(&mut ctx),
        )?;
        let dev = dev.unwrap();
        let advanced = o
            .cast::<IDXGIOutput6>()
            .ok()
            .and_then(|o| o.GetDesc1().ok())
            .is_some_and(|desc| desc.ColorSpace == DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020);
        let dup = if advanced {
            o.cast::<IDXGIOutput5>()?.DuplicateOutput1(
                &dev,
                0,
                &[DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_FORMAT_B8G8R8A8_UNORM],
            )?
        } else {
            o.cast::<IDXGIOutput1>()?.DuplicateOutput(&dev)?
        };
        let hdr = dup.GetDesc().ModeDesc.Format == DXGI_FORMAT_R16G16B16A16_FLOAT;
        let desc = dup.GetDesc();
        if desc.Rotation.0 > 1 {
            return Err(windows::core::Error::from_hresult(windows::core::HRESULT(
                -1,
            )));
        }
        let mut stage = None;
        dev.CreateTexture2D(
            &D3D11_TEXTURE2D_DESC {
                Width: b.2 as _,
                Height: b.3 as _,
                MipLevels: 1,
                ArraySize: 1,
                Format: dup.GetDesc().ModeDesc.Format,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                Usage: D3D11_USAGE_STAGING,
                CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as _,
                ..Default::default()
            },
            None,
            Some(&mut stage),
        )?;
        Ok(Self {
            hdr,
            dup,
            ctx: ctx.unwrap(),
            stage: stage.unwrap(),
            b,
            first: true,
        })
    }
    unsafe fn read(&mut self, region: Box2, dst: &mut [u8]) -> Result<bool> {
        let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
        let mut res = None;
        let acquired =
            self.dup
                .AcquireNextFrame(if self.first { 100 } else { 0 }, &mut info, &mut res);
        if let Err(e) = acquired {
            if !self.first && e.code() == DXGI_ERROR_WAIT_TIMEOUT {
                return Ok(false);
            }
            return Err(e);
        }
        let tex = res.and_then(|r| r.cast::<ID3D11Texture2D>().ok());
        if let Some(t) = tex {
            self.ctx.CopyResource(&self.stage, &t);
        } else {
            self.dup.ReleaseFrame()?;
            return Err(windows::core::Error::from_hresult(windows::core::HRESULT(
                -1,
            )));
        }
        self.dup.ReleaseFrame()?;
        let mut map = D3D11_MAPPED_SUBRESOURCE::default();
        self.ctx
            .Map(&self.stage, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
        let r = self.b.clip(region);
        for y in r.1..r.end().1 {
            let off = (((y - region.1) * region.2 + r.0 - region.0) * 4) as usize;
            let src = map.pData.cast::<u8>().add(
                ((y - self.b.1) * map.RowPitch as i32
                    + (r.0 - self.b.0) * if self.hdr { 8 } else { 4 }) as usize,
            );
            if self.hdr {
                let row = std::slice::from_raw_parts(src.cast::<u16>(), r.2 as usize * 4);
                for (pixel, rgba) in dst[off..].chunks_exact_mut(4).zip(row.chunks_exact(4)) {
                    pixel.copy_from_slice(&tone([rgba[0], rgba[1], rgba[2]]));
                }
                continue;
            }
            std::ptr::copy_nonoverlapping(src, dst.as_mut_ptr().add(off), r.2 as usize * 4);
        }
        self.ctx.Unmap(&self.stage, 0);
        self.first = false;
        Ok(true)
    }
}
pub struct Grab {
    outputs: Vec<Output>,
    pub area: Box2,
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    cache: Vec<u8>,
}
impl Drop for Grab {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}
impl Grab {
    pub fn new(area: Box2, dx: bool) -> anyhow::Result<Self> {
        unsafe {
            let mut outputs = vec![];
            if dx {
                if let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() {
                    let mut ai = 0;
                    let mut ok = true;
                    while let Ok(a) = factory.EnumAdapters1(ai) {
                        ai += 1;
                        let mut oi = 0;
                        while let Ok(o) = a.EnumOutputs(oi) {
                            oi += 1;
                            if let Ok(desc) = o.GetDesc() {
                                if !desc.AttachedToDesktop.as_bool() {
                                    continue;
                                }
                                let r = desc.DesktopCoordinates;
                                let b = area.clip(Box2(
                                    r.left,
                                    r.top,
                                    r.right - r.left,
                                    r.bottom - r.top,
                                ));
                                if b.2 * b.3 == 0 {
                                    continue;
                                }
                                match Output::open(&a, &o) {
                                    Ok(v) => outputs.push(v),
                                    Err(_) => ok = false,
                                }
                            }
                        }
                    }
                    if !ok {
                        outputs.clear();
                    }
                }
            }
            let dc = CreateCompatibleDC(null_mut());
            let mut bits = null_mut();
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: 40,
                    biWidth: area.2,
                    biHeight: -area.3,
                    biPlanes: 1,
                    biBitCount: 32,
                    ..Default::default()
                },
                ..Default::default()
            };
            let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bmp.is_null() {
                DeleteDC(dc);
                anyhow::bail!("Cannot allocate capture surface");
            }
            let old = SelectObject(dc, bmp);
            let cache = if outputs.is_empty() {
                vec![]
            } else {
                vec![0; (area.2 * area.3 * 4) as usize]
            };
            Ok(Self {
                outputs,
                dc,
                area,
                bmp,
                old,
                bits: bits.cast(),
                cache,
            })
        }
    }
    #[cfg(test)]
    pub fn backend(&self) -> &str {
        if self.outputs.is_empty() {
            "GDI"
        } else {
            "DXGI"
        }
    }
    pub fn frame(&mut self, cursor: bool, click: bool) -> anyhow::Result<&mut [u8]> {
        unsafe {
            let r = self.area;
            let data = std::slice::from_raw_parts_mut(self.bits, (r.2 * r.3 * 4) as usize);
            for o in &mut self.outputs {
                if o.read(r, &mut self.cache).is_err() {
                    self.outputs.clear();
                    break;
                }
            }
            if self.outputs.is_empty() {
                let screen = GetDC(null_mut());
                let ok = BitBlt(
                    self.dc,
                    0,
                    0,
                    r.2,
                    r.3,
                    screen,
                    r.0,
                    r.1,
                    SRCCOPY | CAPTUREBLT,
                );
                ReleaseDC(null_mut(), screen);
                anyhow::ensure!(ok != 0, "Desktop capture failed");
                GdiFlush();
            } else {
                data.copy_from_slice(&self.cache);
            }
            if cursor || click {
                let mut ci = CURSORINFO {
                    cbSize: std::mem::size_of::<CURSORINFO>() as _,
                    ..Default::default()
                };
                GetCursorInfo(&mut ci);
                let x = ci.ptScreenPos.x - r.0;
                let y = ci.ptScreenPos.y - r.1;
                if click && (GetAsyncKeyState(1) < 0 || GetAsyncKeyState(2) < 0) {
                    let pen = CreatePen(PS_SOLID, 3, 0xffffff);
                    let old = SelectObject(self.dc, pen);
                    let brush = SelectObject(self.dc, GetStockObject(NULL_BRUSH));
                    Ellipse(self.dc, x - 16, y - 16, x + 16, y + 16);
                    SelectObject(self.dc, brush);
                    SelectObject(self.dc, old);
                    DeleteObject(pen);
                }
                if cursor && ci.flags == CURSOR_SHOWING {
                    let mut ii = ICONINFO::default();
                    if GetIconInfo(ci.hCursor, &mut ii) != 0 {
                        DrawIconEx(
                            self.dc,
                            x - ii.xHotspot as i32,
                            y - ii.yHotspot as i32,
                            ci.hCursor,
                            0,
                            0,
                            0,
                            null_mut(),
                            DI_NORMAL,
                        );
                        DeleteObject(ii.hbmColor);
                        DeleteObject(ii.hbmMask);
                    }
                }
                GdiFlush();
            }
            for px in data.chunks_exact_mut(4) {
                px[3] = 255;
            }
            Ok(data)
        }
    }
}
pub fn freeze(dx: bool, cursor: bool) -> anyhow::Result<tiny_skia::Pixmap> {
    let d = desktop();
    let mut g = Grab::new(d, dx)?;
    let mut p = tiny_skia::Pixmap::new(d.2 as _, d.3 as _).unwrap();
    p.data_mut().copy_from_slice(g.frame(cursor, false)?);
    for a in p.data_mut().chunks_exact_mut(4) {
        a.swap(0, 2);
    }
    Ok(p)
}
