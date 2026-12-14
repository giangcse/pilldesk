//! Ứng dụng: trạng thái thanh pill + popover + tìm nhanh, xử lý tương tác, co giãn cửa sổ.
//!
//! Nguyên tắc tiết kiệm CPU: egui chỉ vẽ lại khi có sự kiện (chuột, phím, khay, file đổi, màn hình
//! đổi) hoặc đang chạy hiệu ứng. Hẹn giờ (hover để mở, rời chuột để đóng) dùng `request_repaint_after`
//! đúng một lần, không có vòng lặp vẽ liên tục.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Key, Rect, ViewportCommand, pos2, vec2};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::POINT;

use crate::engine::config::{self, Config, PortalCfg};
use crate::engine::scan;
use crate::engine::search::{self, Hit};
use crate::engine::worker::Engine;
use crate::layout::{self, BAR_H, BAR_MARGIN, CARD_MARGIN, Size};
use crate::model::{Item, Model, Portal, Tab};
use crate::platform::icons::IconCache;
use crate::platform::native_input::{Nav, NativeInput};
use crate::platform::tray::{Tray, TrayCmd};
use crate::platform::window::{Shape, Window};
use crate::platform::{autostart, desktop_icons, shell, tray};
use crate::ui::island::{self, Compact};
use crate::ui::pill::{self, Slot};
use crate::ui::spring::SizeSpring;
use crate::ui::popover::{self, Action, View};
use crate::ui::search::{self as search_ui, Field, Row, SearchAction, SearchView};
use crate::ui::theme::{self, Fonts};

/// Rê chuột lên tab bao lâu thì tự mở popover.
const HOVER_OPEN: Duration = Duration::from_millis(280);
/// Popover mở bằng hover: chuột rời đi bao lâu thì tự đóng.
const HOVER_CLOSE: Duration = Duration::from_millis(450);
const SEARCH_LIMIT: usize = 60;
/// Cỡ icon trong lưới (point); icon thật được tải đúng cỡ này nhân DPI.
const ICON_PT: f32 = 40.0;
/// Chuột rời khối bao lâu thì thanh tab thu về dạng viên nhỏ.
const BAR_CLOSE: Duration = Duration::from_millis(380);
/// Thông báo "file mới trên Desktop" hiện bao lâu.
const ACTIVITY: Duration = Duration::from_secs(4);

/// Dạng hiện tại của khối island.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Compact,
    Bar,
    Card(Panel),
}

/// Độ hiện của nội dung theo thời gian kể từ khi đổi dạng: chờ khối giãn ra một chút rồi mới hiện.
fn fade(t: f32, delay: f32, dur: f32) -> f32 {
    let x = ((t - delay) / dur).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

pub fn run() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("PillDesk")
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(false)
            .with_always_on_top()
            .with_taskbar(false)
            .with_inner_size([640.0, 200.0]),
        ..Default::default()
    };
    eframe::run_native("PillDesk", options, Box::new(|cc| Ok(Box::new(PillApp::new(cc)))))
}

/// Bảng đang mở dưới thanh pill.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Panel {
    Tab(Tab),
    Search,
}

impl Panel {
    fn slot(self) -> Slot {
        match self {
            Panel::Tab(t) => Slot::Tab(t),
            Panel::Search => Slot::Search,
        }
    }
}

/// Một cấp thư mục con đang xem trong popover.
struct Crumb {
    name: String,
    path: PathBuf,
    items: Vec<Item>,
    error: bool,
}

#[derive(Default)]
struct SearchState {
    text: String,
    hits: Vec<Hit>,
    selected: usize,
    scroll: bool,
    /// Dữ liệu vừa đổi: tính lại kết quả.
    dirty: bool,
}

/// Lệnh trong menu chuột phải.
mod cmd {
    pub const OPEN: u32 = 1;
    pub const REVEAL: u32 = 2;
    pub const COPY_PATH: u32 = 3;
    pub const BROWSE: u32 = 4;
    pub const PIN: u32 = 5;
    pub const UNPIN: u32 = 6;
}

struct PillApp {
    cfg: Config,
    engine: Engine,
    model: Model,
    fonts: Fonts,
    window: Option<Window>,
    input: Option<NativeInput>,
    icons: IconCache,
    tray: Option<Tray>,
    visible: bool,

    open: Option<Panel>,
    /// Bảng được "ghim" (do bấm chuột): chỉ đóng khi bấm ra ngoài hoặc Esc.
    /// Không ghim (mở do hover): tự đóng khi chuột rời đi.
    pinned: bool,
    hover_since: Option<(Tab, Instant)>,
    pointer_left_at: Option<Instant>,
    was_active: bool,
    crumbs: Vec<Crumb>,
    search: SearchState,

    /// Kích thước khối đang hiện (chạy theo lò xo tới kích thước đích).
    size: SizeSpring,
    last_frame: Option<Instant>,
    /// Khối đang giãn thành thanh tab (do rê chuột vào).
    bar_open: bool,
    /// Thời điểm bắt đầu rời khỏi khối trước khi tự ẩn.
    auto_hide_at: Option<Instant>,
    auto_hidden: bool,
    mode: Mode,
    /// Thời gian kể từ khi nội dung tương ứng xuất hiện (cho hiệu ứng hiện dần).
    row_t: f32,
    body_t: f32,
    compact_t: f32,
    /// Vị trí khối ở khung hình trước (toạ độ cửa sổ) — để biết chuột có đang ở trên khối.
    last_island: Rect,
    /// File vừa xuất hiện trên Desktop + lúc hết hiện thông báo.
    activity: Option<(Item, Instant)>,

    /// PillDesk đã ẩn icon Desktop gốc => thoát thì hiện lại.
    we_hid_icons: bool,
    /// Chưa tìm thấy Desktop (Explorer đang khởi động): thử ẩn icon lại lúc này.
    icons_retry_at: Option<Instant>,
    status: Option<String>,
}

/// Đánh dấu "PillDesk đang giữ icon Desktop ẩn" — còn lại sau khi app bị tắt ngang
/// (tắt máy, Task Manager) để lần chạy sau biết mà hiện lại khi thoát.
fn hidden_flag() -> PathBuf {
    config::path().with_file_name("icons-hidden.flag")
}

impl PillApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        shell::init_com();
        let ctx = cc.egui_ctx.clone();
        let fonts = theme::install_fonts(&ctx);
        theme::apply_style(&ctx);

        let hwnd = match cc.window_handle().map(|h| h.as_raw()) {
            Ok(RawWindowHandle::Win32(h)) => Some(h.hwnd.get()),
            _ => None,
        };
        let window = hwnd.map(|h| Window::new(h, ctx.clone()));
        let input = hwnd.and_then(|h| NativeInput::create(h, ctx.clone()));
        let tray = tray::create(ctx.clone());

        let (cfg, cfg_error) = config::load();
        let desktop = shell::desktop_dirs();
        // Quét lần đầu ngay tại đây (vài ms) để khung hình đầu tiên đã có dữ liệu thật.
        let model = scan::build_model(&cfg, &desktop);
        let wake_ctx = ctx.clone();
        let engine = Engine::start(cfg.clone(), desktop, Arc::new(move || wake_ctx.request_repaint()));

        let mut app = Self {
            cfg,
            engine,
            model,
            fonts,
            input,
            icons: IconCache::new(ctx.clone()),
            tray,
            visible: true,
            open: None,
            pinned: false,
            hover_since: None,
            pointer_left_at: None,
            was_active: false,
            crumbs: Vec::new(),
            search: SearchState::default(),
            size: SizeSpring::new(layout::compact(150.0)),
            last_frame: None,
            bar_open: false,
            auto_hide_at: None,
            auto_hidden: true,
            mode: Mode::Compact,
            row_t: 0.0,
            body_t: 0.0,
            compact_t: 0.0,
            last_island: Rect::NOTHING,
            activity: None,
            we_hid_icons: hidden_flag().exists(),
            icons_retry_at: None,
            status: cfg_error,
            window,
        };
        if let Some(t) = &app.tray {
            t.set_hide_desktop_icons(app.cfg.hide_desktop_icons);
            t.set_autostart(autostart::is_enabled());
        }
        app.apply_desktop_icons();
        app.update_tooltip();
        app
    }

    fn update_tooltip(&self) {
        let Some(t) = &self.tray else { return };
        let mut tip = String::from("PillDesk");
        if self.window.as_ref().is_some_and(|w| w.hotkey_ok) {
            tip.push_str(" — Alt+Space: tìm nhanh");
        } else {
            tip.push_str(" — Alt+Space đang bị app khác dùng");
        }
        if let Some(s) = &self.status {
            tip.push('\n');
            tip.push_str(s);
        }
        t.set_tooltip(&tip);
    }

    // ---------- Icon Desktop gốc ----------

    fn apply_desktop_icons(&mut self) {
        if self.cfg.hide_desktop_icons {
            match desktop_icons::visible() {
                Some(true) => {
                    if desktop_icons::set_visible(false) {
                        self.we_hid_icons = true;
                        let _ = std::fs::write(hidden_flag(), b"1");
                    }
                }
                Some(false) => {}
                None => self.icons_retry_at = Some(Instant::now() + Duration::from_secs(3)),
            }
        } else {
            self.restore_desktop_icons();
        }
    }

    fn restore_desktop_icons(&mut self) {
        if self.we_hid_icons && desktop_icons::set_visible(true) {
            self.we_hid_icons = false;
            let _ = std::fs::remove_file(hidden_flag());
        }
    }

    // ---------- Cấu hình ----------

    fn save_and_reload(&mut self) {
        if let Err(e) = config::save(&self.cfg) {
            self.status = Some(format!("Không lưu được cấu hình: {e}"));
            self.update_tooltip();
        }
        self.engine.reload(self.cfg.clone());
    }

    fn reload_config(&mut self) {
        let (cfg, err) = config::load();
        self.cfg = cfg;
        self.status = err;
        self.engine.reload(self.cfg.clone());
        if let Some(t) = &self.tray {
            t.set_hide_desktop_icons(self.cfg.hide_desktop_icons);
        }
        self.apply_desktop_icons();
        self.update_tooltip();
    }

    fn add_portal(&mut self, path: PathBuf) {
        let exists = self.cfg.portals.iter().any(|p| p.path.as_os_str().eq_ignore_ascii_case(path.as_os_str()));
        if exists {
            return;
        }
        let pc = PortalCfg { name: None, path: path.clone() };
        // Hiện ngay trên thanh pill; luồng nền sẽ gửi bản đầy đủ ngay sau.
        let read = scan::read_dir(&path, self.cfg.sort);
        self.model.portals.push(Portal {
            name: pc.display_name(),
            path,
            available: read.is_ok(),
            items: read.unwrap_or_default(),
        });
        self.cfg.portals.push(pc);
        self.save_and_reload();
    }

    fn pick_and_add_portal(&mut self) {
        let Some(hwnd) = self.window.as_ref().map(|w| w.hwnd()) else { return };
        self.close_panel();
        if let Some(path) = shell::pick_folder(hwnd) {
            self.add_portal(path);
        }
    }

    fn unpin(&mut self, i: usize) {
        if i < self.cfg.portals.len() {
            self.cfg.portals.remove(i);
            if i < self.model.portals.len() {
                self.model.portals.remove(i);
            }
            self.close_panel();
            self.save_and_reload();
        }
    }

    // ---------- Bảng (popover / tìm nhanh) ----------

    fn close_panel(&mut self) {
        if self.open == Some(Panel::Search)
            && let Some(input) = &self.input
        {
            input.release();
        }
        self.open = None;
        self.pinned = false;
        self.hover_since = None;
        self.pointer_left_at = None;
        self.crumbs.clear();
        // Chuột vẫn trên khối thì khung hình sau tự giãn lại thành thanh tab.
        self.bar_open = false;
        self.auto_hide_at = None;
    }

    fn open_tab(&mut self, t: Tab, pinned: bool) {
        if self.open != Some(Panel::Tab(t)) {
            self.crumbs.clear();
        }
        if self.open == Some(Panel::Search)
            && let Some(input) = &self.input
        {
            input.release();
        }
        self.open = Some(Panel::Tab(t));
        self.pinned = pinned;
        self.hover_since = None;
        // Portal đang mất kết nối: thử đọc lại ngay (ổ đĩa có thể vừa được cắm vào).
        if let Tab::Portal(i) = t
            && self.model.portals.get(i).is_some_and(|p| !p.available)
        {
            self.engine.rescan();
        }
    }

    fn open_search(&mut self) {
        self.crumbs.clear();
        self.open = Some(Panel::Search);
        self.pinned = true;
        self.search.dirty = true;
        if let Some(w) = &self.window {
            w.bring_to_front();
        }
        if let Some(input) = &self.input {
            input.select_all(); // gõ đè lên từ khoá cũ, giống Spotlight
            input.focus();
        }
    }

    fn set_visible(&mut self, ctx: &egui::Context, visible: bool) {
        self.visible = visible;
        self.auto_hidden = !visible;
        self.auto_hide_at = None;
        self.close_panel();
        ctx.send_viewport_cmd(ViewportCommand::Visible(visible));
        if let Some(t) = &self.tray {
            t.set_pill_visible(visible);
        }
    }

    fn browse(&mut self, path: PathBuf) {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let (items, error) = match scan::read_dir(&path, self.cfg.sort) {
            Ok(items) => (items, false),
            Err(_) => (Vec::new(), true),
        };
        self.crumbs.push(Crumb { name, path, items, error });
        self.pinned = true;
    }

    fn open_path(&mut self, path: &Path) {
        shell::open(path);
        self.close_panel();
    }

    fn screen_point(&self, ctx: &egui::Context) -> POINT {
        let ppp = ctx.pixels_per_point();
        let pos = ctx.input(|i| i.pointer.interact_pos()).unwrap_or_default();
        let [x, y, ..] = self.window.as_ref().and_then(|w| w.bounds()).unwrap_or([0; 4]);
        POINT { x: x + (pos.x * ppp) as i32, y: y + (pos.y * ppp) as i32 }
    }

    /// Menu chuột phải gốc của Windows cho một file / thư mục.
    fn item_menu(&mut self, ctx: &egui::Context, path: PathBuf, allow_browse: bool) {
        let Some(hwnd) = self.window.as_ref().map(|w| w.hwnd()) else { return };
        let is_dir = path.is_dir();
        // Đã ghim rồi, hoặc chính là thư mục Desktop: không hiện "Ghim lên thanh Pill".
        let pinned = self.cfg.portals.iter().any(|p| p.path == path) || self.model.desktop_dirs.contains(&path);
        let mut entries: Vec<shell::MenuEntry> = Vec::new();
        if is_dir {
            if allow_browse {
                entries.push((cmd::BROWSE, "Xem bên trong"));
            }
            entries.push((cmd::OPEN, "Mở trong Explorer"));
            if !pinned {
                entries.push((cmd::PIN, "Ghim lên thanh Pill"));
            }
        } else {
            entries.push((cmd::OPEN, "Mở"));
            entries.push((cmd::REVEAL, "Mở vị trí file"));
        }
        entries.push((0, ""));
        entries.push((cmd::COPY_PATH, "Sao chép đường dẫn"));
        let at = self.screen_point(ctx);
        match shell::popup_menu(hwnd, at, &entries) {
            Some(cmd::OPEN) => self.open_path(&path),
            Some(cmd::REVEAL) => {
                shell::reveal(&path);
                self.close_panel();
            }
            Some(cmd::BROWSE) => self.browse(path),
            Some(cmd::PIN) => self.add_portal(path),
            Some(cmd::COPY_PATH) => {
                shell::copy_text(hwnd, &path.to_string_lossy());
            }
            _ => {}
        }
    }

    /// Menu chuột phải trên một tab Portal của thanh pill.
    fn portal_menu(&mut self, ctx: &egui::Context, i: usize) {
        let Some(hwnd) = self.window.as_ref().map(|w| w.hwnd()) else { return };
        let Some(path) = self.model.portals.get(i).map(|p| p.path.clone()) else { return };
        let entries = [(cmd::OPEN, "Mở trong Explorer"), (cmd::COPY_PATH, "Sao chép đường dẫn"), (0, ""), (cmd::UNPIN, "Bỏ ghim")];
        let at = self.screen_point(ctx);
        match shell::popup_menu(hwnd, at, &entries) {
            Some(cmd::OPEN) => self.open_path(&path),
            Some(cmd::COPY_PATH) => {
                shell::copy_text(hwnd, &path.to_string_lossy());
            }
            Some(cmd::UNPIN) => self.unpin(i),
            _ => {}
        }
    }

    fn run_action(&mut self, ctx: &egui::Context, action: Action) {
        match action {
            Action::Open(path) => self.open_path(&path),
            Action::Browse(path) => self.browse(path),
            Action::Back(n) => {
                let keep = self.crumbs.len().saturating_sub(n);
                self.crumbs.truncate(keep);
            }
            Action::ContextMenu(path) => self.item_menu(ctx, path, true),
            Action::OpenFolder(path) => self.open_path(&path),
            Action::CycleSort => {
                self.cfg.sort = self.cfg.sort.next();
                for c in &mut self.crumbs {
                    scan::sort_items(&mut c.items, self.cfg.sort);
                }
                for g in &mut self.model.groups {
                    scan::sort_items(&mut g.items, self.cfg.sort);
                }
                for p in &mut self.model.portals {
                    scan::sort_items(&mut p.items, self.cfg.sort);
                }
                self.save_and_reload();
            }
            Action::Unpin(i) => self.unpin(i),
        }
    }

    // ---------- Tìm nhanh ----------

    /// Đọc ô nhập + phím điều hướng; tính lại kết quả khi từ khoá đổi.
    fn update_search(&mut self, ctx: &egui::Context) -> Field {
        let Some(input) = &self.input else { return Field::default() };
        let active = input.is_foreground();
        if active && !input.has_focus() {
            input.focus();
        }
        let st = input.state();
        if st.text != self.search.text || self.search.dirty {
            self.search.text = st.text.clone();
            self.search.hits = search::search(&self.model, &self.search.text, SEARCH_LIMIT);
            self.search.selected = 0;
            self.search.scroll = true;
            self.search.dirty = false;
        }
        let n = self.search.hits.len();
        for key in input.take_keys() {
            let sel = &mut self.search.selected;
            match key {
                Nav::Up => *sel = sel.saturating_sub(1),
                Nav::Down => *sel = (*sel + 1).min(n.saturating_sub(1)),
                Nav::PageUp => *sel = sel.saturating_sub(6),
                Nav::PageDown => *sel = (*sel + 6).min(n.saturating_sub(1)),
                Nav::Enter | Nav::CtrlEnter => {
                    if let Some(path) = self.hit_path(self.search.selected) {
                        if key == Nav::CtrlEnter {
                            shell::reveal(&path);
                        } else {
                            shell::open(&path);
                        }
                        self.close_panel();
                    }
                    break;
                }
                Nav::Escape => {
                    self.close_panel();
                    break;
                }
            }
            self.search.scroll = true;
        }
        ctx.request_repaint_after(Duration::from_secs(1)); // phòng khi bộ gõ đổi chữ mà không báo
        Field { text: st.text, sel: st.sel, composition: st.composition, focused: active }
    }

    fn hit_path(&self, i: usize) -> Option<PathBuf> {
        let hit = self.search.hits.get(i)?;
        self.model.searchable().nth(hit.index).map(|(item, _)| item.path.clone())
    }

    // ---------- Tương tác thanh pill ----------

    fn handle_pill(&mut self, ctx: &egui::Context, out: &pill::PillOutput) {
        let now = Instant::now();
        match out.clicked {
            Some(Slot::Tab(t)) => {
                if self.open == Some(Panel::Tab(t)) && self.pinned {
                    self.close_panel();
                } else {
                    self.open_tab(t, true);
                }
                return;
            }
            Some(Slot::Search) => {
                if self.open == Some(Panel::Search) {
                    self.close_panel();
                } else {
                    self.open_search();
                }
                return;
            }
            Some(Slot::AddPortal) => {
                self.pick_and_add_portal();
                return;
            }
            _ => {}
        }
        match out.secondary {
            Some(Slot::Tab(Tab::Portal(i))) => {
                self.portal_menu(ctx, i);
                return;
            }
            Some(Slot::Tab(Tab::Group(_))) => {
                if let Some(d) = self.model.desktop_dirs.first().cloned() {
                    self.item_menu(ctx, d, false);
                }
                return;
            }
            _ => {}
        }
        match out.hovered {
            Some(Slot::Tab(t)) => match self.open {
                // Đang mở popover: rê sang tab khác là đổi ngay (giống thanh menu).
                Some(Panel::Tab(cur)) => {
                    if cur != t {
                        let pinned = self.pinned;
                        self.open_tab(t, pinned);
                    }
                }
                // Đang gõ tìm kiếm: không tự đổi.
                Some(Panel::Search) => {}
                None => {
                    let since = match self.hover_since {
                        Some((tab, at)) if tab == t => at,
                        _ => {
                            self.hover_since = Some((t, now));
                            now
                        }
                    };
                    let waited = now - since;
                    if waited >= HOVER_OPEN {
                        self.open_tab(t, false);
                    } else {
                        ctx.request_repaint_after(HOVER_OPEN - waited);
                    }
                }
            },
            _ => self.hover_since = None,
        }
    }

    /// Popover mở do hover: chuột rời khỏi pill + popover một lúc thì đóng.
    fn handle_hover_close(&mut self, ctx: &egui::Context) {
        if self.open.is_none() || self.pinned {
            self.pointer_left_at = None;
            return;
        }
        let inside = ctx.input(|i| i.pointer.hover_pos()).is_some();
        if inside {
            self.pointer_left_at = None;
            return;
        }
        let now = Instant::now();
        let left = *self.pointer_left_at.get_or_insert(now);
        let waited = now - left;
        if waited >= HOVER_CLOSE {
            self.close_panel();
        } else {
            ctx.request_repaint_after(HOVER_CLOSE - waited);
        }
    }

    /// Thân thẻ: lưới của tab đang mở, hoặc bảng tìm nhanh.
    fn paint_body(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, panel: Panel, body: Rect, alpha: f32, field: Field) {
        let fonts = self.fonts;
        let ppp = ctx.pixels_per_point();
        match panel {
            Panel::Tab(tab) => {
                let (items, folder, empty) = match self.crumbs.last() {
                    Some(c) => (
                        c.items.as_slice(),
                        Some(c.path.clone()),
                        if c.error { "Không mở được thư mục này" } else { "Thư mục trống" },
                    ),
                    None => match tab {
                        Tab::Group(_) => (self.model.items(tab), self.model.desktop_dirs.first().cloned(), "Trống"),
                        Tab::Portal(i) => {
                            let p = &self.model.portals[i];
                            let empty = if p.available { "Thư mục trống" } else { "Không truy cập được (ổ đĩa đã rút ra?)" };
                            (p.items.as_slice(), Some(p.path.clone()), empty)
                        }
                    },
                };
                let mut trail = vec![self.model.title(tab)];
                trail.extend(self.crumbs.iter().map(|c| c.name.as_str()));
                let view = View {
                    portal: match tab {
                        Tab::Portal(i) => Some(i),
                        Tab::Group(_) => None,
                    },
                    trail,
                    items,
                    folder,
                    sort_label: self.cfg.sort.label(),
                    empty_text: empty,
                };
                let icons = &mut self.icons;
                let mut icon_fn = |item: &Item| icons.get(item);
                let pop = popover::paint(ui, body, &view, alpha, &fonts, &mut icon_fn);
                if pop.pressed_inside {
                    self.pinned = true;
                }
                if let Some(action) = pop.action {
                    self.run_action(ctx, action);
                }
            }
            Panel::Search => {
                let all: Vec<(&Item, &str)> = self.model.searchable().collect();
                let rows: Vec<Row> = self
                    .search
                    .hits
                    .iter()
                    .filter_map(|h| all.get(h.index).map(|&(item, place)| Row { item, place }))
                    .collect();
                let icons = &mut self.icons;
                let mut icon_fn = |item: &Item| icons.get(item);
                let view = SearchView { field: &field, rows: &rows, selected: self.search.selected, scroll_to_selected: self.search.scroll };
                let res = search_ui::paint(ui, body, &view, alpha, &fonts, &mut icon_fn);
                self.search.scroll = false;
                if let Some(input) = &self.input
                    && res.field_rect.is_finite()
                {
                    let r = res.field_rect;
                    input.set_ime_area((r.left() * ppp) as i32, (r.top() * ppp) as i32, (r.width() * ppp) as i32, (r.height() * ppp) as i32);
                }
                match res.action {
                    Some(SearchAction::Select(i)) => self.search.selected = i,
                    Some(SearchAction::Open(i)) => {
                        if let Some(p) = self.hit_path(i) {
                            self.open_path(&p);
                        }
                    }
                    Some(SearchAction::ContextMenu(i)) => {
                        if let Some(p) = self.hit_path(i) {
                            self.item_menu(ctx, p, false);
                        }
                    }
                    None => {}
                }
            }
        }
    }

    fn quit(&mut self, ctx: &egui::Context) {
        self.restore_desktop_icons();
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }
}

impl Drop for PillApp {
    fn drop(&mut self) {
        self.restore_desktop_icons();
    }
}

impl eframe::App for PillApp {
    /// Xoá nền về trong suốt hoàn toàn: ngoài hình viên thuốc là nhìn xuyên ra màn hình.
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.restore_desktop_icons();
    }

    /// Chạy cả khi cửa sổ đang ẩn (miễn có `request_repaint`): lệnh khay, phím tắt, dữ liệu mới.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Dữ liệu mới từ luồng quét.
        let mut changed = false;
        while let Ok(m) = self.engine.rx.try_recv() {
            // File mới trên Desktop => thông báo nhanh trên khối (như "live activity" của iPhone).
            let old: std::collections::HashSet<&Path> =
                self.model.groups.iter().flat_map(|g| g.items.iter().map(|i| i.path.as_path())).collect();
            let fresh = m.groups.iter().flat_map(|g| g.items.iter()).find(|i| !old.contains(i.path.as_path())).cloned();
            if let Some(item) = fresh {
                self.activity = Some((item, Instant::now() + ACTIVITY));
            }
            self.model = m;
            changed = true;
        }
        if changed {
            self.search.dirty = true;
            if let Some(Panel::Tab(t)) = self.open
                && !self.model.has(t)
            {
                self.close_panel();
            }
        }

        let cmds: Vec<TrayCmd> = self.tray.as_ref().map(|t| t.rx.try_iter().collect()).unwrap_or_default();
        for c in cmds {
            match c {
                TrayCmd::TogglePill => self.set_visible(ctx, !self.visible),
                TrayCmd::ToggleDesktopIcons => {
                    self.cfg.hide_desktop_icons = !self.cfg.hide_desktop_icons;
                    if let Some(t) = &self.tray {
                        t.set_hide_desktop_icons(self.cfg.hide_desktop_icons);
                    }
                    self.apply_desktop_icons();
                    self.save_and_reload();
                }
                TrayCmd::AddPortal => {
                    if !self.visible {
                        self.set_visible(ctx, true);
                    }
                    self.pick_and_add_portal();
                }
                TrayCmd::OpenConfig => {
                    let p = config::path();
                    if !p.exists() {
                        let _ = config::save(&self.cfg);
                    }
                    if !shell::open(&p) {
                        let _ = std::process::Command::new("notepad.exe").arg(&p).spawn();
                    }
                }
                TrayCmd::ReloadConfig => self.reload_config(),
                TrayCmd::ToggleAutostart => {
                    autostart::set(!autostart::is_enabled());
                    if let Some(t) = &self.tray {
                        t.set_autostart(autostart::is_enabled());
                    }
                }
                TrayCmd::Quit => self.quit(ctx),
            }
        }

        // Alt+Space: mở/đóng tìm nhanh.
        let hotkey = self.window.as_ref().is_some_and(|w| w.take_hotkey());
        if hotkey {
            if !self.visible {
                self.set_visible(ctx, true);
            }
            self.auto_hidden = false;
            self.auto_hide_at = None;
            self.bar_open = true;
            let active = self.window.as_ref().is_some_and(|w| w.is_foreground());
            if self.open == Some(Panel::Search) && active {
                self.close_panel();
            } else {
                self.open_search();
            }
        }

        // Explorer khởi động lại: ẩn icon lại sau khi Desktop được dựng xong.
        if self.window.as_ref().is_some_and(|w| w.take_explorer_restarted()) && self.cfg.hide_desktop_icons {
            self.icons_retry_at = Some(Instant::now() + Duration::from_secs(2));
        }
        if let Some(at) = self.icons_retry_at {
            let now = Instant::now();
            if now >= at {
                self.icons_retry_at = None;
                self.apply_desktop_icons();
            } else {
                ctx.request_repaint_after(at - now);
            }
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let ppp = ctx.pixels_per_point();
        self.icons.pump(&ctx, (ICON_PT * ppp).round() as u32);
        if let Some(Panel::Tab(t)) = self.open
            && !self.model.has(t)
        {
            self.close_panel();
        }

        // --- Đóng bảng: bấm ra ngoài (cửa sổ không còn ở trên cùng) khi đang ghim, hoặc Esc ---
        let active = match &self.window {
            Some(w) => w.is_foreground(),
            None => ctx.input(|i| i.viewport().focused).unwrap_or(false),
        };
        if self.was_active && !active && self.pinned {
            self.close_panel();
        }
        self.was_active = active;
        if ctx.input(|i| i.key_pressed(Key::Escape)) && self.crumbs.pop().is_none() {
            self.close_panel();
        }

        // --- Tìm nhanh: đọc ô nhập trước khi bố trí (số kết quả quyết định chiều cao) ---
        let field = if self.open == Some(Panel::Search) { Some(self.update_search(&ctx)) } else { None };

        // --- Thông báo file mới: hết giờ thì thôi ---
        let now = Instant::now();
        if let Some((_, until)) = &self.activity {
            if now >= *until {
                self.activity = None;
            } else {
                ctx.request_repaint_after(*until - now);
            }
        }

        // --- Rê vào vùng giữa mép trên để hiện khối; rời đi một lúc => tự ẩn ---
        let hover = ctx.input(|i| i.pointer.hover_pos());
        let hotspot = layout::hotspot_rect(ui.max_rect().width());
        let hotspot_rect = Rect::from_min_size(pos2(hotspot.x, hotspot.y), vec2(hotspot.w, hotspot.h));
        let over_hotspot = hover.is_some_and(|p| hotspot_rect.contains(p));
        if self.auto_hidden && over_hotspot {
            self.auto_hidden = false;
            self.bar_open = true;
            self.auto_hide_at = None;
        }
        let over_island = hover.is_some_and(|p| self.last_island.expand(4.0).contains(p));
        if over_island {
            self.bar_open = true;
        }
        if over_island || over_hotspot {
            self.auto_hide_at = None;
        } else if !self.auto_hidden && self.open.is_none() {
            let left = *self.auto_hide_at.get_or_insert(now);
            if now - left >= BAR_CLOSE {
                self.auto_hidden = true;
                self.bar_open = false;
                self.auto_hide_at = None;
            } else {
                ctx.request_repaint_after(BAR_CLOSE - (now - left));
            }
        } else {
            self.auto_hide_at = None;
        }

        // --- Dạng đích của khối và kích thước tương ứng ---
        let painter = ui.painter().clone();
        let fonts = self.fonts;
        let row = pill::measure(&painter, &self.model, &fonts);
        let mode = match self.open {
            Some(p) => Mode::Card(p),
            None if self.bar_open => Mode::Bar,
            None => Mode::Compact,
        };
        let desktop_count: usize = self.model.groups.iter().map(|g| g.items.len()).sum();
        let target = match mode {
            Mode::Compact => {
                let c = match &self.activity {
                    Some((item, _)) => Compact::Activity(item),
                    None => Compact::Summary { count: desktop_count },
                };
                layout::compact(island::compact_width(&painter, &fonts, &c))
            }
            Mode::Bar => layout::bar(row.width),
            Mode::Card(Panel::Tab(t)) => {
                let n = self.crumbs.last().map(|c| c.items.len()).unwrap_or_else(|| self.model.items(t).len());
                layout::card(row.width, layout::grid_body(row.width, n))
            }
            Mode::Card(Panel::Search) => layout::card(row.width, layout::search_body(self.search.hits.len())),
        };
        if mode != self.mode {
            let was_compact = self.mode == Mode::Compact;
            if was_compact != (mode == Mode::Compact) {
                self.row_t = 0.0;
                self.compact_t = 0.0;
            }
            if matches!(mode, Mode::Card(_)) {
                self.body_t = 0.0;
            }
            self.mode = mode;
        }

        // --- Lò xo: khối chạy dần tới kích thước đích ---
        let dt = match self.last_frame {
            // Khung hình đầu sau một lúc nghỉ: coi như 1/60 giây để không "nhảy cóc".
            Some(t) => match (now - t).as_secs_f32() {
                d if d > 0.1 => 1.0 / 60.0,
                d => d.min(1.0 / 30.0),
            },
            None => 1.0 / 60.0,
        };
        self.last_frame = Some(now);
        let settled = self.size.step(target, dt);
        self.row_t += dt;
        self.body_t += dt;
        self.compact_t += dt;
        let fading = self.row_t < 0.3 || self.body_t < 0.3 || self.compact_t < 0.3;
        if !settled || fading {
            ctx.request_repaint();
        }
        let cur = self.size.get();

        // --- Cửa sổ cố định cỡ, chỉ cắt vùng (region) theo khối ---
        let margin = |s: Size| if s.h > BAR_H + 1.0 { CARD_MARGIN } else { BAR_MARGIN };
        let (cur_r, tgt_r) = match self.window.take() {
            Some(mut win) => {
                win.take_geometry_dirty();
                let work = win.work_area();
                let work_w = (work.right - work.left) as f32 / ppp;
                let (ww, wh) = layout::window_size(work_w, row.width);
                let px = |v: f32| (v * ppp).round() as i32;
                let bounds = [work.left + px((work_w - ww) / 2.0), work.top, px(ww), px(wh)];
                let cur_r = layout::island_rect(ww, cur);
                let tgt_r = layout::island_rect(ww, target);
                let shape = |r: layout::Rect, radius: f32, m: f32| {
                    let e = r.expand(m);
                    Shape { x: px(e.x), y: px(e.y), w: px(e.w), h: px(e.h), radius: px(radius + m) }
                };
                // Đang chạy hiệu ứng: vùng cắt gồm cả dạng hiện tại lẫn dạng đích, để không xén mất khối.
                let shapes = if self.auto_hidden {
                    let hot = layout::hotspot_rect(ww);
                    vec![Shape {
                        x: px(hot.x),
                        y: px(hot.y),
                        w: px(hot.w),
                        h: px(hot.h),
                        radius: px(hot.h / 2.0),
                    }]
                } else {
                    let mut visible_shapes = vec![shape(tgt_r, target.r, margin(target))];
                    if !settled {
                        visible_shapes.push(shape(cur_r, cur.r, margin(cur).max(margin(target))));
                    }
                    visible_shapes
                };
                if win.apply(bounds, &shapes) {
                    ctx.request_repaint();
                }
                self.window = Some(win);
                (cur_r, tgt_r)
            }
            None => {
                let ww = ui.max_rect().width();
                (layout::island_rect(ww, cur), layout::island_rect(ww, target))
            }
        };
        let to_egui = |r: layout::Rect| Rect::from_min_size(pos2(r.x, r.y), vec2(r.w, r.h));
        let isl = to_egui(cur_r);
        self.last_island = isl;

        // Bấm vào lề trong suốt quanh khối cũng tính là bấm ra ngoài.
        let press = ctx.input(|i| if i.pointer.primary_pressed() { i.pointer.interact_pos() } else { None });
        if let Some(p) = press
            && !isl.expand(2.0).contains(p)
            && !to_egui(tgt_r).contains(p)
            && self.open.is_some()
        {
            self.close_panel();
            ctx.request_repaint();
        }

        // --- Vẽ khối ---
        if !self.auto_hidden {
            let shadow = if cur.h > BAR_H + 1.0 { 14.0 } else { 6.0 };
            island::background(&painter, isl, cur.r, shadow);
            // Nội dung bị xén theo khối hiện tại: khối giãn tới đâu, nội dung lộ ra tới đó.
            ui.set_clip_rect(isl.shrink(1.0).intersect(ui.clip_rect()));

            match self.mode {
                Mode::Compact => {
                    self.hover_since = None;
                    let c = match &self.activity {
                        Some((item, _)) => Compact::Activity(item),
                        None => Compact::Summary { count: desktop_count },
                    };
                    let icons = &mut self.icons;
                    let mut icon_fn = |item: &Item| icons.get(item);
                    let alpha = fade(self.compact_t, 0.04, 0.14);
                    ui.scope(|ui| {
                        ui.multiply_opacity(alpha);
                        island::paint_compact(ui, isl, &c, &fonts, &mut icon_fn);
                    });
                    // Bấm vào viên nhỏ (màn hình cảm ứng, không có hover) cũng giãn ra.
                    if ui.interact(isl, egui::Id::unique("pilldesk-compact"), egui::Sense::click()).clicked() {
                        self.bar_open = true;
                    }
                }
                Mode::Bar | Mode::Card(_) => {
                    let row_rect = Rect::from_min_size(pos2(isl.center().x - row.width / 2.0, isl.top()), vec2(row.width, BAR_H));
                    let alpha = fade(self.row_t, 0.05, 0.16);
                    let active = self.open.map(Panel::slot);
                    let out = ui
                        .scope(|ui| {
                            ui.multiply_opacity(alpha);
                            pill::paint(ui, row_rect, &row, active, &fonts)
                        })
                        .inner;
                    self.handle_pill(&ctx, &out);
                    if let Mode::Card(panel) = self.mode
                        && self.open == Some(panel)
                    {
                        let body = Rect::from_min_size(
                            pos2(isl.center().x - target.w / 2.0, isl.top() + BAR_H),
                            vec2(target.w, (target.h - BAR_H).max(0.0)),
                        );
                        let alpha = fade(self.body_t, 0.07, 0.18);
                        self.paint_body(ui, &ctx, panel, body, alpha, field.unwrap_or_default());
                    }
                }
            }
            self.handle_hover_close(&ctx);
        }
    }
}
