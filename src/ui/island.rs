//! Khối đen "Dynamic Island": nền, nội dung lúc thu gọn, và thông báo nhanh ("live activity")
//! khi Desktop vừa có file mới.

use eframe::egui::{Align2, Color32, Painter, Pos2, Rect, Stroke, StrokeKind, Ui, pos2, text::LayoutJob, text::TextWrapping, vec2};

use super::glass;
use super::popover::{self, IconFn};
use super::theme::{self, Fonts};
use crate::model::Item;

/// Nội dung khi khối đang thu gọn.
pub enum Compact<'a> {
    /// Biểu tượng app + "Desktop" + số mục.
    Summary { count: usize },
    /// Vừa có file mới trên Desktop.
    Activity(&'a Item),
}

const PAD: f32 = 14.0;
const GLYPH_W: f32 = 22.0;
const GAP: f32 = 8.0;
const NAME_MAX: f32 = 230.0;
const NEW_LABEL: &str = "Mới";

/// Nền khối: bóng đổ mềm + hình bo tròn đen tuyền + viền sáng rất mảnh (để khối không "chìm"
/// khi hình nền cũng tối).
pub fn background(p: &Painter, rect: Rect, radius: f32, shadow_spread: f32) {
    if shadow_spread > 0.0 {
        glass::shadow(p, rect, radius, shadow_spread, 0.38);
    }
    p.rect_filled(rect, radius, theme::ISLAND);
    p.rect_stroke(rect, radius, Stroke::new(1.0, Color32::from_white_alpha(16)), StrokeKind::Inside);
}

/// Biểu tượng PillDesk: viên thuốc hổ phách với 3 chấm (giống icon khay).
pub fn glyph(p: &Painter, c: Pos2) {
    let r = Rect::from_center_size(c, vec2(GLYPH_W, 12.0));
    p.rect_filled(r, 6.0, theme::AMBER_LIGHT);
    for dx in [-6.0, 0.0, 6.0] {
        p.circle_filled(c + vec2(dx, 0.0), 1.8, Color32::from_rgb(0xFE, 0xF3, 0xC7));
    }
}

fn name_job(name: &str, fonts: &Fonts) -> LayoutJob {
    let mut job = LayoutJob::simple_singleline(name.to_owned(), fonts.semibold(13.0), theme::TEXT);
    job.wrap = TextWrapping { max_width: NAME_MAX, max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    job
}

/// Bề rộng khối cần có để chứa nội dung thu gọn.
pub fn compact_width(p: &Painter, fonts: &Fonts, c: &Compact) -> f32 {
    match c {
        Compact::Summary { count } => {
            let label = p.layout_no_wrap("Desktop".into(), fonts.semibold(13.0), theme::TEXT).size().x;
            let num = p.layout_no_wrap(count.to_string(), fonts.semibold(13.0), theme::TEXT).size().x;
            PAD + GLYPH_W + GAP + label + 18.0 + num + PAD
        }
        Compact::Activity(item) => {
            let name = p.layout_job(name_job(popover::display_name(item), fonts)).size().x;
            let new = p.layout_no_wrap(NEW_LABEL.into(), fonts.semibold(12.0), theme::TEXT).size().x;
            PAD + 22.0 + GAP + name + 14.0 + new + PAD
        }
    }
}

/// Vẽ nội dung thu gọn canh giữa trong `rect` (khối hiện tại).
pub fn paint_compact(ui: &Ui, rect: Rect, c: &Compact, fonts: &Fonts, icon_fn: &mut IconFn) {
    let p = ui.painter();
    let w = compact_width(p, fonts, c);
    let x0 = rect.center().x - w / 2.0 + PAD;
    let cy = rect.center().y;
    match c {
        Compact::Summary { count } => {
            glyph(p, pos2(x0 + GLYPH_W / 2.0, cy));
            p.text(pos2(x0 + GLYPH_W + GAP, cy), Align2::LEFT_CENTER, "Desktop", fonts.semibold(13.0), theme::TEXT);
            p.text(pos2(rect.center().x + w / 2.0 - PAD, cy), Align2::RIGHT_CENTER, count.to_string(), fonts.semibold(13.0), theme::text_weak());
        }
        Compact::Activity(item) => {
            popover::item_icon(ui, item, pos2(x0 + 11.0, cy), 22.0, icon_fn);
            let galley = p.layout_job(name_job(popover::display_name(item), fonts));
            p.galley(pos2(x0 + 22.0 + GAP, cy - galley.size().y / 2.0), galley, theme::TEXT);
            p.text(pos2(rect.center().x + w / 2.0 - PAD, cy), Align2::RIGHT_CENTER, NEW_LABEL, fonts.semibold(12.0), theme::AMBER_TEXT);
        }
    }
}
