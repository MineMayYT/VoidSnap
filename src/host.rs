use crate::{common::*, draw::Canvas, model::*};
pub trait View {
    fn paint(&mut self, c: &mut Canvas);
    fn event(&mut self, h: HWND, msg: u32, w: usize, l: isize) -> bool;
    fn done(&self) -> bool;
}
pub fn invalidate(h: HWND, b: Box2) {
    unsafe {
        InvalidateRect(
            h,
            &RECT {
                left: b.0,
                top: b.1,
                right: b.end().0,
                bottom: b.end().1,
            },
            0,
        );
    }
}
pub fn refresh(h: HWND) {
    unsafe {
        InvalidateRect(h, null(), 0);
    }
}
pub fn xy(l: isize) -> Pt {
    (l as i16 as i32, (l >> 16) as i16 as i32)
}
pub unsafe extern "system" fn proc(h: HWND, m: u32, w: usize, l: isize) -> isize {
    match m {
        WM_ERASEBKGND => 1,
        WM_CLOSE => {
            PostMessageW(h, WM_APP + 10, 0, 0);
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        WM_NCHITTEST => HTCLIENT as _,
        _ => DefWindowProcW(h, m, w, l),
    }
}
pub fn run(h: HWND, mut canvas: Canvas, view: &mut impl View) -> anyhow::Result<()> {
    unsafe {
        ShowWindow(h, SW_SHOW);
        SetForegroundWindow(h);
        SetFocus(h);
        refresh(h);
        let mut m = MSG::default();
        let mut err = None;
        while !view.done() && GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            if m.hwnd == h && m.message == WM_PAINT {
                let mut ps = PAINTSTRUCT::default();
                BeginPaint(h, &mut ps);
                let r = ps.rcPaint;
                canvas.start(Box2(r.left, r.top, r.right - r.left, r.bottom - r.top));
                view.paint(&mut canvas);
                let res = canvas.finish();
                EndPaint(h, &ps);
                if let Err(e) = res {
                    err = Some(e);
                    break;
                }
                continue;
            }
            if m.hwnd == h && view.event(h, m.message, m.wParam, m.lParam) {
                continue;
            }
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        drop(canvas);
        DestroyWindow(h);
        if let Some(e) = err {
            return Err(e.into());
        }
        Ok(())
    }
}
pub fn rounded(h: HWND, w: i32, height: i32) {
    unsafe {
        SetWindowRgn(h, CreateRoundRectRgn(0, 0, w + 1, height + 1, 22, 22), 1);
    }
}
pub fn drag_window(h: HWND) {
    unsafe {
        ReleaseCapture();
        SendMessageW(h, WM_NCLBUTTONDOWN, HTCAPTION as _, 0);
    }
}
pub fn center(w: i32, h: i32) -> Pt {
    unsafe {
        let mut p = POINT::default();
        GetCursorPos(&mut p);
        let d = crate::capture::desktop();
        let b = crate::capture::monitor((p.x - d.0, p.y - d.1));
        let (x, y) = b.mid();
        (x + d.0 - w / 2, y + d.1 - h / 2)
    }
}
