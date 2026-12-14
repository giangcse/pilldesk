//! Thanh pill: [Dự án 6] [Tài liệu 8] [Media 4] [Ứng dụng 6] | [ghim Công việc] [ghim Hồ sơ 2026] [+] [tìm]

use eframe::egui::{self, Align2, Painter, Rect, Sense, Stroke, Ui, pos2, vec2};

use super::icons;
use super::theme::{self, Fonts};
use crate::model::{Model, Tab};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Tab(Tab),
    Separator,
    AddPortal,
    Search,
}

#[derive(Clone, Debug)]
pub struct SlotBox {
    pub slot: Slot,
    /// Portal không truy cập được (ổ đĩa rút ra...): vẽ mờ.
    dim: bool,
    /// Vị trí tính từ mép trái thanh pill.
    pub x: f32,
    pub w: f32,
    label: String,
    count: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct PillLayout {
    pub width: f32,
    pub slots: Vec<SlotBox>,
}

const OUTER_PAD: f32 = 6.0;
const TAB_PAD: f32 = 12.0;
const GAP: f32 = 2.0;
const SEP_W: f32 = 11.0;
const ICON_W: f32 = 32.0;
const PIN_W: f32 = 16.0;
const LABEL_SIZE: f32 = 13.5;
const BADGE_SIZE: f32 = 11.0;
const BADGE_H: f32 = 18.0;
const BADGE_GAP: f32 = 7.0;

fn text_w(painter: &Painter, text: &str, font: egui::FontId) -> f32 {
    painter.layout_no_wrap(text.to_owned(), font, theme::TEXT).size().x
}

fn badge_w(painter: &Painter, fonts: &Fonts, count: &str) -> f32 {
    (text_w(painter, count, fonts.semibold(BADGE_SIZE)) + 12.0).max(BADGE_H)
}

/// Đo bề rộng từng ô để biết thanh pill rộng bao nhiêu (cửa sổ co giãn theo nội dung).
pub fn measure(painter: &Painter, model: &Model, fonts: &Fonts) -> PillLayout {
    let mut slots = Vec::new();
    let mut x = OUTER_PAD;
    let mut push = |slot: Slot, w: f32, label: String, count: Option<String>, x: &mut f32| {
        let dim = matches!(slot, Slot::Tab(Tab::Portal(i)) if !model.portals[i].available);
        slots.push(SlotBox { slot, dim, x: *x, w, label, count });
        *x += w + GAP;
    };
    for (i, g) in model.groups.iter().enumerate() {
        if g.items.is_empty() {
            continue; // nhóm trống: không chiếm chỗ trên thanh pill
        }
        let count = g.items.len().to_string();
        let w = text_w(painter, &g.name, fonts.semibold(LABEL_SIZE)) + BADGE_GAP + badge_w(painter, fonts, &count);
        push(Slot::Tab(Tab::Group(i)), w + 2.0 * TAB_PAD - 4.0, g.name.clone(), Some(count), &mut x);
    }
    if !model.portals.is_empty() {
        push(Slot::Separator, SEP_W, String::new(), None, &mut x);
    }
    for (i, p) in model.portals.iter().enumerate() {
        let w = PIN_W + text_w(painter, &p.name, fonts.semibold(LABEL_SIZE));
        push(Slot::Tab(Tab::Portal(i)), w + 2.0 * TAB_PAD, p.name.clone(), None, &mut x);
    }
    push(Slot::Separator, SEP_W, String::new(), None, &mut x);
    push(Slot::AddPortal, ICON_W, String::new(), None, &mut x);
    push(Slot::Search, ICON_W, String::new(), None, &mut x);
    PillLayout { width: x - GAP + OUTER_PAD, slots }
}

#[derive(Default)]
pub struct PillOutput {
    pub hovered: Option<Slot>,
    pub clicked: Option<Slot>,
    /// Bấm chuột phải (menu của Portal: mở, bỏ ghim...).
    pub secondary: Option<Slot>,
}

/// Vẽ hàng tab tại `rect` (toạ độ trong cửa sổ, cao bằng thanh) — nền đen do khối island vẽ.
/// Trả về ô đang hover / vừa bấm. `active`: ô đang mở thẻ (tab hoặc nút tìm kiếm).
pub fn paint(ui: &mut Ui, rect: Rect, layout: &PillLayout, active: Option<Slot>, fonts: &Fonts) -> PillOutput {
    let painter = ui.painter().clone();

    let mut out = PillOutput::default();
    let inner_h = rect.height() - 2.0 * OUTER_PAD;
    for (i, s) in layout.slots.iter().enumerate() {
        let r = Rect::from_min_size(pos2(rect.left() + s.x, rect.center().y - inner_h / 2.0), vec2(s.w, inner_h));
        if s.slot == Slot::Separator {
            painter.vline(r.center().x, (r.center().y - 9.0)..=(r.center().y + 9.0), Stroke::new(1.0, theme::hairline()));
            continue;
        }
        let resp = ui.interact(r, egui::Id::unique(("pilldesk-slot", i)), Sense::click());
        if resp.secondary_clicked() {
            out.secondary = Some(s.slot);
        }
        let is_active = Some(s.slot) == active;
        let chip_radius = inner_h / 2.0;
        if is_active {
            // Kiểu nút "tinted" của iOS: nền hổ phách nhạt, chữ hổ phách.
            painter.rect_filled(r, chip_radius, theme::amber_fill());
        } else if resp.is_pointer_button_down_on() {
            painter.rect_filled(r, chip_radius, theme::pressed_fill());
        } else if resp.hovered() {
            painter.rect_filled(r, chip_radius, theme::hover_fill());
        }

        let cy = r.center().y;
        match s.slot {
            Slot::Tab(Tab::Group(_)) => {
                let label_font = fonts.semibold(LABEL_SIZE);
                let x0 = r.left() + TAB_PAD;
                let text_color = if is_active { theme::AMBER_TEXT } else { theme::TEXT };
                let label_w = text_w(&painter, &s.label, label_font.clone());
                painter.text(pos2(x0, cy), Align2::LEFT_CENTER, &s.label, label_font, text_color);
                if let Some(count) = &s.count {
                    let bw = badge_w(&painter, fonts, count);
                    let badge = Rect::from_min_size(pos2(x0 + label_w + BADGE_GAP, cy - BADGE_H / 2.0), vec2(bw, BADGE_H));
                    let (fill, color) = if is_active {
                        (theme::amber_fill(), theme::AMBER_TEXT)
                    } else {
                        (theme::fill(), theme::text_weak())
                    };
                    painter.rect_filled(badge, BADGE_H / 2.0, fill);
                    painter.text(badge.center() + vec2(0.0, 0.5), Align2::CENTER_CENTER, count, fonts.semibold(BADGE_SIZE), color);
                }
            }
            Slot::Tab(Tab::Portal(_)) => {
                let x0 = r.left() + TAB_PAD;
                let pin_color = if is_active {
                    theme::AMBER_TEXT
                } else if s.dim {
                    theme::text_faint()
                } else {
                    theme::AMBER_LIGHT
                };
                icons::pin(&painter, pos2(x0 + 5.0, cy), 11.0, pin_color);
                let text_color = if is_active {
                    theme::AMBER_TEXT
                } else if s.dim {
                    theme::text_faint()
                } else {
                    theme::TEXT
                };
                painter.text(pos2(x0 + PIN_W, cy), Align2::LEFT_CENTER, &s.label, fonts.semibold(LABEL_SIZE), text_color);
            }
            Slot::AddPortal => {
                let color = if resp.hovered() { theme::TEXT } else { theme::text_weak() };
                icons::plus(&painter, r.center(), 12.0, color);
            }
            Slot::Search => {
                let color = if is_active {
                    theme::AMBER_TEXT
                } else if resp.hovered() {
                    theme::TEXT
                } else {
                    theme::text_weak()
                };
                icons::search(&painter, r.center(), 14.0, color);
            }
            Slot::Separator => {}
        }

        // Không dùng tooltip trên thanh: vùng cắt của cửa sổ chỉ ôm lấy khối nên tooltip sẽ bị cắt mất.
        if resp.hovered() {
            out.hovered = Some(s.slot);
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() {
            out.clicked = Some(s.slot);
        }
    }
    out
}
