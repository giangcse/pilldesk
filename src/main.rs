//! PillDesk: thanh pill kính mờ ở cạnh trên màn hình, gom nhóm icon Desktop + Folder Portal.

// Bản release không mở cửa sổ console.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
// Bản xem trước (không phải Windows) không dùng hết các hàm chỉ bản Windows mới gọi.
#![cfg_attr(not(windows), allow(dead_code))]

#[cfg(not(windows))]
mod demo;
mod engine;
mod layout;
mod model;
mod ui;

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod platform;
#[cfg(not(windows))]
mod preview;

#[cfg(windows)]
fn main() {
    // Chỉ cho chạy một bản: mở lần hai thì thoát luôn.
    if !platform::single_instance::acquire() {
        return;
    }
    if let Err(e) = app::run() {
        eprintln!("PillDesk lỗi: {e}");
    }
}

/// Máy không phải Windows: chạy bản xem trước giao diện (hình nền giả, không có Win32).
#[cfg(not(windows))]
fn main() {
    if let Err(e) = preview::run() {
        eprintln!("PillDesk preview lỗi: {e}");
    }
}
