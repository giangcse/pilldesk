//! Khởi động cùng Windows: một giá trị trong HKCU\Software\Microsoft\Windows\CurrentVersion\Run
//! (không cần quyền quản trị; tắt được cả trong Task Manager > Startup apps).

use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ, RRF_RT_REG_SZ, RegCloseKey,
    RegCreateKeyExW, RegDeleteKeyValueW, RegGetValueW, RegSetValueExW,
};
use windows::core::{PCWSTR, w};

const RUN: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const NAME: PCWSTR = w!("PillDesk");

fn command() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    Some(format!("\"{}\"", exe.display()))
}

/// Đang bật và trỏ đúng file .exe hiện tại?
pub fn is_enabled() -> bool {
    let mut buf = [0u16; 1024];
    let mut len = (buf.len() * 2) as u32;
    let r = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, RUN, NAME, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut len))
    };
    if r != ERROR_SUCCESS {
        return false;
    }
    let n = (len as usize / 2).saturating_sub(1);
    let value = String::from_utf16_lossy(&buf[..n]);
    command().is_some_and(|c| value.eq_ignore_ascii_case(&c))
}

pub fn set(enabled: bool) -> bool {
    unsafe {
        if !enabled {
            let r = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME);
            return r == ERROR_SUCCESS || !is_enabled();
        }
        let Some(cmd) = command() else { return false };
        let mut key = HKEY::default();
        let r = RegCreateKeyExW(HKEY_CURRENT_USER, RUN, None, PCWSTR::null(), REG_OPTION_NON_VOLATILE, KEY_SET_VALUE, None, &mut key, None);
        if r != ERROR_SUCCESS {
            return false;
        }
        let data: Vec<u8> = cmd.encode_utf16().chain(Some(0)).flat_map(u16::to_le_bytes).collect();
        let r = RegSetValueExW(key, NAME, None, REG_SZ, Some(&data));
        let _ = RegCloseKey(key);
        r == ERROR_SUCCESS
    }
}
