#![allow(dead_code, unused_imports)]
pub use std::ptr::{null, null_mut};
use std::{collections::BTreeMap, env, fs, path::PathBuf};
pub use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub fn home() -> PathBuf {
    env::current_exe().unwrap().parent().unwrap().into()
}
pub fn config_path(portable: bool) -> PathBuf {
    if portable {
        home()
    } else {
        PathBuf::from(env::var_os("LOCALAPPDATA").unwrap()).join("VoidSnap")
    }
    .join("VoidSnap.ini")
}
pub fn notice(s: &str) {
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(s).as_ptr(),
            wide("VoidSnap").as_ptr(),
            MB_OK | MB_TOPMOST,
        );
    }
}
pub const TRAY: &str = "VoidSnap.Resident";
pub const CTRL: &str = "VoidSnap.Recording";
pub const STAGE: &str = "VoidSnap.Selection";
pub const PREFS: &str = "VoidSnap.Settings";
pub const RELOAD: u32 = WM_APP + 2;
pub const HOT: [&str; 4] = [
    "Selection",
    "Entire desktop",
    "Active window",
    "Start / stop",
];
pub const CATS: [&str; 9] = [
    "General",
    "Capture",
    "Recording",
    "Compression",
    "Editor",
    "Appearance",
    "Hotkeys",
    "Storage",
    "Performance",
];
// An option list, an integer range, or a free text field.
pub const FIELDS: &[&[(&str, &str, &str)]] = &[
    &[
        ("Start with Windows", "Off", "Off|On"),
        ("Stay in tray", "On", "On|Off"),
        ("Portable mode", "Off", "Off|On"),
        ("Capture sound", "Off", "Off|On"),
    ],
    &[
        ("Copy automatically", "On", "On|Off"),
        ("Save automatically", "On", "On|Off"),
        ("Include cursor", "Off", "Off|On"),
        ("Delay (s)", "0", "0..60"),
        ("Magnifier", "On", "On|Off"),
        ("Image format", "PNG", "PNG|JPEG|WebP|AVIF"),
    ],
    &[
        ("Container", "MP4", "MP4|MKV|WebM"),
        ("Codec", "H.264", "H.264|HEVC|AV1"),
        ("Frames / second", "30", "1..240"),
        ("Countdown (s)", "3", "0..30"),
        ("System volume %", "0", "0..200"),
        ("Mic volume %", "0", "0..200"),
        ("Show clicks", "Off", "Off|On"),
        ("Video kbps", "8000", "100..300000"),
        ("Audio kbps", "128", "96|128|160|192"),
        ("Video scale %", "100", "10..100"),
        ("Rate control", "Bitrate", "Bitrate|Quality|Two pass"),
        ("Static frames", "Keep", "Keep|Skip"),
    ],
    &[
        (
            "Preset",
            "Balanced",
            "Lossless|High Quality|Balanced|Small|Extreme|Custom",
        ),
        ("Custom quality", "85", "1..100"),
        ("Target KiB", "0", "0..99999999"),
        ("Image scale %", "100", "5..100"),
        ("Background RGB", "000000", "hex"),
        ("Preview on save", "Off", "Off|On"),
        ("Adaptive quality", "On", "On|Off"),
    ],
    &[
        ("Stroke (px)", "4", "1..80"),
        ("Opacity %", "100", "5..100"),
        ("Ink RGB", "FFFFFF", "hex"),
        ("Corner radius", "22", "0..1000"),
        ("Lasso smoothing", "2", "0..5"),
    ],
    &[
        ("Animations", "On", "On|Off"),
        ("Dimming %", "52", "10..90"),
        ("Border (px)", "2", "1..6"),
    ],
    &[
        (HOT[0], "PrintScreen", "key"),
        (HOT[1], "Ctrl+PrintScreen", "key"),
        (HOT[2], "Alt+PrintScreen", "key"),
        (HOT[3], "Ctrl+Shift+R", "key"),
        ("Cancel", "Esc", "key"),
    ],
    &[
        ("Save directory", "", "path"),
        ("Filename", "VoidSnap_{date}_{time}_{ms}", "text"),
    ],
    &[
        ("Hardware encoding", "On", "On|Off"),
        (
            "Preferred encoder",
            "Auto",
            "Auto|Media Foundation|NVENC|AMF|Quick Sync",
        ),
        ("Desktop duplication", "On", "On|Off"),
    ],
];
#[derive(Clone, Default)]
pub struct Config(pub BTreeMap<String, String>);
impl Config {
    pub fn load() -> Self {
        let portable = config_path(true).exists();
        let mut c = Self::default();
        for &(k, v, _) in FIELDS.iter().flat_map(|x| x.iter()) {
            c.put(k, v);
        }
        for line in fs::read_to_string(config_path(portable))
            .unwrap_or_default()
            .lines()
        {
            if let Some((k, v)) = line.split_once('=') {
                if let Some(&(_, _, rule)) = FIELDS.iter().flat_map(|x| x.iter()).find(|x| x.0 == k)
                {
                    if valid(v, rule) {
                        c.put(k, v);
                    }
                }
            }
        }
        c.put("Portable mode", if portable { "On" } else { "Off" });
        if c.s("Save directory").is_empty() {
            c.put(
                "Save directory",
                &PathBuf::from(env::var_os("USERPROFILE").unwrap())
                    .join("Pictures")
                    .join("VoidSnap")
                    .to_string_lossy(),
            );
        }
        c
    }
    pub fn s(&self, k: &str) -> &str {
        self.0.get(k).map(String::as_str).unwrap_or("")
    }
    pub fn on(&self, k: &str) -> bool {
        self.s(k) == "On"
    }
    pub fn n(&self, k: &str) -> i32 {
        self.s(k).parse().unwrap_or(0)
    }
    pub fn rgb(&self, k: &str) -> u32 {
        u32::from_str_radix(self.s(k), 16).unwrap_or(0)
    }
    pub fn put(&mut self, k: &str, v: &str) {
        self.0.insert(k.into(), v.into());
    }
    pub fn save(&self) -> std::io::Result<()> {
        let path = config_path(self.on("Portable mode"));
        fs::create_dir_all(path.parent().unwrap())?;
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(
            &tmp,
            self.0
                .iter()
                .map(|(k, v)| format!("{k}={v}\n"))
                .collect::<String>(),
        )?;
        fs::rename(tmp, &path)?;
        if !self.on("Portable mode") && config_path(true).exists() {
            fs::remove_file(config_path(true))?;
        }
        unsafe {
            let h = find(TRAY);
            if !h.is_null() {
                PostMessageW(h, RELOAD, 0, 0);
            }
        }
        Ok(())
    }
    pub fn filename(&self, ext: &str) -> PathBuf {
        let mut t = SYSTEMTIME::default();
        unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
        let name = self
            .s("Filename")
            .replace(
                "{date}",
                &format!("{:04}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay),
            )
            .replace(
                "{time}",
                &format!("{:02}-{:02}-{:02}", t.wHour, t.wMinute, t.wSecond),
            )
            .replace("{ms}", &format!("{:03}", t.wMilliseconds));
        let dir = PathBuf::from(self.s("Save directory"));
        let mut p = dir.join(format!("{name}.{ext}"));
        let mut i = 1;
        while p.exists() {
            p = dir.join(format!("{name}-{i}.{ext}"));
            i += 1;
        }
        p
    }
}
pub fn valid(v: &str, rule: &str) -> bool {
    if let Some((a, b)) = rule.split_once("..") {
        return v
            .parse::<i32>()
            .is_ok_and(|n| (a.parse().unwrap()..=b.parse().unwrap()).contains(&n));
    }
    match rule {
        "path" => std::path::Path::new(v).is_absolute(),
        "text" => {
            !v.trim().is_empty() && !v.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|'])
        }
        "hex" => v.len() == 6 && u32::from_str_radix(v, 16).is_ok(),
        "key" => hot(v).is_some(),
        _ => rule.split('|').any(|x| x == v),
    }
}
pub fn keyname(v: u32) -> Option<String> {
    Some(match v {
        27 => "Esc".into(),
        44 => "PrintScreen".into(),
        112..=135 => format!("F{}", v - 111),
        48..=57 | 65..=90 => (v as u8 as char).to_string(),
        _ => return None,
    })
}
pub fn hot(s: &str) -> Option<(u32, u32)> {
    let mut m = 0;
    for a in s.split('+') {
        match a {
            "Ctrl" => m |= 2,
            "Shift" => m |= 4,
            "Alt" => m |= 1,
            "Win" => m |= 8,
            _ => {
                return (1..=135)
                    .find(|&v| keyname(v).as_deref() == Some(a))
                    .map(|v| (m, v))
            }
        }
    }
    None
}
pub fn down(v: u16) -> bool {
    unsafe { GetKeyState(v as i32) < 0 }
}
pub fn mods() -> u32 {
    down(VK_MENU) as u32
        + 2 * down(VK_CONTROL) as u32
        + 4 * down(VK_SHIFT) as u32
        + 8 * (down(VK_LWIN) || down(VK_RWIN)) as u32
}
pub unsafe fn find(class: &str) -> HWND {
    FindWindowW(wide(class).as_ptr(), null())
}
pub unsafe fn window(
    class: &str,
    proc: WNDPROC,
    style: u32,
    ex: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> HWND {
    let name = wide(class);
    let inst = GetModuleHandleW(null());
    let wc = WNDCLASSW {
        lpfnWndProc: proc,
        lpszClassName: name.as_ptr(),
        hInstance: inst,
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        hIcon: LoadIconW(inst, 1 as _),
        ..Default::default()
    };
    RegisterClassW(&wc);
    CreateWindowExW(
        ex,
        name.as_ptr(),
        wide("VoidSnap").as_ptr(),
        style,
        x,
        y,
        w,
        h,
        null_mut(),
        null_mut(),
        inst,
        null(),
    )
}
pub unsafe fn dispatch() {
    let mut m = MSG::default();
    while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
        TranslateMessage(&m);
        DispatchMessageW(&m);
    }
}
pub fn launch(mode: &str) {
    unsafe {
        if mode == "record" {
            let rec = find(CTRL);
            if !rec.is_null() {
                PostMessageW(rec, WM_CLOSE, 0, 0);
                return;
            }
        }
        let old = find(if mode == "settings" { PREFS } else { STAGE });
        if !old.is_null() {
            SetForegroundWindow(old);
            return;
        }
        let target = GetForegroundWindow() as usize;
        match std::process::Command::new(home().join("VoidSnapEngine.exe"))
            .arg(mode)
            .arg(target.to_string())
            .spawn()
        {
            Ok(child) => {
                AllowSetForegroundWindow(child.id());
            }
            Err(e) => notice(&format!("Cannot launch VoidSnapEngine.exe\n{e}")),
        }
    }
}
