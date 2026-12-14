//! Ô nhập dùng EDIT control gốc của Windows.
//!
//! Vì sao: các bộ gõ tiếng Việt (Unikey, EVKey, OpenKey, Telex của Microsoft) sửa chữ bằng cách
//! xoá lùi rồi gõ lại, hoặc qua IME. Lớp xử lý phím của winit/egui giao các sự kiện này sai thứ tự,
//! nên chữ có dấu bị chèn vào đầu từ ("báo" thành "ábo"). EDIT control là ô nhập chuẩn mà mọi bộ gõ
//! đều chạy đúng (giống Notepad, hộp Run), nên ta để nó nhận phím.
//!
//! EDIT nằm NGOÀI vùng nhìn thấy của cửa sổ (toạ độ âm) và có vùng hiển thị rỗng: không bao giờ
//! hiện lên, nhưng vẫn nhận bàn phím và IME. egui tự vẽ chữ, con trỏ, vùng chọn và chữ đang soạn.
//! Cửa sổ gợi ý của IME (nếu có) được đặt về đúng ô tìm kiếm bằng ImmSetCandidateWindow.
//!
//! (Mang từ FastFind sang.) App chỉ đưa bàn phím vào ô này khi bảng tìm nhanh đang mở.

use eframe::egui;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Mutex, OnceLock};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateRectRgn, SetWindowRgn};
use windows::Win32::UI::Input::KeyboardAndMouse::GetFocus;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{EM_GETSEL, EM_REPLACESEL, EM_SETLIMITTEXT, EM_SETSEL};
use windows::Win32::Foundation::{POINT, RECT};
use windows::Win32::UI::Input::Ime::{
    CANDIDATEFORM, CFS_EXCLUDE, CFS_POINT, COMPOSITIONFORM, GCS_COMPSTR, ISC_SHOWUICOMPOSITIONWINDOW,
    ImmGetCompositionStringW, ImmGetContext, ImmReleaseContext, ImmSetCandidateWindow, ImmSetCompositionWindow,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, SetFocus, VIRTUAL_KEY, VK_BACK, VK_CONTROL, VK_DOWN, VK_ESCAPE, VK_NEXT, VK_PRIOR,
    VK_RETURN, VK_UP,
};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, ES_AUTOHSCROLL, GetForegroundWindow, GetWindowTextLengthW, GetWindowTextW, SendMessageW,
    WINDOW_EX_STYLE, WINDOW_STYLE, WM_CHAR, WM_CLEAR, WM_CUT,
    WM_IME_CHAR, WM_IME_COMPOSITION, WM_IME_ENDCOMPOSITION, WM_IME_SETCONTEXT, WM_IME_STARTCOMPOSITION, WM_KEYDOWN,
    WM_KEYUP, WM_KILLFOCUS, WM_PASTE, WM_SETFOCUS, WM_UNDO, WS_CHILD, WS_VISIBLE,
};
use windows::core::w;

/// Phím điều hướng mà ô nhập chuyển cho app thay vì tự xử lý.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    Up,
    Down,
    PageUp,
    PageDown,
    Enter,
    /// Ctrl+Enter: mở vị trí file.
    CtrlEnter,
    Escape,
}

struct Shared {
    keys: Vec<Nav>,
    /// Chữ IME đang soạn (chưa chốt), ví dụ Telex của Microsoft.
    composition: String,
}

static SHARED: Mutex<Shared> = Mutex::new(Shared { keys: Vec::new(), composition: String::new() });
static CTX: OnceLock<egui::Context> = OnceLock::new();
static EDIT: AtomicIsize = AtomicIsize::new(0);
/// Vị trí EDIT trong cửa sổ cha: nằm hẳn ra ngoài vùng nhìn thấy.
const EDIT_X: i32 = -12000;
const EDIT_Y: i32 = -12000;

fn hwnd(v: isize) -> HWND {
    HWND(v as *mut core::ffi::c_void)
}

fn repaint() {
    if let Some(ctx) = CTX.get() {
        ctx.request_repaint();
    }
}

fn key_down(vk: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(vk.0 as i32) < 0 }
}

/// Trạng thái ô nhập để vẽ.
pub struct TextState {
    pub text: String,
    /// Vùng chọn, tính theo số ký tự (không phải UTF-16).
    pub sel: (usize, usize),
    pub composition: String,
}

pub struct NativeInput {
    edit: isize,
    parent: isize,
    last_rect: Mutex<[i32; 4]>,
}

impl NativeInput {
    /// Tạo ô nhập con (vô hình) trong cửa sổ `parent`.
    pub fn create(parent: isize, ctx: egui::Context) -> Option<Self> {
        let _ = CTX.set(ctx);
        unsafe {
            let hinst = GetModuleHandleW(None).ok()?;
            let edit = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("EDIT"),
                w!(""),
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
                EDIT_X,
                EDIT_Y,
                400,
                32,
                Some(hwnd(parent)),
                None,
                Some(hinst.into()),
                None,
            )
            .ok()?;
            // Vùng hiển thị rỗng: không vẽ gì lên màn hình, nhưng vẫn nhận bàn phím và IME.
            let rgn = CreateRectRgn(0, 0, 0, 0);
            SetWindowRgn(edit, Some(rgn), false);
            SendMessageW(edit, EM_SETLIMITTEXT, Some(WPARAM(260)), Some(LPARAM(0)));
            EDIT.store(edit.0 as isize, Ordering::Relaxed);

            let _ = SetWindowSubclass(edit, Some(edit_proc), 1, 0);
            Some(Self { edit: edit.0 as isize, parent, last_rect: Mutex::new([0; 4]) })
        }
    }

    /// Báo cho IME biết ô tìm kiếm đang ở đâu (pixel, toạ độ trong cửa sổ cha), để cửa sổ
    /// gợi ý (bộ gõ Trung/Nhật/Hàn...) hiện ngay dưới ô. EDIT vẫn nằm ngoài vùng nhìn thấy.
    pub fn set_ime_area(&self, x: i32, y: i32, w: i32, h: i32) {
        let r = [x, y, w, h];
        let mut last = self.last_rect.lock().unwrap();
        if *last == r {
            return;
        }
        *last = r;
        let e = hwnd(self.edit);
        // Toạ độ của IME tính theo EDIT, nên trừ đi vị trí của EDIT.
        let (lx, ly) = (x - EDIT_X, y - EDIT_Y);
        unsafe {
            let himc = ImmGetContext(e);
            if himc.0.is_null() {
                return;
            }
            let comp = COMPOSITIONFORM { dwStyle: CFS_POINT, ptCurrentPos: POINT { x: lx, y: ly }, rcArea: RECT::default() };
            let _ = ImmSetCompositionWindow(himc, &comp);
            let cand = CANDIDATEFORM {
                dwIndex: 0,
                dwStyle: CFS_EXCLUDE,
                ptCurrentPos: POINT { x: lx, y: ly + h },
                rcArea: RECT { left: lx, top: ly, right: lx + w, bottom: ly + h },
            };
            let _ = ImmSetCandidateWindow(himc, &cand);
            let _ = ImmReleaseContext(e, himc);
        }
    }

    pub fn focus(&self) {
        unsafe {
            let _ = SetFocus(Some(hwnd(self.edit)));
        }
    }

    pub fn has_focus(&self) -> bool {
        unsafe { GetFocus().0 as isize == self.edit }
    }

    /// Trả bàn phím về cửa sổ chính (cho egui) khi đóng bảng tìm nhanh.
    pub fn release(&self) {
        if self.has_focus() {
            unsafe {
                let _ = SetFocus(Some(hwnd(self.parent)));
            }
        }
    }

    /// Cửa sổ của app đang ở trên cùng và nhận bàn phím?
    pub fn is_foreground(&self) -> bool {
        unsafe { GetForegroundWindow().0 as isize == self.parent }
    }

    pub fn select_all(&self) {
        unsafe {
            SendMessageW(hwnd(self.edit), EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
        }
        repaint();
    }

    pub fn state(&self) -> TextState {
        let h = hwnd(self.edit);
        let units: Vec<u16> = unsafe {
            let len = GetWindowTextLengthW(h).max(0) as usize;
            let mut buf = vec![0u16; len + 1];
            let n = GetWindowTextW(h, &mut buf).max(0) as usize;
            buf.truncate(n);
            buf
        };
        let (mut a, mut b) = (0u32, 0u32);
        unsafe {
            SendMessageW(
                h,
                EM_GETSEL,
                Some(WPARAM(&mut a as *mut u32 as usize)),
                Some(LPARAM(&mut b as *mut u32 as isize)),
            );
        }
        let text = String::from_utf16_lossy(&units);
        let to_chars = |u: u32| String::from_utf16_lossy(&units[..(u as usize).min(units.len())]).chars().count();
        TextState { sel: (to_chars(a), to_chars(b)), text, composition: SHARED.lock().unwrap().composition.clone() }
    }

    pub fn take_keys(&self) -> Vec<Nav> {
        std::mem::take(&mut SHARED.lock().unwrap().keys)
    }
}

fn push(nav: Nav) {
    SHARED.lock().unwrap().keys.push(nav);
    repaint();
}

/// Ctrl+Backspace: xoá cả từ trước con trỏ (EDIT mặc định không hỗ trợ, nó chèn ký tự lạ).
unsafe fn delete_word_before(h: HWND) {
    unsafe {
        let len = GetWindowTextLengthW(h).max(0) as usize;
        let mut buf = vec![0u16; len + 1];
        let n = GetWindowTextW(h, &mut buf).max(0) as usize;
        let (mut a, mut b) = (0u32, 0u32);
        SendMessageW(h, EM_GETSEL, Some(WPARAM(&mut a as *mut u32 as usize)), Some(LPARAM(&mut b as *mut u32 as isize)));
        let mut start = (a as usize).min(n);
        if a == b {
            let is_space = |u: u16| u == b' ' as u16;
            while start > 0 && is_space(buf[start - 1]) {
                start -= 1;
            }
            while start > 0 && !is_space(buf[start - 1]) {
                start -= 1;
            }
        }
        SendMessageW(h, EM_SETSEL, Some(WPARAM(start)), Some(LPARAM(b as isize)));
        let empty = [0u16];
        SendMessageW(h, EM_REPLACESEL, Some(WPARAM(1)), Some(LPARAM(empty.as_ptr() as isize)));
    }
}

unsafe fn read_composition(h: HWND) -> String {
    unsafe {
        let himc = ImmGetContext(h);
        if himc.0.is_null() {
            return String::new();
        }
        let bytes = ImmGetCompositionStringW(himc, GCS_COMPSTR, None, 0);
        let mut out = String::new();
        if bytes > 0 {
            let mut buf = vec![0u16; bytes as usize / 2];
            let got = ImmGetCompositionStringW(himc, GCS_COMPSTR, Some(buf.as_mut_ptr() as *mut _), bytes as u32);
            if got > 0 {
                buf.truncate(got as usize / 2);
                out = String::from_utf16_lossy(&buf);
            }
        }
        let _ = ImmReleaseContext(h, himc);
        out
    }
}

unsafe extern "system" fn edit_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _id: usize, _data: usize) -> LRESULT {
    unsafe {
        match msg {
            WM_KEYDOWN => {
                let ctrl = key_down(VK_CONTROL);
                let vk = VIRTUAL_KEY(wp.0 as u16);
                let nav = match vk {
                    VK_UP => Some(Nav::Up),
                    VK_DOWN => Some(Nav::Down),
                    VK_PRIOR => Some(Nav::PageUp),
                    VK_NEXT => Some(Nav::PageDown),
                    VK_RETURN if ctrl => Some(Nav::CtrlEnter),
                    VK_RETURN => Some(Nav::Enter),
                    VK_ESCAPE => Some(Nav::Escape),
                    _ => None,
                };
                if let Some(n) = nav {
                    push(n);
                    return LRESULT(0);
                }
                if ctrl && vk.0 == b'A' as u16 {
                    SendMessageW(h, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
                    repaint();
                    return LRESULT(0);
                }
                if ctrl && vk == VK_BACK {
                    delete_word_before(h);
                    repaint();
                    return LRESULT(0);
                }
            }
            WM_CHAR => {
                // Ký tự điều khiển của các phím đã xử lý ở trên (Enter, Esc, Ctrl+A, Ctrl+Backspace)
                // và Tab: nuốt luôn để EDIT không kêu "bíp" hay chèn ký tự lạ.
                let c = wp.0 as u32;
                if matches!(c, 0x09 | 0x0D | 0x0A | 0x1B | 0x01 | 0x7F) {
                    return LRESULT(0);
                }
            }
            WM_IME_SETCONTEXT => {
                // Không để IME tự vẽ khung chữ đang soạn: ta tự vẽ trong ô tìm kiếm.
                let lp = LPARAM(lp.0 & !(ISC_SHOWUICOMPOSITIONWINDOW as isize));
                return DefSubclassProc(h, msg, wp, lp);
            }
            WM_IME_STARTCOMPOSITION | WM_IME_COMPOSITION => {
                let r = DefSubclassProc(h, msg, wp, lp);
                SHARED.lock().unwrap().composition = read_composition(h);
                repaint();
                return r;
            }
            WM_IME_ENDCOMPOSITION => {
                let r = DefSubclassProc(h, msg, wp, lp);
                SHARED.lock().unwrap().composition.clear();
                repaint();
                return r;
            }
            _ => {}
        }
        let r = DefSubclassProc(h, msg, wp, lp);
        // Chỉ vẽ lại khi nội dung/con trỏ có thể đã đổi (gõ chữ, Backspace, dán, Ctrl+Z, đổi focus).
        // KHÔNG vẽ lại cho WM_GETTEXT/EM_GETSEL... vì chính egui gửi chúng mỗi khung hình => vòng lặp vô tận.
        if matches!(msg, WM_CHAR | WM_KEYDOWN | WM_KEYUP | WM_PASTE | WM_CUT | WM_CLEAR | WM_UNDO | WM_IME_CHAR | WM_SETFOCUS | WM_KILLFOCUS) {
            repaint();
        }
        r
    }
}
