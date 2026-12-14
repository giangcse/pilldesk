//! Điều khiển cửa sổ bằng Win32:
//!   - Không hiện trên Taskbar và Alt+Tab (WS_EX_TOOLWINDOW, giữ nguyên dù winit có đổi style).
//!   - Bỏ khung 1px + bóng đổ chữ nhật mà winit tự thêm cho cửa sổ không viền.
//!   - Đặt vị trí/kích thước theo vùng làm việc của màn hình chính (pixel thật, có DPI).
//!   - Cắt cửa sổ theo hình pill + popover (window region): ngoài hình là click xuyên qua.
//!   - Nhận biết đổi độ phân giải / DPI / vị trí Taskbar để đặt lại vị trí.
//!   - Phím tắt toàn hệ thống Alt+Space (RegisterHotKey) để mở tìm nhanh.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use eframe::egui;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    CombineRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject, GetMonitorInfoW, HRGN, MONITOR_DEFAULTTOPRIMARY,
    MONITORINFO, MonitorFromPoint, RGN_OR, SetWindowRgn,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{MOD_ALT, MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey, VK_SPACE};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetWindowLongPtrW, HWND_TOPMOST, RegisterWindowMessageW, STYLESTRUCT, SWP_FRAMECHANGED, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, GetForegroundWindow, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, WM_DISPLAYCHANGE, WM_DPICHANGED,
    WM_HOTKEY, WM_NCCALCSIZE, WM_SETTINGCHANGE, WM_STYLECHANGING, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
};
use windows::core::w;

/// Đặt khi màn hình đổi (độ phân giải, DPI, Taskbar dời chỗ) => khung hình sau đặt lại vị trí.
static GEOMETRY_DIRTY: AtomicBool = AtomicBool::new(true);
static CTX: OnceLock<egui::Context> = OnceLock::new();
/// Đã bấm Alt+Space.
static HOTKEY: AtomicBool = AtomicBool::new(false);
/// Explorer vừa khởi động lại (thông điệp "TaskbarCreated").
static EXPLORER_RESTARTED: AtomicBool = AtomicBool::new(false);
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);
const HOTKEY_ID: i32 = 1;

/// Một hình trong vùng cắt: hình chữ nhật (pixel, toạ độ trong cửa sổ) + bán kính bo góc.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub radius: i32,
}

pub struct Window {
    hwnd: isize,
    last_bounds: Option<[i32; 4]>,
    last_shapes: Vec<Shape>,
    /// Đăng ký được Alt+Space không (có thể app khác, như PowerToys Run, đã giữ phím này).
    pub hotkey_ok: bool,
}

fn hwnd(v: isize) -> HWND {
    HWND(v as *mut core::ffi::c_void)
}

impl Window {
    pub fn new(handle: isize, ctx: egui::Context) -> Self {
        let _ = CTX.set(ctx);
        let h = hwnd(handle);
        unsafe {
            let _ = SetWindowSubclass(h, Some(subclass_proc), 1, 0);
            // Tool window: không có nút trên Taskbar, không xuất hiện trong Alt+Tab.
            let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
            let ex = (ex | WS_EX_TOOLWINDOW.0 as isize) & !(WS_EX_APPWINDOW.0 as isize);
            SetWindowLongPtrW(h, GWL_EXSTYLE, ex);
            // Bỏ viền 1px và bo góc 8px mặc định của Windows 11 (ta tự cắt hình).
            let none = DWMWA_COLOR_NONE;
            let _ = DwmSetWindowAttribute(h, DWMWA_BORDER_COLOR, &none as *const _ as *const _, 4);
            let corner = DWMWCP_DONOTROUND;
            let _ = DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE, &corner as *const _ as *const _, 4);
            // Áp dụng lại khung (WM_NCCALCSIZE mới => không còn khung 1px + bóng đổ).
            let _ = SetWindowPos(
                h,
                None,
                0,
                0,
                0,
                0,
                SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
        let hotkey_ok = unsafe {
            TASKBAR_CREATED.store(RegisterWindowMessageW(w!("TaskbarCreated")), Ordering::Relaxed);
            RegisterHotKey(Some(h), HOTKEY_ID, MOD_ALT | MOD_NOREPEAT, VK_SPACE.0 as u32).is_ok()
        };
        Self { hwnd: handle, last_bounds: None, last_shapes: Vec::new(), hotkey_ok }
    }

    pub fn hwnd(&self) -> HWND {
        hwnd(self.hwnd)
    }

    /// Vị trí + kích thước cửa sổ đã đặt gần nhất (pixel, toạ độ màn hình).
    pub fn bounds(&self) -> Option<[i32; 4]> {
        self.last_bounds
    }

    /// Đưa cửa sổ lên trên cùng và nhận bàn phím (sau khi bấm phím tắt).
    pub fn bring_to_front(&self) {
        unsafe {
            let _ = SetForegroundWindow(hwnd(self.hwnd));
        }
    }

    /// Cửa sổ đang ở trên cùng và nhận bàn phím? (Bàn phím có thể nằm ở ô nhập con,
    /// nên không dùng trạng thái focus của egui.)
    pub fn is_foreground(&self) -> bool {
        unsafe { GetForegroundWindow().0 as isize == self.hwnd }
    }

    pub fn take_hotkey(&self) -> bool {
        HOTKEY.swap(false, Ordering::Relaxed)
    }

    pub fn take_explorer_restarted(&self) -> bool {
        EXPLORER_RESTARTED.swap(false, Ordering::Relaxed)
    }

    /// Vùng làm việc (trừ Taskbar) của màn hình chính, tính bằng pixel thật.
    pub fn work_area(&self) -> RECT {
        unsafe {
            let mon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
            let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            if GetMonitorInfoW(mon, &mut info).as_bool() {
                info.rcWork
            } else {
                RECT { left: 0, top: 0, right: 1920, bottom: 1080 }
            }
        }
    }

    /// Có cần đặt lại vị trí do màn hình vừa đổi không (đọc xong thì xoá cờ).
    pub fn take_geometry_dirty(&mut self) -> bool {
        let dirty = GEOMETRY_DIRTY.swap(false, Ordering::Relaxed);
        if dirty {
            self.last_bounds = None;
            self.last_shapes.clear();
        }
        dirty
    }

    /// Đặt vị trí + kích thước (pixel thật, toạ độ màn hình) và vùng cắt. Chỉ gọi Win32 khi có thay đổi.
    /// Trả về true nếu cửa sổ vừa đổi kích thước (khung hình sau mới vẽ đúng cỡ).
    pub fn apply(&mut self, bounds: [i32; 4], shapes: &[Shape]) -> bool {
        let mut resized = false;
        let h = hwnd(self.hwnd);
        if self.last_bounds != Some(bounds) {
            resized = self.last_bounds.map(|b| b[2] != bounds[2] || b[3] != bounds[3]).unwrap_or(true);
            let [x, y, w, hh] = bounds;
            unsafe {
                // Một lần gọi cho cả vị trí lẫn kích thước => không bị giật khi mở/đóng popover.
                let _ = SetWindowPos(h, Some(HWND_TOPMOST), x, y, w, hh, SWP_NOACTIVATE);
            }
            self.last_bounds = Some(bounds);
        }
        if self.last_shapes != shapes {
            unsafe {
                let region = build_region(shapes);
                // Hệ thống giữ region (không tự xoá); true => vẽ lại.
                SetWindowRgn(h, Some(region), true);
            }
            self.last_shapes = shapes.to_vec();
        }
        resized
    }
}

/// Gộp các hình bo góc thành một region.
unsafe fn build_region(shapes: &[Shape]) -> HRGN {
    unsafe {
        let total = CreateRectRgn(0, 0, 0, 0);
        for s in shapes {
            let d = 2 * s.radius;
            // Toạ độ phải/dưới của CreateRoundRectRgn không tính điểm cuối => +1.
            let r = CreateRoundRectRgn(s.x, s.y, s.x + s.w + 1, s.y + s.h + 1, d, d);
            CombineRgn(Some(total), Some(total), Some(r), RGN_OR);
            let _ = DeleteObject(r.into());
        }
        total
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        if self.hotkey_ok {
            unsafe {
                let _ = UnregisterHotKey(Some(hwnd(self.hwnd)), HOTKEY_ID);
            }
        }
    }
}

fn wake() {
    if let Some(ctx) = CTX.get() {
        ctx.request_repaint();
    }
}

fn mark_dirty() {
    GEOMETRY_DIRTY.store(true, Ordering::Relaxed);
    if let Some(ctx) = CTX.get() {
        ctx.request_repaint();
    }
}

unsafe extern "system" fn subclass_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _id: usize, _data: usize) -> LRESULT {
    unsafe {
        match msg {
            // winit chừa 1px khung phía trên để Windows vẽ bóng đổ cho cửa sổ không viền.
            // Bóng đó là hình chữ nhật (lộ góc vuông quanh viên thuốc) + vạch đen 1px. Trả 0 =>
            // toàn bộ cửa sổ là vùng client, không còn khung.
            WM_NCCALCSIZE if wp.0 != 0 => LRESULT(0),
            // Ai đổi extended style (kể cả winit) thì vẫn giữ WS_EX_TOOLWINDOW.
            WM_STYLECHANGING if wp.0 as i32 == GWL_EXSTYLE.0 => {
                let ss = lp.0 as *mut STYLESTRUCT;
                if !ss.is_null() {
                    (*ss).styleNew = ((*ss).styleNew | WS_EX_TOOLWINDOW.0) & !WS_EX_APPWINDOW.0;
                }
                DefSubclassProc(h, msg, wp, lp)
            }
            WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE => {
                let r = DefSubclassProc(h, msg, wp, lp);
                mark_dirty();
                r
            }
            WM_HOTKEY if wp.0 as i32 == HOTKEY_ID => {
                HOTKEY.store(true, Ordering::Relaxed);
                wake();
                LRESULT(0)
            }
            m if m != 0 && m == TASKBAR_CREATED.load(Ordering::Relaxed) => {
                EXPLORER_RESTARTED.store(true, Ordering::Relaxed);
                mark_dirty();
                DefSubclassProc(h, msg, wp, lp)
            }
            _ => DefSubclassProc(h, msg, wp, lp),
        }
    }
}
