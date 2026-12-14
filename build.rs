// Nhúng manifest Windows:
//   - asInvoker: chạy quyền người dùng thường (bộ gõ tiếng Việt gửi phím vào được).
//   - Per-Monitor DPI v2: toạ độ Win32 là pixel thật, giao diện nét trên màn hình 125%/150%...
//   - Common Controls v6 (mặc định của embed-manifest).
use embed_manifest::manifest::{DpiAwareness, ExecutionLevel};
use embed_manifest::{embed_manifest, new_manifest};

fn main() {
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        embed_manifest(
            new_manifest("PillDesk")
                .requested_execution_level(ExecutionLevel::AsInvoker)
                .dpi_awareness(DpiAwareness::PerMonitorV2),
        )
        .expect("không nhúng được manifest");
    }
    println!("cargo:rerun-if-changed=build.rs");
}
