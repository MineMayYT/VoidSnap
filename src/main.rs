#![windows_subsystem = "windows"]
mod common;
use common::*;
use windows_sys::Win32::UI::Shell::*;
const ICON: u32 = WM_APP + 1;
unsafe fn tray(h: HWND, op: u32, tip: &str) {
    let mut d = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as _,
        hWnd: h,
        uID: 1,
        uFlags: NIF_ICON | NIF_TIP | NIF_MESSAGE,
        uCallbackMessage: ICON,
        hIcon: LoadIconW(GetModuleHandleW(null()), 1 as _),
        ..Default::default()
    };
    for (dest, c) in d.szTip.iter_mut().zip(tip.encode_utf16()) {
        *dest = c;
    }
    Shell_NotifyIconW(op, &d);
}
// Explorer can reserve Win+Shift+S even when ScreenSketch is uninstalled.
// Only consume this exact shortcut. No keyboard events are stored or forwarded to disk.
thread_local! {
    static OWNER: std::cell::Cell<HWND> = const { std::cell::Cell::new(null_mut()) };
    static HOOK: std::cell::Cell<HHOOK> = const { std::cell::Cell::new(null_mut()) };
    static HELD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
unsafe extern "system" fn shortcut(code: i32, w: usize, l: isize) -> isize {
    if code == 0 && (*(l as *const KBDLLHOOKSTRUCT)).vkCode == 0x53 {
        let pressed = |vk: u16| GetAsyncKeyState(vk as i32) < 0;
        match w as u32 {
            WM_KEYDOWN | WM_SYSKEYDOWN
                if (pressed(VK_LWIN) || pressed(VK_RWIN))
                    && pressed(VK_SHIFT)
                    && !pressed(VK_CONTROL)
                    && !pressed(VK_MENU) =>
            {
                if !HELD.with(|k| k.replace(true)) {
                    PostMessageW(OWNER.with(|h| h.get()), WM_COMMAND, 1, 0);
                }
                return 1;
            }
            WM_KEYUP | WM_SYSKEYUP if HELD.with(|k| k.replace(false)) => return 1,
            _ => {}
        }
    }
    CallNextHookEx(null_mut(), code, w, l)
}
unsafe fn unbind_clip(h: HWND) {
    UnregisterHotKey(h, 7);
    let hook = HOOK.with(|v| v.replace(null_mut()));
    if !hook.is_null() {
        UnhookWindowsHookEx(hook);
    }
    HELD.with(|k| k.set(false));
}

unsafe fn bind(h: HWND, c: &Config) {
    for i in 1..=4 {
        UnregisterHotKey(h, i);
    }
    let mut tip = "VoidSnap".to_string();
    for (i, key) in HOT.iter().enumerate() {
        if let Some((m, v)) = hot(c.s(key)) {
            if RegisterHotKey(h, i as i32 + 1, m | MOD_NOREPEAT, v) == 0 {
                tip += &format!("  •  {} busy", c.s(key));
            }
        }
    }
    unbind_clip(h);
    let combo = (MOD_WIN | MOD_SHIFT, 0x53);
    if !HOT.iter().any(|key| hot(c.s(key)) == Some(combo))
        && RegisterHotKey(h, 7, combo.0 | MOD_NOREPEAT, combo.1) == 0
    {
        OWNER.with(|v| v.set(h));
        let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(shortcut), GetModuleHandleW(null()), 0);
        if hook.is_null() {
            tip += "  •  Win+Shift+S busy";
        } else {
            HOOK.with(|v| v.set(hook));
        }
    }
    tray(h, NIM_MODIFY, &tip);
}
unsafe extern "system" fn proc(h: HWND, m: u32, w: usize, l: isize) -> isize {
    match m {
        WM_HOTKEY | WM_COMMAND => match w {
            1 | 7 => launch("select"),
            2 => launch("full"),
            3 => launch("active"),
            4 => launch("record"),
            5 => launch("settings"),
            6 => {
                DestroyWindow(h);
            }
            _ => {}
        },
        RELOAD => {
            let c = Config::load();
            if !c.on("Stay in tray") {
                DestroyWindow(h);
            } else {
                bind(h, &c);
            }
        }
        ICON if l as u32 == WM_LBUTTONUP => launch("select"),
        ICON if l as u32 == WM_RBUTTONUP => {
            let menu = CreatePopupMenu();
            let c = Config::load();
            for (i, label) in [
                "Select area",
                "Entire desktop",
                "Active window",
                if find(CTRL).is_null() {
                    "Record desktop"
                } else {
                    "Stop recording"
                },
                "Settings",
                "Exit VoidSnap",
            ]
            .iter()
            .enumerate()
            {
                if i == 4 {
                    AppendMenuW(menu, MF_SEPARATOR, 0, null());
                }
                let mut s = label.to_string();
                if i < 4 {
                    s.push('\t');
                    s += c.s(HOT[i]);
                }
                AppendMenuW(menu, MF_STRING, i + 1, wide(&s).as_ptr());
            }
            let mut p = POINT::default();
            GetCursorPos(&mut p);
            SetForegroundWindow(h);
            TrackPopupMenu(menu, TPM_RIGHTBUTTON, p.x, p.y, 0, h, null());
            DestroyMenu(menu);
        }
        WM_DESTROY => {
            unbind_clip(h);
            tray(h, NIM_DELETE, "");
            PostQuitMessage(0);
        }
        _ if m >= 0xc000 && m == RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) => {
            tray(h, NIM_ADD, "VoidSnap")
        }
        _ => return DefWindowProcW(h, m, w, l),
    }
    0
}
fn main() {
    unsafe {
        let action = std::env::args().nth(1).unwrap_or_else(|| "select".into());
        let old = find(TRAY);
        if !old.is_null() {
            if action != "tray" {
                PostMessageW(
                    old,
                    WM_COMMAND,
                    match action.as_str() {
                        "full" => 2,
                        "active" => 3,
                        "record" => 4,
                        "settings" => 5,
                        _ => 1,
                    },
                    0,
                );
            }
            return;
        }
        let c = Config::load();
        if c.on("Stay in tray") {
            let h = window(TRAY, Some(proc), WS_POPUP, WS_EX_TOOLWINDOW, 0, 0, 0, 0);
            if h.is_null() {
                notice("Could not start the resident process.");
                return;
            }
            tray(h, NIM_ADD, "VoidSnap");
            bind(h, &c);
        }
        if action != "tray" {
            launch(&action);
        }
        if c.on("Stay in tray") {
            drop(c);
            dispatch();
        }
    }
}
