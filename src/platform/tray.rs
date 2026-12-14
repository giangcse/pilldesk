//! Biểu tượng khay hệ thống + menu chuột phải.
//!
//! Sự kiện từ khay/menu đi qua kênh (channel) về luồng giao diện, kèm `request_repaint()`
//! để đánh thức egui — ngoài lúc đó app không vẽ gì (CPU ~0% khi rảnh).

use std::sync::mpsc::{self, Receiver};

use eframe::egui;
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayCmd {
    TogglePill,
    ToggleDesktopIcons,
    AddPortal,
    OpenConfig,
    ReloadConfig,
    ToggleAutostart,
    Quit,
}

pub struct Tray {
    icon: TrayIcon,
    pill_item: MenuItem,
    desktop_icons: CheckMenuItem,
    autostart: CheckMenuItem,
    pub rx: Receiver<TrayCmd>,
}

impl Tray {
    /// Đổi chữ "Ẩn/Hiện thanh Pill" theo trạng thái hiện tại.
    pub fn set_pill_visible(&self, visible: bool) {
        self.pill_item.set_text(if visible { "Ẩn thanh Pill" } else { "Hiện thanh Pill" });
    }
    pub fn set_hide_desktop_icons(&self, hidden: bool) {
        self.desktop_icons.set_checked(hidden);
    }
    pub fn set_autostart(&self, on: bool) {
        self.autostart.set_checked(on);
    }
    pub fn set_tooltip(&self, text: &str) {
        let _ = self.icon.set_tooltip(Some(text));
    }
}

/// Phải gọi trên luồng giao diện (luồng có vòng lặp message của Windows).
pub fn create(ctx: egui::Context) -> Option<Tray> {
    let pill_item = MenuItem::new("Ẩn thanh Pill", true, None);
    let desktop_icons = CheckMenuItem::new("Ẩn icon gốc trên Desktop", true, false, None);
    let add_portal = MenuItem::new("Ghim thư mục (Folder Portal)…", true, None);
    let open_config = MenuItem::new("Mở file cấu hình", true, None);
    let reload = MenuItem::new("Nạp lại cấu hình", true, None);
    let autostart = CheckMenuItem::new("Khởi động cùng Windows", true, false, None);
    let quit = MenuItem::new("Thoát", true, None);

    let menu = Menu::new();
    menu.append_items(&[
        &pill_item,
        &desktop_icons,
        &PredefinedMenuItem::separator(),
        &add_portal,
        &open_config,
        &reload,
        &PredefinedMenuItem::separator(),
        &autostart,
        &PredefinedMenuItem::separator(),
        &quit,
    ])
    .ok()?;

    let routes: Vec<(MenuId, TrayCmd)> = vec![
        (pill_item.id().clone(), TrayCmd::TogglePill),
        (desktop_icons.id().clone(), TrayCmd::ToggleDesktopIcons),
        (add_portal.id().clone(), TrayCmd::AddPortal),
        (open_config.id().clone(), TrayCmd::OpenConfig),
        (reload.id().clone(), TrayCmd::ReloadConfig),
        (autostart.id().clone(), TrayCmd::ToggleAutostart),
        (quit.id().clone(), TrayCmd::Quit),
    ];

    let (tx, rx) = mpsc::channel();
    {
        let tx = tx.clone();
        let ctx = ctx.clone();
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
            if let Some((_, cmd)) = routes.iter().find(|(id, _)| *id == e.id) {
                let _ = tx.send(*cmd);
                ctx.request_repaint();
            }
        })));
    }
    // Nhấp chuột trái vào biểu tượng khay: ẩn/hiện thanh pill.
    TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
            let _ = tx.send(TrayCmd::TogglePill);
            ctx.request_repaint();
        }
    }));

    let icon = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_tooltip("PillDesk")
        .with_icon(make_icon())
        .build()
        .ok()?;
    Some(Tray { icon, pill_item, desktop_icons, autostart, rx })
}

/// Vẽ biểu tượng 32x32 bằng code: một viên thuốc màu hổ phách với 3 chấm "tab".
fn make_icon() -> Icon {
    const N: usize = 32;
    let mut rgba = vec![0u8; N * N * 4];
    // Khoảng cách có dấu tới viên thuốc nằm ngang (tâm 16,16; bán trục 14 x 8).
    let capsule = |x: f32, y: f32| {
        let (hx, r) = (14.0 - 8.0, 8.0);
        let dx = ((x - 16.0).abs() - hx).max(0.0);
        let dy = y - 16.0;
        (dx * dx + dy * dy).sqrt() - r
    };
    for py in 0..N {
        for px in 0..N {
            let (x, y) = (px as f32 + 0.5, py as f32 + 0.5);
            let d = capsule(x, y);
            let cover = (0.5 - d).clamp(0.0, 1.0); // khử răng cưa 1px
            if cover <= 0.0 {
                continue;
            }
            // Ba chấm sáng bên trong.
            let dot = [9.5f32, 16.0, 22.5]
                .iter()
                .map(|&cx| ((x - cx).powi(2) + (y - 16.0).powi(2)).sqrt() - 2.2)
                .fold(f32::MAX, f32::min);
            let dot_cover = (0.5 - dot).clamp(0.0, 1.0);
            let base = [0xD9 as f32, 0x77 as f32, 0x06 as f32];
            let light = [0xFE as f32, 0xF3 as f32, 0xC7 as f32];
            let i = (py * N + px) * 4;
            for c in 0..3 {
                rgba[i + c] = (base[c] + (light[c] - base[c]) * dot_cover) as u8;
            }
            rgba[i + 3] = (cover * 255.0) as u8;
        }
    }
    Icon::from_rgba(rgba, N as u32, N as u32).expect("icon 32x32 hợp lệ")
}
