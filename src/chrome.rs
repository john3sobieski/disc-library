//! Custom window frame: the OS title bar is turned off, so this draws the title bar
//! (drag area, minimize, maximize, close) and handles resizing at the window edges.

use eframe::egui::{
    self, viewport::ResizeDirection, Color32, CursorIcon, Id, LayerId, Order, Pos2, Rect, Sense, StrokeKind,
    Vec2, ViewportCommand,
};

use crate::theme::{outline, paint_cross, TEXT_DIM};

pub const TITLE_H: f32 = 38.0;

/// The logo bars on a 256-unit grid: x, y, width, height, corner radius, colour.
/// Mirrors assets/make_icons.py (the colours are the tab accents).
const LOGO_BARS: [(f32, f32, f32, f32, u8, Color32); 3] = [
    (84.0, 45.0, 112.0, 34.0, 10, Color32::from_rgb(145, 125, 210)),
    (52.0, 91.0, 128.0, 46.0, 12, Color32::from_rgb(80, 165, 175)),
    (60.0, 149.0, 144.0, 62.0, 14, Color32::from_rgb(205, 140, 85)),
];

/// Draws the logo into a square `rect`.
fn paint_logo(p: &egui::Painter, rect: Rect) {
    let k = rect.width() / 256.0;
    for (x, y, w, h, r, color) in LOGO_BARS {
        let bar = Rect::from_min_size(rect.min + Vec2::new(x, y) * k, Vec2::new(w, h) * k);
        p.rect_filled(bar, (f32::from(r) * k).round() as u8, color);
    }
}
const BUTTON_W: f32 = 46.0;
const EDGE: f32 = 5.0;

fn is_maximized(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.viewport().maximized.unwrap_or(false))
}

/// The title bar panel. Add it before any other panel.
pub fn title_bar(ctx: &egui::Context) {
    let frame = egui::Frame::new().fill(Color32::BLACK).stroke(egui::Stroke::NONE);
    egui::TopBottomPanel::top("title_bar").exact_height(TITLE_H).frame(frame).show(ctx, |ui| {
        let bar = ui.max_rect();
        // Created first, so the buttons drawn later sit on top of it.
        let drag = ui.interact(bar, Id::new("title_drag"), Sense::click_and_drag());
        if drag.double_clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_maximized(ctx)));
        } else if drag.drag_started_by(egui::PointerButton::Primary) {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }

        let p = ui.painter();
        p.hline(bar.x_range(), bar.bottom() - 0.5, outline(Color32::from_gray(30)));
        let logo = Rect::from_center_size(Pos2::new(bar.left() + 24.0, bar.center().y), Vec2::splat(22.0));
        paint_logo(p, logo);
        p.text(
            Pos2::new(bar.left() + 44.0, bar.center().y),
            egui::Align2::LEFT_CENTER,
            "STACKLOG",
            egui::FontId::proportional(14.0),
            Color32::from_gray(200),
        );

        let maximized = is_maximized(ctx);
        let mut x = bar.right();
        for kind in [Button::Close, Button::Maximize, Button::Minimize] {
            x -= BUTTON_W;
            let rect = Rect::from_min_size(Pos2::new(x, bar.top()), Vec2::new(BUTTON_W, bar.height() - 1.0));
            let resp = ui.interact(rect, Id::new(("title_btn", kind as u8)), Sense::click());
            let hot = resp.hovered();
            if hot {
                let fill = if matches!(kind, Button::Close) { Color32::from_rgb(170, 55, 55) } else { Color32::from_gray(32) };
                ui.painter().rect_filled(rect, 0, fill);
            }
            let color = if hot { Color32::WHITE } else { TEXT_DIM };
            paint_icon(ui, rect, kind, maximized, color);
            if resp.clicked() {
                ctx.send_viewport_cmd(match kind {
                    Button::Close => ViewportCommand::Close,
                    Button::Maximize => ViewportCommand::Maximized(!maximized),
                    Button::Minimize => ViewportCommand::Minimized(true),
                });
            }
        }
    });
}

#[derive(Clone, Copy)]
enum Button {
    Minimize,
    Maximize,
    Close,
}

fn paint_icon(ui: &egui::Ui, rect: Rect, kind: Button, maximized: bool, color: Color32) {
    let c = rect.center();
    let stroke = egui::Stroke::new(1.3_f32, color);
    let p = ui.painter();
    match kind {
        Button::Close => paint_cross(ui, rect, color),
        Button::Minimize => {
            p.hline((c.x - 5.0)..=(c.x + 5.0), c.y + 0.5, stroke);
        }
        Button::Maximize if !maximized => {
            p.rect_stroke(Rect::from_center_size(c, Vec2::splat(10.0)), 1, stroke, StrokeKind::Middle);
        }
        Button::Maximize => {
            // Restore icon: two overlapping squares.
            p.rect_stroke(Rect::from_center_size(c + Vec2::new(-1.0, 1.0), Vec2::splat(8.0)), 1, stroke, StrokeKind::Middle);
            p.line_segment([Pos2::new(c.x - 1.0, c.y - 5.0), Pos2::new(c.x + 5.0, c.y - 5.0)], stroke);
            p.line_segment([Pos2::new(c.x + 5.0, c.y - 5.0), Pos2::new(c.x + 5.0, c.y + 1.0)], stroke);
        }
    }
}

/// One-pixel window border and resize handles on all edges. Call at the end of the frame.
pub fn edges(ctx: &egui::Context) {
    let screen = ctx.screen_rect();
    let maximized = is_maximized(ctx);
    if !maximized {
        let painter = ctx.layer_painter(LayerId::new(Order::Foreground, Id::new("window_border")));
        painter.rect_stroke(screen, 0, outline(Color32::from_gray(48)), StrokeKind::Inside);
    }
    if maximized {
        return;
    }
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else { return };
    let left = pos.x - screen.left() < EDGE;
    let right = screen.right() - pos.x < EDGE;
    let top = pos.y - screen.top() < EDGE;
    let bottom = screen.bottom() - pos.y < EDGE;
    let (dir, cursor) = match (left, right, top, bottom) {
        (true, _, true, _) => (ResizeDirection::NorthWest, CursorIcon::ResizeNwSe),
        (_, true, true, _) => (ResizeDirection::NorthEast, CursorIcon::ResizeNeSw),
        (true, _, _, true) => (ResizeDirection::SouthWest, CursorIcon::ResizeNeSw),
        (_, true, _, true) => (ResizeDirection::SouthEast, CursorIcon::ResizeNwSe),
        (true, ..) => (ResizeDirection::West, CursorIcon::ResizeHorizontal),
        (_, true, ..) => (ResizeDirection::East, CursorIcon::ResizeHorizontal),
        (_, _, true, _) => (ResizeDirection::North, CursorIcon::ResizeVertical),
        (_, _, _, true) => (ResizeDirection::South, CursorIcon::ResizeVertical),
        _ => return,
    };
    ctx.set_cursor_icon(cursor);
    if ctx.input(|i| i.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
    }
}

