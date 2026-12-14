//! Ẩn/hiện icon gốc trên Desktop của Windows — đúng như chuột phải Desktop > Xem >
//! "Hiện biểu tượng màn hình nền". File trên Desktop không bị đụng tới.
//!
//! Cách làm: gửi lệnh 0x7402 (lệnh "Show desktop icons" của Explorer) tới cửa sổ SHELLDLL_DefView.
//! Lệnh này đảo trạng thái nên phải đọc trạng thái hiện tại trước (danh sách icon có đang hiện không).

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, FindWindowW, IsWindowVisible, SW_HIDE, SW_SHOW, SendMessageW, ShowWindow, WM_COMMAND,
};
use windows::core::{BOOL, PCWSTR, w};

const CMD_TOGGLE_DESKTOP_ICONS: usize = 0x7402;

/// Cửa sổ chứa icon Desktop. Thường nằm trong Progman; sau khi đổi hình nền có hiệu ứng
/// thì Explorer chuyển nó sang một cửa sổ WorkerW.
fn defview() -> Option<HWND> {
    unsafe {
        if let Ok(progman) = FindWindowW(w!("Progman"), PCWSTR::null())
            && let Ok(dv) = FindWindowExW(Some(progman), None, w!("SHELLDLL_DefView"), PCWSTR::null())
        {
            return Some(dv);
        }
        unsafe extern "system" fn find(hwnd: HWND, out: LPARAM) -> BOOL {
            unsafe {
                if let Ok(dv) = FindWindowExW(Some(hwnd), None, w!("SHELLDLL_DefView"), PCWSTR::null()) {
                    *(out.0 as *mut Option<HWND>) = Some(dv);
                    return BOOL(0); // dừng duyệt
                }
                BOOL(1)
            }
        }
        let mut found: Option<HWND> = None;
        let _ = EnumWindows(Some(find), LPARAM(&mut found as *mut _ as isize));
        found
    }
}

fn list_view(dv: HWND) -> Option<HWND> {
    unsafe { FindWindowExW(Some(dv), None, w!("SysListView32"), PCWSTR::null()).ok() }
}

/// `None` = chưa tìm thấy Desktop (Explorer đang khởi động lại...).
pub fn visible() -> Option<bool> {
    let lv = list_view(defview()?)?;
    Some(unsafe { IsWindowVisible(lv).as_bool() })
}

/// Đặt trạng thái hiện icon. Trả về `false` nếu chưa tìm thấy Desktop.
pub fn set_visible(show: bool) -> bool {
    let Some(dv) = defview() else { return false };
    let Some(lv) = list_view(dv) else { return false };
    unsafe {
        if IsWindowVisible(lv).as_bool() == show {
            return true;
        }
        SendMessageW(dv, WM_COMMAND, Some(WPARAM(CMD_TOGGLE_DESKTOP_ICONS)), Some(LPARAM(0)));
        // Phòng khi Explorer (bản tuỳ biến, bản Windows lạ) bỏ qua lệnh trên: ẩn/hiện trực tiếp.
        if IsWindowVisible(lv).as_bool() != show {
            let _ = ShowWindow(lv, if show { SW_SHOW } else { SW_HIDE });
        }
    }
    true
}
