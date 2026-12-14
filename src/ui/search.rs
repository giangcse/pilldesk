//! Bảng tìm nhanh (Alt+Space hoặc nút kính lúp): ô nhập + danh sách kết quả.
//!
//! Ô nhập không dùng TextEdit của egui (bộ gõ tiếng Việt chạy sai thứ tự phím với winit);
//! app đưa vào nội dung lấy từ EDIT control gốc của Windows, ở đây chỉ vẽ.

use eframe::egui::{self, Align2, Rect, Sense, Stroke, Ui, pos2, vec2};

use super::icons;
use super::popover::{self, IconFn};
use super::theme::{self, Fonts};
use crate::layout::{SEARCH_FIELD, SEARCH_HINT, SEARCH_ROW};
use crate::model::Item;

/// Nội dung ô nhập để vẽ.
#[derive(Clone, Debug, Default)]
pub struct Field {
    pub text: String,
    /// Vùng chọn, tính theo số ký tự.
    pub sel: (usize, usize),
    /// Chữ IME đang soạn (chưa chốt).
    pub composition: String,
    pub focused: bool,
}

pub struct Row<'a> {
    pub item: &'a Item,
    pub place: &'a str,
}

/// Nội dung bảng tìm nhanh.
pub struct SearchView<'a> {
    pub field: &'a Field,
    pub rows: &'a [Row<'a>],
    pub selected: usize,
    /// Cuộn danh sách tới dòng đang chọn (sau khi bấm phím mũi tên).
    pub scroll_to_selected: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchAction {
    Open(usize),
    Select(usize),
    ContextMenu(usize),
}

pub struct SearchOutput {
    pub action: Option<SearchAction>,
    /// Vị trí ô nhập (toạ độ cửa sổ) — để đặt EDIT vô hình đúng chỗ cho cửa sổ gợi ý của IME.
    pub field_rect: Rect,
}

impl Default for SearchOutput {
    fn default() -> Self {
        Self { action: None, field_rect: Rect::NOTHING }
    }
}

const TEXT_SIZE: f32 = 15.5;

fn paint_field(ui: &Ui, area: Rect, f: &Field, fonts: &Fonts) {
    let font = fonts.regular(TEXT_SIZE);
    let text = theme::TEXT;
    let chars: Vec<char> = f.text.chars().collect();
    let n = chars.len();
    let caret = f.sel.1.min(n);
    let (s0, s1) = (f.sel.0.min(f.sel.1).min(n), f.sel.0.max(f.sel.1).min(n));
    let before: String = chars[..caret].iter().collect();
    let after: String = chars[caret..].iter().collect();
    // Chữ IME đang soạn; nếu EDIT đã tự chèn nó vào nội dung thì thôi.
    let comp = if !f.composition.is_empty() && !before.ends_with(&f.composition) { f.composition.as_str() } else { "" };
    let painter = ui.painter();
    let width = |s: String| painter.layout_no_wrap(s, font.clone(), text).size().x;
    let x_comp = width(before.clone());
    let x_caret = x_comp + if comp.is_empty() { 0.0 } else { width(comp.to_string()) };
    // Chữ dài hơn ô: cuộn ngang để con trỏ luôn trong tầm nhìn.
    let offset = (x_caret - (area.width() - 8.0)).max(0.0);
    let p = painter.with_clip_rect(area.expand2(vec2(2.0, 4.0)));
    let y = area.center().y;
    let x0 = area.left() - offset;
    if n == 0 && comp.is_empty() {
        p.text(pos2(area.left(), y), Align2::LEFT_CENTER, "Tìm trên Desktop và thư mục ghim…", font.clone(), theme::text_faint());
    } else {
        if s0 != s1 && comp.is_empty() {
            let xa = width(chars[..s0].iter().collect());
            let xb = width(chars[..s1].iter().collect());
            p.rect_filled(Rect::from_min_max(pos2(x0 + xa, y - 11.0), pos2(x0 + xb, y + 11.0)), 4.0, theme::AMBER.gamma_multiply(0.55));
        }
        p.text(pos2(x0, y), Align2::LEFT_CENTER, format!("{before}{comp}{after}"), font.clone(), text);
        if !comp.is_empty() {
            p.hline((x0 + x_comp)..=(x0 + x_caret), y + 11.0, Stroke::new(1.5, text));
        }
    }
    // Con trỏ đứng yên (không nhấp nháy) để không phải vẽ lại liên tục: CPU vẫn ~0%.
    if f.focused {
        p.vline(x0 + x_caret + 0.5, (y - 11.0)..=(y + 11.0), Stroke::new(2.0, theme::AMBER_TEXT));
    }
}

/// `rect`: phần thân thẻ (toạ độ cửa sổ), nền đen do khối island vẽ.
pub fn paint(ui: &mut Ui, rect: Rect, view: &SearchView, alpha: f32, fonts: &Fonts, icon_fn: &mut IconFn) -> SearchOutput {
    let SearchView { field, rows, selected, scroll_to_selected } = *view;
    let mut out = SearchOutput::default();
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        ui.multiply_opacity(alpha);
        let painter = ui.painter().clone();
        // Nền bắt chuột: bấm vào chỗ trống trong bảng không bị coi là bấm ra ngoài.
        ui.interact(rect, egui::Id::unique("pilldesk-search-bg"), Sense::click());

        // --- Ô nhập ---
        let field_box = Rect::from_min_size(rect.min + vec2(14.0, 4.0), vec2(rect.width() - 28.0, SEARCH_FIELD - 14.0));
        // Ô tìm kiếm kiểu iOS: nền xám mờ bo tròn, không viền.
        painter.rect_filled(field_box, field_box.height() / 2.0, theme::fill());
        icons::search(&painter, pos2(field_box.left() + 20.0, field_box.center().y), 15.0, theme::text_weak());
        let text_area = Rect::from_min_max(pos2(field_box.left() + 38.0, field_box.top()), pos2(field_box.right() - 12.0, field_box.bottom()));
        paint_field(ui, text_area, field, fonts);
        out.field_rect = text_area;

        // --- Kết quả ---
        let list = Rect::from_min_max(pos2(rect.left() + 10.0, rect.top() + SEARCH_FIELD), pos2(rect.right() - 10.0, rect.bottom() - SEARCH_HINT));
        if rows.is_empty() {
            let msg = if field.text.trim().is_empty() { "Gõ tên file hoặc thư mục, không cần dấu" } else { "Không tìm thấy" };
            painter.text(list.center(), Align2::CENTER_CENTER, msg, fonts.regular(13.0), theme::text_weak());
        } else {
            ui.scope_builder(egui::UiBuilder::new().max_rect(list), |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, SEARCH_ROW, rows.len(), |ui, range| {
                    for i in range {
                        let (r, resp) = ui.allocate_exact_size(vec2(list.width(), SEARCH_ROW), Sense::click());
                        let row = &rows[i];
                        let cell = r.shrink2(vec2(4.0, 2.0));
                        let p = ui.painter().clone();
                        if i == selected {
                            p.rect_filled(cell, 12.0, theme::amber_fill());
                            if scroll_to_selected {
                                resp.scroll_to_me(None);
                            }
                        } else if resp.hovered() {
                            p.rect_filled(cell, 10.0, theme::hover_fill());
                        }
                        popover::item_icon(ui, row.item, pos2(cell.left() + 22.0, cell.center().y), 28.0, icon_fn);
                        let x = cell.left() + 46.0;
                        let name = popover::display_name(row.item);
                        let name_w = cell.right() - 10.0 - x;
                        let mut job = egui::text::LayoutJob::simple_singleline(name.to_owned(), fonts.semibold(13.5), theme::TEXT);
                        job.wrap = egui::text::TextWrapping { max_width: name_w, max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
                        p.galley(pos2(x, cell.top() + 5.0), p.layout_job(job), theme::TEXT);
                        p.text(pos2(x, cell.bottom() - 5.0), Align2::LEFT_BOTTOM, row.place, fonts.regular(11.5), theme::text_weak());
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if resp.clicked() {
                            out.action = Some(SearchAction::Open(i));
                        } else if resp.secondary_clicked() {
                            out.action = Some(SearchAction::ContextMenu(i));
                        } else if resp.hovered() && ui.input(|inp| inp.pointer.delta() != egui::Vec2::ZERO) && i != selected {
                            out.action = Some(SearchAction::Select(i));
                        }
                    }
                });
            });
        }

        // --- Gợi ý phím ---
        let hint = Rect::from_min_max(pos2(rect.left(), rect.bottom() - SEARCH_HINT), rect.max);
        painter.hline((hint.left() + 16.0)..=(hint.right() - 16.0), hint.top() + 0.5, Stroke::new(1.0, theme::hairline()));
        painter.text(
            hint.center() + vec2(0.0, 1.0),
            Align2::CENTER_CENTER,
            "↑ ↓ chọn   ·   Enter mở   ·   Ctrl+Enter mở vị trí   ·   Esc đóng",
            fonts.regular(11.5),
            theme::text_faint(),
        );
    });
    out
}
