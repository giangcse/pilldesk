//! Icon vẽ bằng code (vector): sắc nét ở mọi DPI, cùng một phong cách màu.
//! Phase 2 sẽ dùng icon thật của Windows cho file/ứng dụng; các icon ở đây vẫn dùng cho
//! nút trên thanh pill và làm icon dự phòng khi chưa lấy được icon thật.

use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, pos2, vec2};

use crate::model::{Item, ItemKind};

fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// Thư mục: mặt sau sậm + tai, mặt trước sáng, có vệt sáng mảnh ở mép trên.
pub fn folder(p: &Painter, c: Pos2, s: f32) {
    let w = s;
    let h = s * 0.78;
    let body = Rect::from_center_size(c + vec2(0.0, s * 0.04), vec2(w, h));
    let back = rgb(0xD9, 0x77, 0x06);
    let front_top = rgb(0xFB, 0xBF, 0x24);
    let tab = Rect::from_min_size(body.min, vec2(w * 0.42, h * 0.28));
    p.rect_filled(tab.translate(vec2(0.0, -h * 0.1)), s * 0.08, back);
    p.rect_filled(body, s * 0.1, back);
    let front = Rect::from_min_max(pos2(body.left(), body.top() + h * 0.2), body.max);
    p.rect_filled(front, s * 0.1, front_top);
    p.hline(
        (front.left() + s * 0.1)..=(front.right() - s * 0.1),
        front.top() + 1.0,
        Stroke::new(1.0, Color32::from_white_alpha(90)),
    );
}

/// Màu theo đuôi file (giống quy ước của Office/Adobe).
fn doc_color(ext: &str) -> (Color32, &'static str) {
    match ext {
        "pdf" => (rgb(0xE5, 0x48, 0x4D), "PDF"),
        "doc" | "docx" => (rgb(0x2B, 0x7C, 0xD3), "DOC"),
        "xls" | "xlsx" | "csv" => (rgb(0x21, 0xA3, 0x66), if ext == "csv" { "CSV" } else { "XLS" }),
        "ppt" | "pptx" => (rgb(0xE8, 0x6A, 0x2C), "PPT"),
        "txt" | "md" => (rgb(0x8A, 0x84, 0x7E), "TXT"),
        "zip" | "rar" | "7z" => (rgb(0xA1, 0x6B, 0x3B), "ZIP"),
        _ => (rgb(0x8A, 0x84, 0x7E), ""),
    }
}

/// Trang giấy gấp góc, dải màu + nhãn đuôi file ở dưới.
pub fn document(p: &Painter, c: Pos2, s: f32, ext: &str) {
    let page = Rect::from_center_size(c, vec2(s * 0.74, s * 0.94));
    let fold = s * 0.24;
    let paper = rgb(0xF5, 0xF2, 0xEE);
    let pts = vec![
        page.left_top(),
        pos2(page.right() - fold, page.top()),
        pos2(page.right(), page.top() + fold),
        page.right_bottom(),
        page.left_bottom(),
    ];
    p.add(Shape::convex_polygon(pts, paper, Stroke::NONE));
    // Góc gấp.
    p.add(Shape::convex_polygon(
        vec![
            pos2(page.right() - fold, page.top()),
            pos2(page.right() - fold, page.top() + fold),
            pos2(page.right(), page.top() + fold),
        ],
        rgb(0xD6, 0xD0, 0xC8),
        Stroke::NONE,
    ));
    // Vài dòng chữ giả.
    for i in 0..3 {
        let y = page.top() + s * (0.3 + 0.12 * i as f32);
        let x1 = page.right() - s * if i == 2 { 0.28 } else { 0.12 };
        p.hline((page.left() + s * 0.12)..=x1, y, Stroke::new(s * 0.04, rgb(0xCF, 0xC8, 0xBF)));
    }
    let (color, label) = doc_color(ext);
    let band = Rect::from_min_max(pos2(page.left() - s * 0.08, page.bottom() - s * 0.3), pos2(page.right() - s * 0.12, page.bottom() - s * 0.08));
    p.rect_filled(band, s * 0.05, color);
    if !label.is_empty() {
        p.text(
            band.center(),
            eframe::egui::Align2::CENTER_CENTER,
            label,
            eframe::egui::FontId::proportional((s * 0.18).max(7.0)),
            Color32::WHITE,
        );
    }
}

/// Ảnh: khung bo góc, trời xanh, núi, mặt trời.
pub fn image(p: &Painter, c: Pos2, s: f32) {
    let r = Rect::from_center_size(c, vec2(s * 0.94, s * 0.74));
    p.rect_filled(r, s * 0.1, rgb(0x5B, 0xA4, 0xE6));
    p.circle_filled(pos2(r.right() - s * 0.24, r.top() + s * 0.2), s * 0.09, rgb(0xFF, 0xE0, 0x82));
    p.add(Shape::convex_polygon(
        vec![pos2(r.left() + s * 0.06, r.bottom() - s * 0.06), pos2(r.left() + s * 0.36, r.top() + s * 0.3), pos2(r.left() + s * 0.62, r.bottom() - s * 0.06)],
        rgb(0x3F, 0x9E, 0x5C),
        Stroke::NONE,
    ));
    p.add(Shape::convex_polygon(
        vec![pos2(r.left() + s * 0.4, r.bottom() - s * 0.06), pos2(r.left() + s * 0.64, r.top() + s * 0.4), pos2(r.right() - s * 0.06, r.bottom() - s * 0.06)],
        rgb(0x2F, 0x80, 0x4A),
        Stroke::NONE,
    ));
}

/// Video: khung tối + nút play.
pub fn video(p: &Painter, c: Pos2, s: f32) {
    let r = Rect::from_center_size(c, vec2(s * 0.94, s * 0.7));
    p.rect_filled(r, s * 0.12, rgb(0x6D, 0x4A, 0xC9));
    let t = s * 0.16;
    p.add(Shape::convex_polygon(
        vec![pos2(c.x - t * 0.7, c.y - t), pos2(c.x + t, c.y), pos2(c.x - t * 0.7, c.y + t)],
        Color32::WHITE,
        Stroke::NONE,
    ));
}

/// Ứng dụng / lối tắt: ô vuông bo góc màu theo tên + chữ cái đầu.
pub fn app(p: &Painter, c: Pos2, s: f32, name: &str) {
    const PALETTE: [(u8, u8, u8); 6] = [(0x4F, 0x46, 0xE5), (0x0E, 0xA5, 0xE9), (0x10, 0xB9, 0x81), (0xE1, 0x1D, 0x48), (0xF5, 0x9E, 0x0B), (0x8B, 0x5C, 0xF6)];
    let hash = name.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
    let (r, g, b) = PALETTE[(hash % PALETTE.len() as u32) as usize];
    let rect = Rect::from_center_size(c, vec2(s * 0.84, s * 0.84));
    p.rect_filled(rect, s * 0.22, rgb(r, g, b));
    p.rect_stroke(rect, s * 0.22, Stroke::new(1.0, Color32::from_white_alpha(50)), StrokeKind::Inside);
    let initial: String = name.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect()).unwrap_or_default();
    p.text(c, eframe::egui::Align2::CENTER_CENTER, initial, eframe::egui::FontId::proportional(s * 0.42), Color32::WHITE);
}

/// Âm thanh: ô bo góc + nốt nhạc.
pub fn audio(p: &Painter, c: Pos2, s: f32) {
    let r = Rect::from_center_size(c, vec2(s * 0.84, s * 0.84));
    p.rect_filled(r, s * 0.2, rgb(0xEC, 0x48, 0x99));
    let stem_x = c.x + s * 0.1;
    p.line_segment([pos2(stem_x, c.y + s * 0.16), pos2(stem_x, c.y - s * 0.24)], Stroke::new(s * 0.06, Color32::WHITE));
    p.line_segment([pos2(stem_x, c.y - s * 0.24), pos2(stem_x + s * 0.16, c.y - s * 0.16)], Stroke::new(s * 0.06, Color32::WHITE));
    p.circle_filled(pos2(stem_x - s * 0.09, c.y + s * 0.17), s * 0.1, Color32::WHITE);
}

/// Mũi tên quay lại (‹) cho thanh điều hướng thư mục con.
pub fn chevron_left(p: &Painter, c: Pos2, s: f32, color: Color32) {
    let stroke = Stroke::new(1.8, color);
    p.line_segment([pos2(c.x + s * 0.2, c.y - s * 0.4), pos2(c.x - s * 0.2, c.y)], stroke);
    p.line_segment([pos2(c.x - s * 0.2, c.y), pos2(c.x + s * 0.2, c.y + s * 0.4)], stroke);
}

pub fn for_item(p: &Painter, item: &Item, c: Pos2, s: f32) {
    let ext = item.name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    match item.kind {
        ItemKind::Folder => folder(p, c, s),
        ItemKind::Document | ItemKind::Other => document(p, c, s, &ext),
        ItemKind::Image => image(p, c, s),
        ItemKind::Video => video(p, c, s),
        ItemKind::Audio => audio(p, c, s),
        ItemKind::App => {
            let stem = item.name.rsplit_once('.').map(|(n, _)| n).unwrap_or(&item.name);
            app(p, c, s, stem)
        }
    }
}

/// Đinh ghim (kiểu biểu tượng "Ghim" của Windows) nghiêng 45°, cho tab Folder Portal.
pub fn pin(p: &Painter, c: Pos2, s: f32, color: Color32) {
    // Vẽ đinh dựng đứng quanh gốc (0,0) rồi xoay 45° sang phải.
    let (sin, cos) = std::f32::consts::FRAC_PI_4.sin_cos();
    let tf = |x: f32, y: f32| pos2(c.x + (x * cos - y * sin) * s, c.y + (x * sin + y * cos) * s);
    let poly = |pts: &[(f32, f32)]| Shape::convex_polygon(pts.iter().map(|&(x, y)| tf(x, y)).collect(), color, Stroke::NONE);
    // Nắp, thân thon, đế rộng, kim.
    p.add(poly(&[(-0.26, -0.56), (0.26, -0.56), (0.26, -0.42), (-0.26, -0.42)]));
    p.add(poly(&[(-0.16, -0.42), (0.16, -0.42), (0.2, -0.02), (-0.2, -0.02)]));
    p.add(poly(&[(-0.34, -0.02), (0.34, -0.02), (0.34, 0.1), (-0.34, 0.1)]));
    p.line_segment([tf(0.0, 0.1), tf(0.0, 0.5)], Stroke::new((s * 0.11).max(1.2), color));
}

pub fn plus(p: &Painter, c: Pos2, s: f32, color: Color32) {
    let stroke = Stroke::new(1.6, color);
    p.line_segment([pos2(c.x - s / 2.0, c.y), pos2(c.x + s / 2.0, c.y)], stroke);
    p.line_segment([pos2(c.x, c.y - s / 2.0), pos2(c.x, c.y + s / 2.0)], stroke);
}

pub fn search(p: &Painter, c: Pos2, s: f32, color: Color32) {
    let r = s * 0.34;
    let center = pos2(c.x - s * 0.08, c.y - s * 0.08);
    p.circle_stroke(center, r, Stroke::new(1.6, color));
    let d = r * std::f32::consts::FRAC_1_SQRT_2;
    p.line_segment([pos2(center.x + d, center.y + d), pos2(c.x + s * 0.44, c.y + s * 0.44)], Stroke::new(1.8, color));
}
