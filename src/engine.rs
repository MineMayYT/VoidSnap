#![windows_subsystem = "windows"]
mod audio;
mod capture;
mod common;
mod draw;
mod export;
mod host;
mod model;
mod paint;
mod picker;
mod settings;
mod video;
use anyhow::{Context, Result};
use common::*;
use model::*;
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let mode = args.get(1).map(|s| s.as_str()).unwrap_or("select");
    let target = args
        .get(2)
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(0);
    if let Err(e) = go(mode, target) {
        notice(&format!("{e:#}"));
    }
}
fn go(mode: &str, target: usize) -> Result<()> {
    let c = Config::load();
    let d = capture::desktop();
    let full = Box2(0, 0, d.2, d.3);
    match mode {
        "settings" => settings::open(),
        "record" => video::show(
            c,
            Scene {
                shapes: vec![Item {
                    kind: "full",
                    b: full,
                    ..Default::default()
                }],
                ..Default::default()
            },
            0,
        ),
        _ => {
            let delay = c.n("Delay (s)");
            if delay > 0 {
                for _ in 0..delay * 20 {
                    if unsafe { GetAsyncKeyState(27) } < 0 {
                        return Ok(());
                    }
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
            }
            let dx = c.on("Desktop duplication");
            let cursor = c.on("Include cursor");
            let frame = std::thread::spawn(move || capture::freeze(dx, cursor));
            let quick = match mode {
                "active" => {
                    Some(capture::bounds(target as HWND).context("Active window is unavailable")?)
                }
                "full" => Some(full),
                _ => None,
            };
            overlay::open(c, frame, quick)
        }
    }
}
mod overlay;
mod toolbar;

#[cfg(test)]
mod tests;
