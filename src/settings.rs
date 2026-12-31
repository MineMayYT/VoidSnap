use crate::picker::{Picker, Response};
use crate::{common::*, draw::Canvas, host::*, model::*};
use windows_sys::Win32::System::Registry::*;
const W: i32 = 704;
const H: i32 = 590;
pub fn open() -> anyhow::Result<()> {
    unsafe {
        let (x, y) = center(W, H);
        let h = window(
            PREFS,
            Some(proc),
            WS_POPUP | WS_SYSMENU,
            WS_EX_APPWINDOW | WS_EX_TOPMOST,
            x,
            y,
            W,
            H,
        );
        rounded(h, W, H);
        run(
            h,
            Canvas::new(h, W, H)?,
            &mut Settings {
                c: Config::load(),
                tab: 0,
                picker: None,
                edit: None,
                value: String::new(),
                fresh: false,
                hover: (0, 0),
                quit: false,
                msg: String::new(),
            },
        )
    }
}
struct Settings {
    c: Config,
    tab: usize,
    picker: Option<(&'static str, Picker)>,
    edit: Option<usize>,
    value: String,
    fresh: bool,
    hover: Pt,
    quit: bool,
    msg: String,
}
const NAV: [&str; 9] = [
    "settings",
    "camera",
    "video",
    "compress_image",
    "pen",
    "eye",
    "keyboard",
    "folder_open",
    "cpu",
];
fn startup(on: bool) -> anyhow::Result<()> {
    unsafe {
        let mut key = null_mut();
        let path = wide(r"Software\Microsoft\Windows\CurrentVersion\Run");
        let result = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            path.as_ptr(),
            0,
            null(),
            0,
            KEY_SET_VALUE,
            null(),
            &mut key,
            null_mut(),
        );
        anyhow::ensure!(
            result == 0,
            "Cannot open the Windows startup list ({result})"
        );
        let name = wide("VoidSnap");
        let v = wide(&format!(
            "\"{}\" tray",
            home().join("VoidSnap.exe").display()
        ));
        let code = if on {
            RegSetValueExW(
                key,
                name.as_ptr(),
                0,
                REG_SZ,
                v.as_ptr().cast(),
                (v.len() * 2) as _,
            )
        } else {
            RegDeleteValueW(key, name.as_ptr())
        };
        RegCloseKey(key);
        anyhow::ensure!(
            code == 0 || (!on && code == 2),
            "Cannot change startup ({code})"
        );
        Ok(())
    }
}
impl Settings {
    fn commit(&mut self) -> bool {
        if let Some(i) = self.edit {
            let (k, _, rule) = FIELDS[self.tab][i];
            if !valid(&self.value, rule) {
                self.msg = format!("Check {k}  ·  expected {rule}");
                return false;
            }
            self.c.put(k, &self.value);
            self.edit = None;
            self.msg.clear();
        }
        true
    }
    fn apply(&mut self, h: HWND) -> anyhow::Result<()> {
        let old = Config::load();
        for (i, (key, _, _)) in FIELDS[6].iter().enumerate() {
            let pair = hot(self.c.s(key)).unwrap();
            anyhow::ensure!(
                !FIELDS[6][..i]
                    .iter()
                    .any(|(s, _, _)| hot(self.c.s(s)) == Some(pair)),
                "Duplicate shortcut for {key}"
            );
            if i < 4
                && unsafe {
                    find(TRAY).is_null() || !HOT.iter().any(|k| hot(old.s(k)) == Some(pair))
                }
            {
                unsafe {
                    anyhow::ensure!(
                        RegisterHotKey(h, 30, pair.0, pair.1) != 0,
                        "{} is already in use",
                        self.c.s(key)
                    );
                    UnregisterHotKey(h, 30);
                }
            }
        }
        anyhow::ensure!(
            self.c.s("Container") != "WebM" || self.c.s("Codec") == "AV1",
            "WebM requires AV1"
        );
        anyhow::ensure!(
            self.c.on("Stay in tray") || !self.c.on("Start with Windows"),
            "Enable tray mode for automatic startup"
        );
        if old.on("Start with Windows") != self.c.on("Start with Windows") {
            startup(self.c.on("Start with Windows"))?;
        }
        self.c.save()?;
        if self.c.on("Stay in tray") && unsafe { find(TRAY).is_null() } {
            std::process::Command::new(home().join("VoidSnap.exe"))
                .arg("tray")
                .spawn()?;
        }
        self.quit = true;
        Ok(())
    }
    fn click(&mut self, h: HWND, p: Pt, rev: bool) {
        if p.0 > 650 && p.1 < 52 {
            self.quit = true;
            return;
        }
        if !self.commit() {
            return;
        }
        self.msg.clear();
        if p.1 < 52 {
            drag_window(h);
            return;
        }
        if Box2(565, 540, 119, 35).has(p) {
            if let Err(e) = self.apply(h) {
                self.msg = e.to_string();
            }
            return;
        }
        if p.0 < 188 && p.1 >= 76 {
            let t = ((p.1 - 76) / 45) as usize;
            if t < 9 {
                self.tab = t;
            }
            return;
        }
        if p.1 < 76 || p.0 < 190 {
            return;
        }
        let i = ((p.1 - 76) / 38) as usize;
        if let Some(&(k, _, rule)) = FIELDS[self.tab].get(i) {
            if rule == "hex" && p.0 >= 604 && p.0 < 682 {
                let anchor = Box2(604, 76 + i as i32 * 38, 78, 34);
                self.picker = Some((k, Picker::new(anchor, Box2(0, 0, W, H), self.c.rgb(k))));
                return;
            }
            let s = self.c.s(k);
            if rule.contains('|') {
                let opts: Vec<_> = rule.split('|').collect();
                let n = opts.len();
                let j = opts.iter().position(|v| *v == s).unwrap_or(0);
                self.c.put(k, opts[(j + if rev { n - 1 } else { 1 }) % n]);
            } else {
                self.edit = Some(i);
                self.value = s.to_string();
                self.fresh = true;
                self.msg = match rule {
                    "key" => "Press a shortcut".into(),
                    "hex" => "Six hexadecimal digits".into(),
                    "path" => "Absolute path  ·  Ctrl+V to paste".into(),
                    "text" => "{date}   {time}   {ms}".into(),
                    _ => format!("Allowed range    {rule}"),
                };
            }
        }
    }
}
impl View for Settings {
    fn done(&self) -> bool {
        self.quit
    }
    fn paint(&mut self, c: &mut Canvas) {
        c.fill(Box2(0, 0, 188, H), 0, 0x090909, 1.);
        c.edge(Box2(0, 0, W, H), 12, 0x292929, 2.);
        c.icon("voidsnap", Box2(21, 22, 26, 26), false);
        c.text("VoidSnap", Box2(57, 17, 125, 34), 21, 0xffffff, false);
        c.icon("close", Box2(661, 22, 20, 20), false);
        for (i, name) in CATS.iter().enumerate() {
            let b = Box2(12, 76 + i as i32 * 45, 164, 39);
            let on = i == self.tab;
            if on || b.has(self.hover) {
                c.fill(b, 8, if on { 0xffffff } else { 0x202020 }, 1.);
            }
            c.icon(NAV[i], Box2(24, b.1 + 10, 19, 19), on);
            c.text(
                name,
                Box2(55, b.1, 120, 39),
                14,
                if on { 0 } else { 0xd0d0d0 },
                false,
            );
        }
        c.text(CATS[self.tab], Box2(213, 14, 380, 40), 22, 0xffffff, false);
        for (i, (key, _, rule)) in FIELDS[self.tab].iter().enumerate() {
            let b = Box2(208, 76 + i as i32 * 38, 474, 34);
            let edit = self.edit == Some(i);
            let preview = self
                .picker
                .as_ref()
                .filter(|(k, _)| k == key)
                .map(|(_, picker)| format!("{:06X}", picker.rgb()));
            let s =
                preview
                    .as_deref()
                    .unwrap_or_else(|| if edit { &self.value } else { self.c.s(key) });
            c.fill(
                b,
                6,
                if b.has(self.hover) {
                    0x202020
                } else {
                    0x101010
                },
                1.,
            );
            c.text(key, Box2(220, b.1, 193, 34), 14, 0xeeeeee, false);
            if edit {
                c.edge(Box2(408, b.1 + 1, 272, 32), 6, 0xffffff, 1.);
            }
            let text = if s.chars().count() > 32 {
                format!(
                    "…{}",
                    s.chars().skip(s.chars().count() - 31).collect::<String>()
                )
            } else {
                s.to_string()
            };
            c.text(
                &text,
                Box2(418, b.1, 242, 34),
                14,
                if edit { 0xffffff } else { 0xbcbcbc },
                false,
            );
            if *rule == "hex" {
                let rgb = u32::from_str_radix(s, 16).unwrap_or_else(|_| self.c.rgb(key));
                let chip = Box2(615, b.1 + 7, 28, 20);
                c.fill(chip, 6, rgb, 1.);
                c.edge(chip, 6, 0x646464, 1.);
                c.icon("palette", Box2(653, b.1 + 7, 20, 20), false);
            }
            if rule.contains('|') {
                c.icon("right", Box2(658, b.1 + 9, 15, 15), false);
            }
        }
        let hint = if !self.msg.is_empty() {
            &self.msg
        } else {
            match self.tab {
                2 => "Volumes at zero disable the input. WebM uses AV1.",
                3 => "Target 0 = unlimited. Click the color for the wheel.",
                4 => "Click the color for the wheel or edit the HEX value.",
                6 => "Click a row and press the new keys.",
                _ => "Click a value to edit. Right-click cycles backward.",
            }
        };
        c.text(hint, Box2(208, 540, 350, 35), 13, 0xaaaaaa, false);
        c.fill(Box2(565, 540, 119, 35), 8, 0xffffff, 1.);
        c.text("Apply", Box2(565, 540, 119, 35), 14, 0, true);
        if let Some((key, picker)) = &mut self.picker {
            picker.paint(
                c,
                if *key == "Ink RGB" {
                    "Ink color"
                } else {
                    "Background"
                },
            );
        }
    }
    fn event(&mut self, h: HWND, m: u32, w: usize, l: isize) -> bool {
        if let Some((key, picker)) = &mut self.picker {
            let response = picker.event(h, m, w, l);
            match response {
                Response::Pass => (),
                Response::Handled => return true,
                Response::Changed => {
                    refresh(h);
                    return true;
                }
                Response::Accept | Response::Outside | Response::Cancel => {
                    picker.release();
                    if !matches!(response, Response::Cancel) {
                        self.c.put(key, &format!("{:06X}", picker.rgb()));
                    }
                    self.picker = None;
                    refresh(h);
                    if !matches!(response, Response::Outside)
                        || m != WM_LBUTTONDOWN
                        || !Box2(565, 540, 119, 35).has(xy(l))
                    {
                        return true;
                    }
                }
            }
        }
        match m {
            WM_MOUSEMOVE => self.hover = xy(l),
            WM_LBUTTONDOWN | WM_RBUTTONDOWN => self.click(h, xy(l), m == WM_RBUTTONDOWN),
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                if let Some(i) = self.edit {
                    let key = FIELDS[self.tab][i].2 == "key";
                    if key && keyname(w as _).is_some() {
                        let m = mods();
                        self.value = String::new();
                        for (n, v) in [(2, "Ctrl+"), (4, "Shift+"), (1, "Alt+"), (8, "Win+")] {
                            if m & n != 0 {
                                self.value += v;
                            }
                        }
                        self.value += &keyname(w as _).unwrap();
                        self.commit();
                        refresh(h);
                        return true;
                    }
                    if w == 27 {
                        self.edit = None;
                        self.msg.clear();
                    } else if w == 13 {
                        self.commit();
                    } else if w == 86 && down(VK_CONTROL) && !key {
                        unsafe {
                            use windows_sys::Win32::System::{DataExchange::*, Memory::*};
                            if OpenClipboard(h) != 0 {
                                let buf = GetClipboardData(13);
                                if !buf.is_null() {
                                    let p = GlobalLock(buf);
                                    if !p.is_null() {
                                        let data = std::slice::from_raw_parts(
                                            p.cast::<u16>(),
                                            GlobalSize(buf) / 2,
                                        );
                                        self.value = String::from_utf16_lossy(
                                            data.split(|a| *a == 0).next().unwrap_or(&[]),
                                        )
                                        .lines()
                                        .next()
                                        .unwrap_or("")
                                        .into();
                                        self.fresh = false;
                                        GlobalUnlock(buf);
                                    }
                                }
                                CloseClipboard();
                            }
                        }
                    } else {
                        return false;
                    }
                } else if w == 27 {
                    self.quit = true;
                } else {
                    return false;
                }
            }
            WM_CHAR => {
                if let Some(i) = self.edit {
                    if FIELDS[self.tab][i].2 != "key" && (w == 8 || w >= 32) {
                        if self.fresh {
                            self.fresh = false;
                            self.value.clear();
                        }
                        if w == 8 {
                            self.value.pop();
                        } else if let Some(v) = char::from_u32(w as _) {
                            self.value.push(v);
                        }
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
