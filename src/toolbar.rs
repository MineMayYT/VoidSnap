use crate::{draw::Canvas, model::*};
pub const SHAPES: &str =
    "camera video | rectangle circle heart lasso window full | timer settings close";
pub const EDIT:&str="pointer pen highlighter line arrow rect oval text pixelate eraser | undo redo | copy save close";
pub const EXTRA:&str="pencil rounded circle number blur redact eyedropper crop rotate_cw resize delete | clear save_as settings";
pub const SUB: &str = "square ellipse polygon rounded | add_selection subtract_selection | confirm";
pub const MOVIE: &str =
    "pointer rectangle circle heart lasso window full | timer settings record close";
pub fn icon(id: &str) -> &str {
    match id {
        "rectangle" => "selection_rectangle",
        "square" => "selection_square",
        "ellipse" => "selection_ellipse",
        "lasso" => "selection_lasso",
        "polygon" => "selection_polygon",
        "heart" => "selection_heart",
        "window" => "selection_window",
        "full" => "fullscreen",
        "rect" => "rectangle",
        "oval" => "circle",
        "rounded" => "selection_rounded",
        "clear" => "restart",
        "swatch" => "palette",
        _ => id,
    }
}
pub fn hint(id: &str) -> String {
    let s = match id {
        "camera" => "Screenshot   S",
        "video" => "Video   V",
        "rectangle" => "Rectangle   R",
        "circle" => "Circle   C",
        "heart" => "Heart   H",
        "lasso" => "Freehand   L",
        "full" => "Full desktop   F",
        "window" => "Window   W",
        "timer" => "Delay / countdown",
        "close" => "Cancel   Esc",
        "pointer" => "Move   M",
        "pen" => "Pen   P",
        "line" => "Line",
        "highlighter" => "Highlighter",
        "arrow" => "Arrow   A",
        "rect" => "Rectangle",
        "oval" => "Ellipse",
        "text" => "Text   T",
        "undo" => "Undo   Ctrl+Z",
        "redo" => "Redo   Ctrl+Y",
        "copy" => "Copy   Ctrl+C",
        "save" => "Save   Ctrl+S",
        "save_as" => "Save as   Ctrl+Shift+S",
        "clear" => "Clear annotations",
        "delete" => "Delete object",
        "record" => "Start recording   Enter",
        "more" => "More tools",
        "add_selection" => "Add selection",
        "subtract_selection" => "Subtract selection",
        "confirm" => "Edit selection",
        "rotate_cw" => "Rotate export 90°",
        "resize" => "Export scale",
        "blur" => "Blur",
        "redact" => "Solid redaction",
        "pixelate" => "Pixelate",
        "eyedropper" => "Pick from screen",
        "swatch" | "ink" => "Color wheel",
        "minus" => "Thinner",
        "plus" => "Thicker",
        "opacity" => "Opacity",
        "crop" => "Crop",
        "number" => "Numbered marker",
        "polygon" => "Polygon   G",
        "square" => "Square   Q",
        "rounded" => "Rounded rectangle",
        "ellipse" => "Ellipse   E",
        "settings" => "Settings",
        "pencil" => "Pencil",
        "eraser" => "Erase object",
        "selection_rectangle" => "Selection tools",
        "play" => "Export",
        "left" => "Back",
        _ => id,
    };
    s.to_owned()
}
#[derive(Clone, Copy)]
pub struct Button {
    pub b: Box2,
    pub id: &'static str,
}
pub fn width(spec: &str, step: i32) -> i32 {
    spec.split_whitespace()
        .map(|id| if id == "|" { step / 3 } else { step })
        .sum::<i32>()
        + 14
}
pub fn row(
    c: &mut Canvas,
    items: &mut Vec<Button>,
    spec: &'static str,
    at: Pt,
    step: i32,
    active: &[&str],
    hover: &str,
    press: &str,
    alpha: f32,
) -> Box2 {
    let mut x = at.0 + 7;
    let y = at.1;
    let h = step + 12;
    let panel = Box2(at.0, y, width(spec, step), h);
    c.panel(panel, 11);
    for id in spec.split_whitespace() {
        if id == "|" {
            c.line(
                (x + step / 6, y + 12),
                (x + step / 6, y + h - 12),
                0x383838,
                1.,
            );
            x += step / 3;
            continue;
        }
        let b = Box2(x, y + 6, step, step);
        let selected = active.contains(&id);
        let pressed = press == id;
        if selected || pressed || hover == id {
            c.fill(
                b.pad(if pressed { -5 } else { -2 }),
                8,
                if selected {
                    0xffffff
                } else if pressed {
                    0x404040
                } else {
                    0x232323
                },
                if selected || pressed { 1. } else { alpha },
            );
        }
        let n = if pressed { step / 2 - 2 } else { step / 2 };
        c.icon(
            if id == "circle" && spec != EXTRA {
                "selection_circle"
            } else {
                icon(id)
            },
            Box2(x + (step - n) / 2, y + (h - n) / 2, n, n),
            selected,
        );
        items.push(Button { b, id });
        x += step;
    }
    panel
}
pub fn fit(mut r: Box2, b: Box2) -> Box2 {
    r.0 = r.0.max(b.0 + 6).min((b.end().0 - r.2 - 6).max(b.0));
    r.1 = r.1.max(b.1 + 6).min((b.end().1 - r.3 - 6).max(b.1));
    r
}
pub fn badge(c: &mut Canvas, msg: &str, pos: Pt, mon: Box2) {
    let n = (msg.chars().count() as i32 * 8 + 23).min(mon.2 - 12);
    let b = fit(Box2(pos.0 - n / 2, pos.1, n, 31), mon);
    c.panel(b, 9);
    c.text(msg, b, 14, 0xffffff, true);
}
