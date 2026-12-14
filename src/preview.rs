//! Bản xem trước cho máy không phải Windows: vẽ đúng giao diện egui của khối "Dynamic Island"
//! lên một hình nền giả (có cửa sổ ứng dụng giả phía sau), để kiểm tra giao diện mà không cần Windows.
//!
//! Biến môi trường:
//!   PILLDESK_OPEN=  (trống) viên thu gọn; `bar` thanh tab; `act` thông báo file mới;
//!                   `0..n` thẻ của tab thứ n; `s:từ khoá` bảng tìm nhanh.
//!   PILLDESK_DESKTOP=<thư mục>  dùng dữ liệu thật: quét thư mục này như Desktop (kèm các Portal
//!   trong config.toml), tự cập nhật khi file thay đổi. Không đặt = dữ liệu mẫu.
//!   PILLDESK_ANIM=1  chạy hiệu ứng lò xo từ viên thu gọn (để chụp ảnh giữa chừng).

use eframe::egui::{self, Color32, Rect, pos2, vec2};

use crate::engine::search;
use crate::layout::{self, BAR_H};
use crate::model::{Item, Model, Tab};
use crate::ui::island::{self, Compact};
use crate::ui::pill::{self, Slot};
use crate::ui::popover::{self, View};
use crate::ui::search::{self as search_ui, Field, Row, SearchView};
use crate::ui::spring::SizeSpring;
use crate::ui::theme::{self, Fonts};

const W: usize = 1280;
const H: usize = 720;

pub struct Image {
    pub w: usize,
    pub h: usize,
    pub rgba: Vec<u8>,
}

pub fn run() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("PillDesk preview")
            .with_decorations(false)
            .with_inner_size([W as f32, H as f32]),
        ..Default::default()
    };
    eframe::run_native("PillDesk preview", options, Box::new(|cc| Ok(Box::new(Preview::new(cc)))))
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Compact,
    Activity,
    Bar,
    Card(Slot),
}

struct Preview {
    model: Model,
    fonts: Fonts,
    wall_tex: egui::TextureHandle,
    mode: Mode,
    query: String,
    engine: Option<crate::engine::worker::Engine>,
    spring: Option<SizeSpring>,
}

impl Preview {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = cc.egui_ctx.clone();
        let fonts = theme::install_fonts(&ctx);
        theme::apply_style(&ctx);
        let (model, engine) = match std::env::var_os("PILLDESK_DESKTOP") {
            Some(dir) => {
                let (cfg, _) = crate::engine::config::load();
                let dirs = vec![std::path::PathBuf::from(dir)];
                let model = crate::engine::scan::build_model(&cfg, &dirs);
                let wake = ctx.clone();
                let engine = crate::engine::worker::Engine::start(cfg, dirs, std::sync::Arc::new(move || wake.request_repaint()));
                (model, Some(engine))
            }
            None => (crate::demo::model(), None),
        };
        let tabs: Vec<Tab> = (0..model.groups.len())
            .map(Tab::Group)
            .filter(|t| model.has(*t))
            .chain((0..model.portals.len()).map(Tab::Portal))
            .collect();
        let env = std::env::var("PILLDESK_OPEN").unwrap_or_default();
        let (mode, query) = match env.as_str() {
            "" | "none" => (Mode::Compact, String::new()),
            "bar" => (Mode::Bar, String::new()),
            "act" => (Mode::Activity, String::new()),
            e => match e.strip_prefix("s:") {
                Some(q) => (Mode::Card(Slot::Search), q.to_owned()),
                None => (e.parse::<usize>().ok().and_then(|i| tabs.get(i).copied()).map(|t| Mode::Card(Slot::Tab(t))).unwrap_or(Mode::Compact), String::new()),
            },
        };
        let wall = wallpaper();
        let wall_tex = ctx.load_texture("wall", egui::ColorImage::from_rgba_unmultiplied([wall.w, wall.h], &wall.rgba), egui::TextureOptions::LINEAR);
        let spring = std::env::var_os("PILLDESK_ANIM").map(|_| SizeSpring::new(layout::compact(150.0)));
        Self { model, fonts, wall_tex, mode, query, engine, spring }
    }
}

/// Hình nền giả kiểu Windows 11 (dải màu + đốm sáng) với hai cửa sổ ứng dụng phía trước:
/// một cửa sổ sáng (Explorer) và một cửa sổ tối (trình soạn mã), để thử độ rõ chữ trên nền rối.
fn wallpaper() -> Image {
    let mut rgba = vec![0u8; W * H * 4];
    let blobs = [(0.25f32, 0.35f32, 0.35f32, [40.0f32, 120.0, 255.0]), (0.78, 0.25, 0.3, [255.0, 140.0, 60.0]), (0.6, 0.85, 0.4, [150.0, 60.0, 220.0])];
    for y in 0..H {
        for x in 0..W {
            let (u, v) = (x as f32 / W as f32, y as f32 / H as f32);
            let mut c = [18.0 + 30.0 * v, 30.0 + 20.0 * u, 70.0 + 40.0 * (1.0 - v)];
            for (bx, by, br, col) in blobs {
                let d = ((u - bx).powi(2) + ((v - by) * 0.6).powi(2)).sqrt() / br;
                let k = (1.0 - d).clamp(0.0, 1.0).powi(2);
                for i in 0..3 {
                    c[i] += col[i] * k;
                }
            }
            let i = (y * W + x) * 4;
            for k in 0..3 {
                rgba[i + k] = c[k].min(255.0) as u8;
            }
            rgba[i + 3] = 255;
        }
    }
    let mut fill = |x0: usize, y0: usize, x1: usize, y1: usize, c: [u8; 3]| {
        for y in y0..y1.min(H) {
            for x in x0..x1.min(W) {
                let i = (y * W + x) * 4;
                rgba[i..i + 3].copy_from_slice(&c);
            }
        }
    };
    // Cửa sổ sáng (Explorer): thanh tiêu đề, thanh bên, các dòng tên file.
    fill(120, 40, 700, 640, [249, 249, 249]);
    fill(120, 40, 700, 80, [232, 232, 236]);
    fill(120, 80, 280, 640, [240, 240, 243]);
    for k in 0..14 {
        let y = 100 + k * 36;
        fill(300, y, 320, y + 18, [255, 196, 60]);
        fill(332, y + 4, 332 + 120 + (k * 37) % 180, y + 14, [60, 60, 66]);
        fill(140, y + 4, 140 + 60 + (k * 23) % 70, y + 12, [150, 150, 158]);
    }
    // Cửa sổ tối (trình soạn mã) với các dòng mã nhiều màu.
    fill(760, 20, 1220, 560, [30, 30, 34]);
    fill(760, 20, 1220, 56, [44, 44, 50]);
    let colors = [[86, 156, 214], [206, 145, 120], [220, 220, 170], [156, 220, 254], [106, 153, 85]];
    for k in 0..22 {
        let y = 72 + k * 21;
        let x = 790 + (k % 4) * 18;
        fill(x, y, x + 40 + (k * 53) % 260, y + 9, colors[k % colors.len()]);
    }
    Image { w: W, h: H, rgba }
}

impl eframe::App for Preview {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if let Some(e) = &self.engine {
            while let Ok(m) = e.rx.try_recv() {
                self.model = m;
            }
        }
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(W as f32, H as f32));
        ui.painter().image(self.wall_tex.id(), screen, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);

        let painter = ui.painter().clone();
        let fonts = self.fonts;
        let row = pill::measure(&painter, &self.model, &fonts);
        let all: Vec<(&Item, &str)> = self.model.searchable().collect();
        let hits = search::search(&self.model, &self.query, 50);
        let count: usize = self.model.groups.iter().map(|g| g.items.len()).sum();
        let act_item = all.iter().find(|(i, _)| !i.is_dir()).map(|(i, _)| *i);
        let compact = match (self.mode, act_item) {
            (Mode::Activity, Some(item)) => Compact::Activity(item),
            _ => Compact::Summary { count },
        };
        let target = match self.mode {
            Mode::Compact | Mode::Activity => layout::compact(island::compact_width(&painter, &fonts, &compact)),
            Mode::Bar => layout::bar(row.width),
            Mode::Card(Slot::Tab(t)) => layout::card(row.width, layout::grid_body(row.width, self.model.items(t).len())),
            Mode::Card(_) => layout::card(row.width, layout::search_body(hits.len())),
        };
        let cur = match &mut self.spring {
            Some(s) => {
                if !s.step(target, 1.0 / 60.0) {
                    ctx.request_repaint();
                }
                s.get()
            }
            None => target,
        };
        // Ở bản xem trước, "cửa sổ" của PillDesk nằm giữa cạnh trên màn hình giả.
        let (ww, _) = layout::window_size(W as f32, row.width);
        let ox = (W as f32 - ww) / 2.0;
        let r = layout::island_rect(ww, cur);
        let isl = Rect::from_min_size(pos2(ox + r.x, r.y), vec2(r.w, r.h));
        let shadow = if cur.h > BAR_H + 1.0 { 14.0 } else { 6.0 };
        island::background(&painter, isl, cur.r, shadow);
        ui.set_clip_rect(isl.shrink(1.0));

        let mut no_icons = |_: &Item| None;
        match self.mode {
            Mode::Compact | Mode::Activity => island::paint_compact(ui, isl, &compact, &fonts, &mut no_icons),
            Mode::Bar | Mode::Card(_) => {
                let row_rect = Rect::from_min_size(pos2(isl.center().x - row.width / 2.0, isl.top()), vec2(row.width, BAR_H));
                let active = if let Mode::Card(s) = self.mode { Some(s) } else { None };
                let out = pill::paint(ui, row_rect, &row, active, &fonts);
                if let Some(slot @ (Slot::Tab(_) | Slot::Search)) = out.clicked {
                    self.mode = Mode::Card(slot);
                }
                let body = Rect::from_min_size(pos2(isl.center().x - target.w / 2.0, isl.top() + BAR_H), vec2(target.w, target.h - BAR_H));
                match self.mode {
                    Mode::Card(Slot::Tab(tab)) => {
                        let view = View {
                            portal: match tab {
                                Tab::Portal(i) => Some(i),
                                Tab::Group(_) => None,
                            },
                            trail: vec![self.model.title(tab)],
                            items: self.model.items(tab),
                            folder: Some(std::path::PathBuf::from("/demo")),
                            sort_label: "Tên",
                            empty_text: "Thư mục trống",
                        };
                        popover::paint(ui, body, &view, 1.0, &fonts, &mut no_icons);
                    }
                    Mode::Card(_) => {
                        let rows: Vec<Row> = hits.iter().map(|h| Row { item: all[h.index].0, place: all[h.index].1 }).collect();
                        let n = self.query.chars().count();
                        let field = Field { text: self.query.clone(), sel: (n, n), composition: String::new(), focused: true };
                        let view = SearchView { field: &field, rows: &rows, selected: 0, scroll_to_selected: false };
                        search_ui::paint(ui, body, &view, 1.0, &fonts, &mut no_icons);
                    }
                    _ => {}
                }
            }
        }
    }
}
