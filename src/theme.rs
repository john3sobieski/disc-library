//! Colors, global egui styling and the small widgets shared by the windows.

use eframe::egui::{self, Color32, FontId, Pos2, Rect, Response, RichText, Sense, Stroke, Vec2};

use crate::models::Category;

// Palette: pure black background (OLED), muted accents.
pub const GREEN: Color32 = Color32::from_rgb(95, 170, 125);
pub const RED: Color32 = Color32::from_rgb(196, 98, 98);
pub const GOLD: Color32 = Color32::from_rgb(214, 182, 96);
/// Neutral accent, used where no category applies (totals).
pub const ACCENT: Color32 = Color32::from_rgb(110, 140, 190);
pub const TEXT_DIM: Color32 = Color32::from_gray(150);
pub const ROW_FILL: Color32 = Color32::from_gray(10);
pub const ROW_STROKE: Color32 = Color32::from_gray(38);

/// Each tab has its own muted accent color: violet, teal, copper.
pub fn accent(category: Category) -> Color32 {
    match category {
        Category::Music => Color32::from_rgb(145, 125, 210),
        Category::Movie => Color32::from_rgb(80, 165, 175),
        Category::Book => Color32::from_rgb(205, 140, 85),
    }
}

/// One-pixel outline. The explicit f32 avoids the float literal fallback warning.
pub fn outline(color: Color32) -> Stroke {
    Stroke::new(1.0_f32, color)
}

/// Dark OLED visuals tinted with the current accent.
pub fn visuals(accent: Color32) -> egui::Visuals {
    let mut v = egui::Visuals::dark();
    v.panel_fill = Color32::BLACK;
    // Text fields: a little lighter than the black panels so they stand out.
    v.extreme_bg_color = Color32::from_gray(16);
    v.faint_bg_color = Color32::from_gray(12);
    v.window_fill = Color32::from_gray(8);
    v.window_stroke = outline(Color32::from_gray(55));
    v.window_corner_radius = egui::CornerRadius::same(14);
    v.window_shadow = egui::Shadow::NONE;
    v.popup_shadow = egui::Shadow::NONE;
    v.selection.bg_fill = accent.gamma_multiply(0.4);
    v.selection.stroke = outline(accent);
    v.hyperlink_color = accent;
    let radius = egui::CornerRadius::same(8);
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = radius;
    }
    v.widgets.inactive.weak_bg_fill = Color32::from_gray(20);
    v.widgets.inactive.bg_fill = Color32::from_gray(20);
    v.widgets.inactive.bg_stroke = outline(Color32::from_gray(58));
    v.widgets.hovered.weak_bg_fill = Color32::from_gray(32);
    v.widgets.hovered.bg_stroke = outline(accent.gamma_multiply(0.7));
    v.widgets.active.weak_bg_fill = accent.gamma_multiply(0.3);
    v.widgets.active.bg_stroke = outline(accent);
    v.widgets.open.weak_bg_fill = Color32::from_gray(26);
    v
}

/// Text sizes and spacing; set once at startup.
pub fn apply_style(ctx: &egui::Context) {
    ctx.style_mut(|style| {
        // Larger default text; egui's stock sizes are tiny on big monitors.
        style.text_styles.insert(egui::TextStyle::Body, FontId::proportional(16.0));
        style.text_styles.insert(egui::TextStyle::Button, FontId::proportional(16.0));
        style.text_styles.insert(egui::TextStyle::Small, FontId::proportional(13.0));
        style.spacing.interact_size.y = 32.0;
        style.spacing.button_padding = Vec2::new(12.0, 5.0);
        style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    });
}

/// A button of a segmented control (filters, view mode). The selected one is tinted with the accent.
pub fn seg(ui: &mut egui::Ui, selected: bool, text: &str, accent: Color32) -> Response {
    let color = if selected { Color32::WHITE } else { TEXT_DIM };
    let button = egui::Button::new(RichText::new(text).size(15.0).color(color))
        .fill(if selected { accent.gamma_multiply(0.28) } else { Color32::from_gray(14) })
        .stroke(outline(if selected { accent } else { ROW_STROKE }))
        .corner_radius(8)
        .min_size(Vec2::new(0.0, 32.0));
    ui.add(button).on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The main action of a screen or window, filled with the accent.
pub fn primary_button(ui: &mut egui::Ui, text: &str, accent: Color32) -> Response {
    let button = egui::Button::new(RichText::new(text).size(16.0).strong().color(Color32::from_gray(10)))
        .fill(accent)
        .stroke(Stroke::NONE)
        .corner_radius(8)
        .min_size(Vec2::new(0.0, 32.0));
    ui.add(button).on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Draws a cross inside `rect`.
pub fn paint_cross(ui: &egui::Ui, rect: Rect, color: Color32) {
    let c = rect.center();
    let d = 5.0;
    let stroke = Stroke::new(1.5_f32, color);
    let p = ui.painter();
    p.line_segment([Pos2::new(c.x - d, c.y - d), Pos2::new(c.x + d, c.y + d)], stroke);
    p.line_segment([Pos2::new(c.x - d, c.y + d), Pos2::new(c.x + d, c.y - d)], stroke);
}

/// Small round-cornered close button for windows. True when clicked.
pub fn close_x(ui: &mut egui::Ui) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
    let hovered = resp.hovered();
    if hovered {
        ui.painter().rect_filled(rect, 8, Color32::from_gray(34));
    }
    paint_cross(ui, rect, if hovered { Color32::WHITE } else { TEXT_DIM });
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// Frame shared by the form and the totals window.
pub fn window_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(Color32::from_gray(8))
        .stroke(outline(Color32::from_gray(55)))
        .corner_radius(14)
        .inner_margin(20)
}

/// Window header: title on the left, close button on the right. True if closed.
pub fn window_header(ui: &mut egui::Ui, title: &str, accent: Color32) -> bool {
    let mut closed = false;
    ui.horizontal(|ui| {
        let (dot, _) = ui.allocate_exact_size(Vec2::new(10.0, 22.0), Sense::hover());
        ui.painter().circle_filled(dot.center(), 4.0, accent);
        ui.label(RichText::new(title).size(20.0).strong().color(Color32::WHITE));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            closed = close_x(ui);
        });
    });
    ui.add_space(4.0);
    closed
}

/// Dims everything below the title bar and swallows clicks there. True if the dimmed area was clicked.
pub fn modal_backdrop(ctx: &egui::Context, top: f32) -> bool {
    let screen = ctx.screen_rect();
    let size = Vec2::new(screen.width(), (screen.height() - top).max(0.0));
    egui::Area::new(egui::Id::new("modal_backdrop"))
        .order(egui::Order::Background)
        .fixed_pos(Pos2::new(0.0, top))
        .interactable(true)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
            ui.painter().rect_filled(rect, 0, Color32::from_black_alpha(170));
            resp.clicked()
        })
        .inner
}
