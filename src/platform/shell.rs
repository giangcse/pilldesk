//! Làm việc với Explorer/Shell: thư mục Desktop thật, mở file, mở vị trí file, chép đường dẫn,
//! hộp chọn thư mục, menu chuột phải gốc của Windows.

use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, POINT, WPARAM};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance, CoInitializeEx,
    CoTaskMemFree,
};
use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_PublicDesktop, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog,
    ILCreateFromPathW, ILFree, KF_FLAG_DEFAULT, SHGetKnownFolderPath, SHOpenFolderAndSelectItems, SIGDN_FILESYSPATH,
    ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, MF_SEPARATOR, MF_STRING, PostMessageW, SW_SHOWNORMAL,
    SetForegroundWindow, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, WM_NULL,
};
use windows::core::{GUID, HSTRING, PCWSTR, w};

/// Khởi tạo COM cho luồng hiện tại (cần cho hộp chọn thư mục, ShellExecute...). Gọi nhiều lần không sao.
pub fn init_com() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
    }
}

fn known_folder(id: &GUID) -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let path = p.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(p.0 as *const _));
        path
    }
}

/// Desktop riêng (có thể đã chuyển sang OneDrive) + Desktop chung (Public) — Explorer trộn cả hai.
pub fn desktop_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    for id in [&FOLDERID_Desktop, &FOLDERID_PublicDesktop] {
        if let Some(d) = known_folder(id)
            && d.is_dir()
            && !dirs.contains(&d)
        {
            dirs.push(d);
        }
    }
    if dirs.is_empty()
        && let Some(home) = std::env::var_os("USERPROFILE")
    {
        dirs.push(PathBuf::from(home).join("Desktop"));
    }
    dirs
}

fn wide(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain(Some(0)).collect()
}

/// Mở file/thư mục/lối tắt bằng ứng dụng mặc định (như nhấp đúp trong Explorer).
pub fn open(path: &Path) -> bool {
    let file = HSTRING::from(path.as_os_str());
    let dir = path.parent().map(|d| HSTRING::from(d.as_os_str())).unwrap_or_default();
    unsafe {
        let r = ShellExecuteW(None, w!("open"), &file, PCWSTR::null(), &dir, SW_SHOWNORMAL);
        // Theo tài liệu: giá trị > 32 là thành công.
        r.0 as isize > 32
    }
}

/// Mở Explorer tại thư mục chứa file và chọn sẵn file đó.
pub fn reveal(path: &Path) {
    let w = wide(path);
    unsafe {
        let pidl = ILCreateFromPathW(PCWSTR(w.as_ptr()));
        if pidl.is_null() {
            return;
        }
        let _ = SHOpenFolderAndSelectItems(pidl, None, 0);
        ILFree(Some(pidl));
    }
}

pub fn copy_text(hwnd: HWND, text: &str) -> bool {
    let units: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
    unsafe {
        if OpenClipboard(Some(hwnd)).is_err() {
            return false;
        }
        let _ = EmptyClipboard();
        let mut ok = false;
        if let Ok(mem) = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2) {
            let dst = GlobalLock(mem) as *mut u16;
            if !dst.is_null() {
                std::ptr::copy_nonoverlapping(units.as_ptr(), dst, units.len());
                let _ = GlobalUnlock(mem);
                // Thành công thì hệ thống giữ vùng nhớ, không được giải phóng.
                ok = SetClipboardData(CF_UNICODETEXT.0 as u32, Some(HANDLE(mem.0))).is_ok();
            }
        }
        let _ = CloseClipboard();
        ok
    }
}

/// Hộp chọn thư mục chuẩn của Windows. `None` = người dùng huỷ.
pub fn pick_folder(owner: HWND) -> Option<PathBuf> {
    unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let opts = dialog.GetOptions().ok()?;
        dialog.SetOptions(opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
        let _ = dialog.SetTitle(w!("Chọn thư mục để ghim lên thanh Pill"));
        dialog.Show(Some(owner)).ok()?;
        let item = dialog.GetResult().ok()?;
        let name = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = name.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(name.0 as *const _));
        path
    }
}

/// Một dòng của menu chuột phải: (mã lệnh > 0, chữ); mã 0 = vạch ngăn.
pub type MenuEntry<'a> = (u32, &'a str);

/// Hiện menu chuột phải gốc của Windows tại toạ độ màn hình; trả về mã lệnh đã chọn.
pub fn popup_menu(owner: HWND, screen: POINT, entries: &[MenuEntry]) -> Option<u32> {
    unsafe {
        let menu = CreatePopupMenu().ok()?;
        for &(id, text) in entries {
            if id == 0 {
                let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            } else {
                let _ = AppendMenuW(menu, MF_STRING, id as usize, &HSTRING::from(text));
            }
        }
        // Theo tài liệu TrackPopupMenu: cửa sổ chủ phải ở trên cùng thì menu mới tự đóng khi bấm ra ngoài.
        let _ = SetForegroundWindow(owner);
        let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY, screen.x, screen.y, None, owner, None);
        let _ = PostMessageW(Some(owner), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        (cmd.0 > 0).then_some(cmd.0 as u32)
    }
}
