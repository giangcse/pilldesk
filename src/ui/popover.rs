//! Thân thẻ dạng lưới (nằm dưới hàng tab của khối island): tiêu đề có điều hướng thư mục con,
//! lưới 3 cột cuộn ảo, nút ở đáy. Nền đen do khối island vẽ.

use std::path::PathBuf;

use eframe::egui::{
    self, Align, Align2, Color32, Layout, Rect, Sense, Stroke, TextureId, Ui, UiBuilder, pos2, text::LayoutJob,
    text::TextWrapping, vec2,
};

use super::icons;
use super::theme::{self, Fonts};
use crate::layout::{BODY_FOOTER, BODY_HEADER, CELL_H, PAD, grid_cols, rows_for};
use crate::model::{Item, ItemKind};

const ICON: f32 = 40.0;
/// Khoảng cách từ mép trên ô tới icon.
const ICON_TOP: f32 = 10.0;

/// Hàm lấy icon thật (của Windows) cho một mục; `None` = dùng icon vẽ sẵn.
pub type IconFn<'a> = dyn FnMut(&Item) -> Option<TextureId> + 'a;

/// Việc người dùng yêu cầu từ popover; app thực hiện.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Mở file / lối tắt bằng ứng dụng mặc định.
    Open(PathBuf),
    /// Xem bên trong thư mục (ngay trong popover).
    Browse(PathBuf),
    /// Quay lại `n` cấp.
    Back(usize),
    /// Menu chuột phải cho một mục.
    ContextMenu(PathBuf),
    /// Mở thư mục đang xem trong Explorer.
    OpenFolder(PathBuf),
    CycleSort,
    Unpin(usize),
}

/// Nội dung popover đang hiển thị.
pub struct View<'a> {
    pub portal: Option<usize>,
    /// Tên tab, rồi tên các thư mục con đang xem.
    pub trail: Vec<&'a str>,
    pub items: &'a [Item],
    /// Thư mục cho nút "Mở trong Explorer".
    pub folder: Option<PathBuf>,
    pub sort_label: &'a str,
    /// Chữ hiện khi không có mục nào.
    pub empty_text: &'a str,
}

#[derive(Default)]
pub struct PopoverOutput {
    pub action: Option<Action>,
    /// Có bấm chuột vào trong popover (để "ghim" popover đang mở do hover).
    pub pressed_inside: bool,
}

/// Nút dạng viên kính nhỏ ở đáy popover. `primary`: chữ hổ phách.
fn button(ui: &mut Ui, text: &str, primary: bool, fonts: &Fonts) -> egui::Response {
    let color = if primary { theme::AMBER_TEXT } else { theme::TEXT };
    let galley = ui.painter().layout_no_wrap(text.to_owned(), fonts.semibold(12.5), color);
    let size = vec2(galley.size().x + 28.0, 30.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let p = ui.painter();
    let fill = if resp.is_pointer_button_down_on() {
        theme::pressed_fill()
    } else if resp.hovered() {
        theme::hover_fill()
    } else {
        theme::fill()
    };
    p.rect_filled(rect, rect.height() / 2.0, fill);
    p.galley(rect.center() - galley.size() / 2.0, galley, color);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// Như Explorer: lối tắt (.lnk, .url) không hiện đuôi.
pub fn display_name(item: &Item) -> &str {
    match item.name.rsplit_once('.') {
        Some((stem, ext))
            if item.kind == ItemKind::App && (ext.eq_ignore_ascii_case("lnk") || ext.eq_ignore_ascii_case("url")) =>
        {
            stem
        }
        _ => &item.name,
    }
}

/// Vẽ icon của mục: icon thật nếu đã có, không thì icon vẽ sẵn. Thư mục luôn dùng icon vẽ sẵn
/// (màu hổ phách hợp giao diện).
pub fn item_icon(ui: &Ui, item: &Item, center: egui::Pos2, size: f32, icon_fn: &mut IconFn) {
    let p = ui.painter();
    let tex = if item.kind == ItemKind::Folder { None } else { icon_fn(item) };
    match tex {
        Some(id) => {
            let r = Rect::from_center_size(center, vec2(size, size));
            p.image(id, r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        None => icons::for_item(p, item, center, size),
    }
}

/// Phần tiêu đề: icon hoặc nút quay lại, đường dẫn rút gọn, số mục bên phải.
fn header(ui: &mut Ui, rect: Rect, view: &View, fonts: &Fonts, out: &mut PopoverOutput) {
    let header = Rect::from_min_size(rect.min, vec2(rect.width(), BODY_HEADER));
    let painter = ui.painter().clone();
    let x0 = header.left() + PAD + 6.0;
    let cy = header.center().y;
    let depth = view.trail.len().saturating_sub(1);
    let mut title_x = x0 + 24.0;
    if depth > 0 {
        // Nút quay lại một cấp.
        let back = Rect::from_center_size(pos2(x0 + 8.0, cy), vec2(28.0, 28.0));
        let resp = ui.interact(back, egui::Id::unique("pilldesk-back"), Sense::click());
        if resp.hovered() {
            painter.rect_filled(back, 8.0, theme::hover_fill());
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        icons::chevron_left(&painter, back.center(), 12.0, theme::TEXT);
        if resp.clicked() {
            out.action = Some(Action::Back(1));
        }
        title_x = x0 + 30.0;
    } else if view.portal.is_some() {
        icons::pin(&painter, pos2(x0 + 7.0, cy), 13.0, theme::AMBER_TEXT);
    } else {
        icons::folder(&painter, pos2(x0 + 8.0, cy), 16.0);
    }

    // Bên phải: số mục.
    let count = format!("{} mục", view.items.len());
    let count_galley = painter.layout_no_wrap(count, fonts.regular(12.0), theme::text_weak());
    let count_x = header.right() - PAD - 6.0 - count_galley.size().x;
    painter.galley(pos2(count_x, cy - count_galley.size().y / 2.0), count_galley, theme::text_weak());

    // Đường dẫn: "Gốc › … › Thư mục hiện tại"; phần gốc (bấm để về) mờ hơn.
    let room = (count_x - 16.0 - title_x).max(40.0);
    let mut job = LayoutJob {
        wrap: TextWrapping { max_width: room, max_rows: 1, break_anywhere: true, overflow_character: Some('…') },
        ..Default::default()
    };
    let sep = egui::TextFormat::simple(fonts.regular(14.0), theme::text_faint());
    if depth > 0 {
        let root = egui::TextFormat::simple(fonts.regular(14.0), theme::text_weak());
        job.append(view.trail[0], 0.0, root.clone());
        job.append("  ›  ", 0.0, sep.clone());
        if depth > 1 {
            job.append("…", 0.0, root);
            job.append("  ›  ", 0.0, sep);
        }
    }
    let last = view.trail.last().copied().unwrap_or("");
    job.append(last, 0.0, egui::TextFormat::simple(fonts.semibold(15.0), theme::TEXT));
    let galley = painter.layout_job(job);
    let title_rect = Rect::from_min_size(pos2(title_x, cy - galley.size().y / 2.0), galley.size());
    painter.galley(title_rect.min, galley, theme::TEXT);
    if depth > 0 {
        // Bấm vào đường dẫn: về thẳng thư mục gốc của tab.
        let resp = ui.interact(title_rect, egui::Id::unique("pilldesk-trail"), Sense::click());
        if resp.clicked() {
            out.action = Some(Action::Back(depth));
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }
}

/// `rect`: phần thân thẻ (toạ độ cửa sổ). `alpha`: độ hiện của nội dung (hiệu ứng mở).
pub fn paint(ui: &mut Ui, rect: Rect, view: &View, alpha: f32, fonts: &Fonts, icon_fn: &mut IconFn) -> PopoverOutput {
    let mut out = PopoverOutput::default();
    ui.scope_builder(UiBuilder::new().max_rect(rect).layout(Layout::top_down(Align::LEFT)), |ui| {
        ui.multiply_opacity(alpha);
        let painter = ui.painter().clone();
        let bg = ui.interact(rect, egui::Id::unique("pilldesk-popover-bg"), Sense::click());
        out.pressed_inside = bg.is_pointer_button_down_on()
            || ui.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| rect.contains(p)));

        header(ui, rect, view, fonts, &mut out);
        let items = view.items;

        // --- Lưới 3 cột, cuộn ảo: chỉ dựng các hàng đang nằm trong tầm nhìn ---
        // Thẻ rộng hơn 3 cột (hàng tab dài) thì thêm cột và giãn ô cho kín bề ngang.
        let (cols, cell_w) = grid_cols(rect.width());
        let grid = Rect::from_min_max(
            pos2(rect.left() + PAD, rect.top() + BODY_HEADER),
            pos2(rect.right() - PAD, rect.bottom() - BODY_FOOTER),
        );
        if items.is_empty() {
            painter.text(grid.center(), Align2::CENTER_CENTER, view.empty_text, fonts.regular(13.0), theme::text_weak());
        }
        ui.scope_builder(UiBuilder::new().max_rect(grid).layout(Layout::top_down(Align::LEFT)), |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            // id riêng theo thư mục đang xem: đổi thư mục thì thanh cuộn về đầu.
            let scroll_id = view.trail.join("/");
            egui::ScrollArea::vertical().id_salt(scroll_id).auto_shrink([false, false]).show_rows(
                ui,
                CELL_H,
                rows_for(items.len(), cols),
                |ui, range| {
                    for row in range {
                        let (row_rect, _) = ui.allocate_exact_size(vec2(cols as f32 * cell_w, CELL_H), Sense::hover());
                        for col in 0..cols {
                            let idx = row * cols + col;
                            let Some(item) = items.get(idx) else { break };
                            let cell = Rect::from_min_size(row_rect.min + vec2(col as f32 * cell_w, 0.0), vec2(cell_w, CELL_H))
                                .shrink(3.0);
                            cell_ui(ui, cell, idx, item, fonts, icon_fn, &mut out);
                        }
                    }
                },
            );
        });

        // --- Nút ở đáy ---
        let footer = Rect::from_min_max(pos2(rect.left() + PAD, rect.bottom() - BODY_FOOTER), rect.max - vec2(PAD, 0.0));
        painter.hline(
            (footer.left() + 4.0)..=(footer.right() - 4.0),
            footer.top() + 0.5,
            Stroke::new(1.0, theme::hairline()),
        );
        ui.scope_builder(
            UiBuilder::new().max_rect(footer.shrink2(vec2(4.0, 11.0))).layout(Layout::left_to_right(Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if let Some(folder) = &view.folder {
                    let label = if view.portal.is_none() && view.trail.len() == 1 { "Mở thư mục Desktop" } else { "Mở trong Explorer" };
                    if button(ui, label, true, fonts).clicked() {
                        out.action = Some(Action::OpenFolder(folder.clone()));
                    }
                }
                if button(ui, &format!("Sắp xếp: {}", view.sort_label), false, fonts).clicked() {
                    out.action = Some(Action::CycleSort);
                }
                if let Some(i) = view.portal
                    && view.trail.len() == 1
                    && button(ui, "Bỏ ghim", false, fonts).clicked()
                {
                    out.action = Some(Action::Unpin(i));
                }
            },
        );
    });
    out
}

fn cell_ui(ui: &mut Ui, cell: Rect, idx: usize, item: &Item, fonts: &Fonts, icon_fn: &mut IconFn, out: &mut PopoverOutput) {
    let resp = ui.interact(cell, egui::Id::unique(("pilldesk-cell", idx)), Sense::click());
    let p = ui.painter().clone();
    if resp.is_pointer_button_down_on() {
        p.rect_filled(cell, 12.0, theme::pressed_fill());
    } else if resp.hovered() {
        p.rect_filled(cell, 12.0, theme::hover_fill());
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    item_icon(ui, item, pos2(cell.center().x, cell.top() + ICON_TOP + ICON / 2.0), ICON, icon_fn);
    // Tên: xuống dòng theo từ, tối đa 2 dòng, quá dài thì "…"; hover để xem đầy đủ.
    let width = cell.width() - 12.0;
    let mut job = LayoutJob::simple(display_name(item).to_owned(), fonts.regular(12.0), theme::TEXT, width);
    job.wrap = TextWrapping { max_width: width, max_rows: 2, break_anywhere: false, overflow_character: Some('…') };
    job.halign = Align::Center;
    let galley = p.layout_job(job);
    let clipped = galley.elided;
    p.galley(pos2(cell.center().x, cell.top() + ICON_TOP + ICON + 8.0), galley, theme::TEXT);
    if resp.clicked() {
        out.action = Some(if item.is_dir() { Action::Browse(item.path.clone()) } else { Action::Open(item.path.clone()) });
    } else if resp.secondary_clicked() {
        out.action = Some(Action::ContextMenu(item.path.clone()));
    }
    if clipped {
        resp.on_hover_text(&item.name);
    }
}
