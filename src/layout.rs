//! Hình học của "Dynamic Island": một khối đen duy nhất neo ở giữa cạnh trên, co giãn giữa 3 dạng:
//!   - **Thu gọn** (compact): viên nhỏ, chỉ hiện tóm tắt;
//!   - **Thanh** (bar): rê chuột vào thì giãn ngang, hiện các tab;
//!   - **Thẻ** (card): bấm tab / tìm kiếm thì phình xuống thành thẻ chứa nội dung.
//!
//! Cửa sổ có kích thước CỐ ĐỊNH (đủ chứa dạng lớn nhất) để không phải đổi cỡ mặt vẽ OpenGL khi
//! khối co giãn (đổi cỡ gây giật). Phần ngoài khối trong suốt và được cắt bỏ bằng window region
//! nên không chặn click. Toán thuần, không phụ thuộc Windows/egui; đơn vị là "point".

/// Khoảng cách từ mép trên vùng làm việc tới khối.
pub const TOP: f32 = 10.0;
/// Vùng rê chuột để hiện lại khối khi đang tự ẩn.
pub const HOTSPOT_W: f32 = 110.0;
pub const HOTSPOT_H: f32 = 8.0;
pub const COMPACT_H: f32 = 34.0;
pub const BAR_H: f32 = 44.0;
pub const CARD_R: f32 = 30.0;
/// Lề trong suốt quanh khối khi là thẻ (chỗ cho bóng đổ).
pub const CARD_MARGIN: f32 = 18.0;
/// Lề quanh viên/thanh: giữ nhỏ vì vùng này vẫn "ăn" click (khối nằm đè lên thanh tiêu đề /
/// dải tab của cửa sổ phóng to bên dưới).
pub const BAR_MARGIN: f32 = 7.0;
/// Chỗ dư cho hiệu ứng lò xo vượt đích một chút.
pub const SLACK: f32 = 1.06;
pub const EDGE: f32 = 8.0;

/// Lưới 3 cột của thẻ.
pub const COLS: usize = 3;
pub const CELL_W: f32 = 128.0;
pub const CELL_H: f32 = 98.0;
pub const PAD: f32 = 14.0;
pub const BODY_HEADER: f32 = 40.0;
pub const BODY_FOOTER: f32 = 52.0;
/// Hiện tối đa 3 hàng + một chút hàng thứ 4 để người dùng biết còn cuộn được.
pub const MAX_VISIBLE_ROWS: f32 = 3.4;

/// Bảng tìm nhanh.
pub const SEARCH_W: f32 = 440.0;
pub const SEARCH_FIELD: f32 = 56.0;
pub const SEARCH_ROW: f32 = 46.0;
pub const SEARCH_HINT: f32 = 34.0;
pub const SEARCH_MAX_ROWS: f32 = 7.0;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    #[cfg(test)]
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn expand(&self, m: f32) -> Self {
        Self::new(self.x - m, self.y - m, self.w + 2.0 * m, self.h + 2.0 * m)
    }
}

/// Kích thước + bán kính bo góc của khối.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Size {
    pub w: f32,
    pub h: f32,
    pub r: f32,
}

pub fn compact(content_w: f32) -> Size {
    Size { w: content_w.max(120.0), h: COMPACT_H, r: COMPACT_H / 2.0 }
}

pub fn bar(bar_w: f32) -> Size {
    Size { w: bar_w, h: BAR_H, r: BAR_H / 2.0 }
}

/// Thẻ = hàng tab ở trên + phần thân (lưới / tìm kiếm) bên dưới.
pub fn card(bar_w: f32, body: (f32, f32)) -> Size {
    Size { w: bar_w.max(body.0), h: BAR_H + body.1, r: CARD_R }
}

pub const GRID_W: f32 = COLS as f32 * CELL_W + 2.0 * PAD;
/// Thẻ rộng hơn 3 cột (do hàng tab dài) thì thêm cột cho kín, tối đa chừng này.
pub const MAX_COLS: usize = 6;

/// Số cột + bề rộng mỗi ô của lưới trong thẻ rộng `width` (ô giãn đều cho kín bề ngang).
pub fn grid_cols(width: f32) -> (usize, f32) {
    let inner = (width - 2.0 * PAD).max(CELL_W);
    let cols = ((inner / CELL_W).floor() as usize).clamp(COLS, MAX_COLS);
    (cols, inner / cols as f32)
}

pub fn rows_for(items: usize, cols: usize) -> usize {
    items.div_ceil(cols.max(1))
}

/// Thân thẻ dạng lưới khi hàng tab rộng `bar_w`: (rộng, cao).
pub fn grid_body(bar_w: f32, items: usize) -> (f32, f32) {
    let w = bar_w.max(GRID_W);
    let (cols, _) = grid_cols(w);
    let rows = (rows_for(items, cols).max(1) as f32).min(MAX_VISIBLE_ROWS);
    (w, BODY_HEADER + rows * CELL_H + BODY_FOOTER)
}

/// Thân thẻ tìm kiếm theo số kết quả (0 = chỉ một dòng thông báo).
pub fn search_body(results: usize) -> (f32, f32) {
    let list = if results == 0 { 64.0 } else { (results as f32).min(SEARCH_MAX_ROWS) * SEARCH_ROW + 8.0 };
    (SEARCH_W, SEARCH_FIELD + list + SEARCH_HINT)
}

/// Kích thước cửa sổ cố định: đủ chứa thẻ lớn nhất (cộng chỗ cho lò xo vượt đích và bóng đổ).
pub fn window_size(work_w: f32, bar_w: f32) -> (f32, f32) {
    let big = grid_body(0.0, usize::MAX / 2).1.max(search_body(usize::MAX / 2).1);
    let w = bar_w.max(GRID_W).max(SEARCH_W) * SLACK + 2.0 * CARD_MARGIN;
    let h = TOP + (BAR_H + big) * SLACK + CARD_MARGIN;
    (w.min(work_w).ceil(), h.ceil())
}

/// Vị trí khối trong cửa sổ: luôn canh giữa theo chiều ngang, neo ở mép trên.
pub fn island_rect(win_w: f32, s: Size) -> Rect {
    let w = s.w.min(win_w - 2.0 * EDGE);
    Rect::new((win_w - w) / 2.0, TOP, w, s.h)
}

/// Vùng tương tác trong suốt ở giữa mép trên, dùng để hiện lại khối đang tự ẩn.
pub fn hotspot_rect(win_w: f32) -> Rect {
    Rect::new((win_w - HOTSPOT_W) / 2.0, 0.0, HOTSPOT_W, HOTSPOT_H)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn island_is_centered_and_fits_window() {
        let (ww, wh) = window_size(1920.0, 700.0);
        for s in [compact(150.0), bar(700.0), card(700.0, grid_body(700.0, 50)), card(300.0, search_body(60))] {
            let r = island_rect(ww, s);
            assert!((r.x + r.w / 2.0 - ww / 2.0).abs() < 0.01);
            assert!(r.x >= 0.0 && r.right() <= ww);
            // Kể cả khi lò xo vượt đích 6%, khối vẫn nằm trong cửa sổ.
            assert!(r.y + r.h * SLACK <= wh + 0.01, "{s:?}");
        }
    }

    #[test]
    fn window_never_wider_than_screen() {
        let (ww, _) = window_size(800.0, 1500.0);
        assert!(ww <= 800.0);
        let r = island_rect(ww, bar(1500.0));
        assert!(r.x >= EDGE - 0.01 && r.right() <= ww - EDGE + 0.01);
    }

    #[test]
    fn hotspot_is_centered_at_the_top_edge() {
        let r = hotspot_rect(640.0);
        assert_eq!(r, Rect::new(265.0, 0.0, HOTSPOT_W, HOTSPOT_H));
        assert_eq!(r.y + r.h, HOTSPOT_H);
    }

    #[test]
    fn card_grows_then_scrolls() {
        let (w, h3) = grid_body(0.0, 3);
        assert_eq!(w, GRID_W);
        let (_, h9) = grid_body(0.0, 9);
        let (_, h100) = grid_body(0.0, 100);
        assert!(h9 > h3);
        assert!(h100 > h9 && h100 < h9 + CELL_H); // >9 mục: chỉ nhú thêm một phần hàng thứ 4
        assert_eq!(grid_body(0.0, 0), grid_body(0.0, 1));
        let c = card(200.0, grid_body(200.0, 4));
        assert_eq!((c.w, c.h), (GRID_W, BAR_H + grid_body(200.0, 4).1));
    }

    #[test]
    fn wide_card_gets_more_columns() {
        assert_eq!(grid_cols(GRID_W), (3, CELL_W));
        let (cols, cell) = grid_cols(620.0);
        assert_eq!(cols, 4);
        assert!((cols as f32 * cell - (620.0 - 2.0 * PAD)).abs() < 0.01);
        assert_eq!(grid_cols(5000.0).0, MAX_COLS);
        // 8 mục: 3 cột cần 3 hàng, 4 cột chỉ cần 2 hàng => thẻ thấp hơn.
        assert!(grid_body(620.0, 8).1 < grid_body(0.0, 8).1);
    }
}
