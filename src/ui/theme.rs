//! Màu sắc và font.

use eframe::egui::{self, Color32, FontFamily, FontId};

/// Nền kính tối trong suốt bên dưới lớp phản quang liquid glass.
pub const ISLAND: Color32 = Color32::from_black_alpha(145);
/// Màu nhấn hổ phách.
pub const AMBER: Color32 = Color32::from_rgb(0xD9, 0x77, 0x06);
pub const AMBER_LIGHT: Color32 = Color32::from_rgb(0xF5, 0x9E, 0x0B);
/// Chữ nhấn trên nền đen (sáng hơn AMBER để đủ tương phản).
pub const AMBER_TEXT: Color32 = Color32::from_rgb(0xFB, 0xBF, 0x24);
pub const TEXT: Color32 = Color32::from_rgb(250, 250, 250);
/// Chữ phụ (kiểu "secondary label" của iOS).
pub fn text_weak() -> Color32 {
    Color32::from_rgba_unmultiplied(235, 235, 245, 150)
}
pub fn text_faint() -> Color32 {
    Color32::from_rgba_unmultiplied(235, 235, 245, 80)
}
pub fn hover_fill() -> Color32 {
    Color32::from_white_alpha(24)
}
pub fn pressed_fill() -> Color32 {
    Color32::from_white_alpha(40)
}
pub fn hairline() -> Color32 {
    Color32::from_white_alpha(26)
}
/// Nền ô/nút nằm trên khối đen (kiểu "tertiary fill" của iOS).
pub fn fill() -> Color32 {
    Color32::from_white_alpha(18)
}
/// Nền nhấn hổ phách nhạt (tab đang chọn).
pub fn amber_fill() -> Color32 {
    Color32::from_rgba_unmultiplied(0xF5, 0x9E, 0x0B, 46)
}

/// Font đã nạp được.
#[derive(Clone, Copy, Debug)]
pub struct Fonts {
    pub has_semibold: bool,
}

impl Fonts {
    pub fn regular(&self, size: f32) -> FontId {
        FontId::proportional(size)
    }
    pub fn semibold(&self, size: f32) -> FontId {
        if self.has_semibold {
            FontId::new(size, FontFamily::Name("semibold".into()))
        } else {
            FontId::proportional(size)
        }
    }
}

/// Nạp font hệ thống Windows để hiển thị đủ dấu tiếng Việt:
/// Segoe UI (dự phòng Arial) cho chữ thường, Segoe UI Semibold cho tiêu đề.
pub fn install_fonts(ctx: &egui::Context) -> Fonts {
    use egui::epaint::text::{FontInsert, FontPriority, InsertFontFamily};
    // Windows: Segoe UI. Bản xem trước trên Linux: Noto Sans (cũng đủ dấu tiếng Việt).
    const DIRS: [&str; 3] = [r"C:\Windows\Fonts\", "/usr/share/fonts/truetype/noto/", "/usr/share/fonts/truetype/dejavu/"];
    let read = |names: &[&str]| {
        names.iter().find_map(|n| DIRS.iter().find_map(|d| std::fs::read(format!("{d}{n}")).ok()))
    };

    if let Some(bytes) = read(&["segoeui.ttf", "arial.ttf", "NotoSans-Regular.ttf", "DejaVuSans.ttf"]) {
        ctx.add_font(FontInsert::new(
            "ui-regular",
            egui::FontData::from_owned(bytes),
            vec![InsertFontFamily { family: FontFamily::Proportional, priority: FontPriority::Highest }],
        ));
    }
    let has_semibold = match read(&["seguisb.ttf", "arialbd.ttf", "NotoSans-SemiBold.ttf", "NotoSans-Bold.ttf", "DejaVuSans-Bold.ttf"]) {
        Some(bytes) => {
            ctx.add_font(FontInsert::new(
                "ui-semibold",
                egui::FontData::from_owned(bytes),
                vec![InsertFontFamily { family: FontFamily::Name("semibold".into()), priority: FontPriority::Highest }],
            ));
            true
        }
        None => false,
    };
    Fonts { has_semibold }
}

/// Giao diện tối, nền trong suốt (phần ngoài viên thuốc là trong suốt hoàn toàn).
pub fn apply_style(ctx: &egui::Context) {
    ctx.all_styles_mut(|s| {
        s.visuals = egui::Visuals::dark();
        s.visuals.panel_fill = Color32::TRANSPARENT;
        s.visuals.window_fill = Color32::from_rgb(28, 28, 30);
        s.visuals.override_text_color = Some(TEXT);
        s.visuals.selection.bg_fill = AMBER;
        s.visuals.widgets.inactive.weak_bg_fill = Color32::from_white_alpha(14);
        s.visuals.widgets.hovered.weak_bg_fill = hover_fill();
        s.visuals.widgets.active.weak_bg_fill = pressed_fill();
        s.spacing.scroll.floating = true;
        s.spacing.scroll.bar_width = 6.0;
        s.interaction.tooltip_delay = 0.35;
    });
}
