//! Chỉ cho chạy một bản PillDesk mỗi phiên đăng nhập.

use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
use windows::Win32::System::Threading::CreateMutexW;
use windows::core::w;

/// true nếu đây là bản duy nhất. Mutex được giữ tới khi tiến trình kết thúc.
pub fn acquire() -> bool {
    match unsafe { CreateMutexW(None, true, w!("Local\\PillDesk.SingleInstance")) } {
        // Cố ý không đóng handle: mutex sống cùng tiến trình.
        Ok(_handle) => (unsafe { GetLastError() }) != ERROR_ALREADY_EXISTS,
        Err(_) => true, // không tạo được mutex thì cứ chạy
    }
}
