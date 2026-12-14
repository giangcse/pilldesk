//! Icon thật của Windows (và ảnh thu nhỏ cho ảnh/video) qua IShellItemImageFactory.
//!
//! Lấy icon có thể chậm (ổ mạng, video lớn) nên chạy ở một luồng riêng; giao diện vẽ icon vẽ sẵn
//! trong lúc chờ. Kết quả được giữ trong bộ nhớ đệm LRU có giới hạn để RAM không phình ra.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::SystemTime;

use eframe::egui::{self, ColorImage, TextureHandle, TextureId, TextureOptions};
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDIBits,
    GetObjectW, HBITMAP, HGDIOBJ,
};
use windows::Win32::UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_RESIZETOFIT};
use windows::core::HSTRING;

use crate::model::Item;

/// Số icon tối đa giữ trong bộ nhớ (mỗi icon 40–80px ≈ 6–25 KB).
const CAPACITY: usize = 256;

type Key = (PathBuf, Option<SystemTime>);

struct Request {
    key: Key,
    px: u32,
}

struct Loaded {
    key: Key,
    px: u32,
    image: Option<ColorImage>,
}

enum Slot {
    Pending,
    Failed,
    Ready(TextureHandle),
}

struct Entry {
    slot: Slot,
    last_used: u64,
}

pub struct IconCache {
    tx: Sender<Request>,
    rx: Receiver<Loaded>,
    map: HashMap<Key, Entry>,
    px: u32,
    tick: u64,
}

impl IconCache {
    pub fn new(ctx: egui::Context) -> Self {
        let (tx, rx_req) = mpsc::channel::<Request>();
        let (tx_done, rx) = mpsc::channel::<Loaded>();
        std::thread::Builder::new()
            .name("pilldesk-icons".into())
            .spawn(move || {
                super::shell::init_com();
                while let Ok(req) = rx_req.recv() {
                    let image = load(&req.key.0, req.px);
                    if tx_done.send(Loaded { key: req.key, px: req.px, image }).is_err() {
                        break;
                    }
                    ctx.request_repaint();
                }
            })
            .expect("tạo luồng icon");
        Self { tx, rx, map: HashMap::new(), px: 0, tick: 0 }
    }

    /// Gọi đầu mỗi khung hình: nhận icon đã tải xong. `px` = cỡ icon cần (pixel thật, theo DPI).
    pub fn pump(&mut self, ctx: &egui::Context, px: u32) {
        self.tick += 1;
        if px != self.px {
            // Đổi DPI: icon cũ sai cỡ, tải lại.
            self.px = px;
            self.map.clear();
        }
        while let Ok(done) = self.rx.try_recv() {
            if done.px != self.px {
                continue;
            }
            let slot = match done.image {
                Some(img) => Slot::Ready(ctx.load_texture(format!("icon:{}", done.key.0.display()), img, TextureOptions::LINEAR)),
                None => Slot::Failed,
            };
            if let Some(e) = self.map.get_mut(&done.key) {
                e.slot = slot;
            }
        }
        if self.map.len() > CAPACITY {
            // Bỏ các icon lâu không dùng nhất (không bỏ icon đang chờ tải).
            let mut used: Vec<(u64, Key)> = self
                .map
                .iter()
                .filter(|(_, e)| !matches!(e.slot, Slot::Pending))
                .map(|(k, e)| (e.last_used, k.clone()))
                .collect();
            used.sort_by_key(|(t, _)| *t);
            for (_, k) in used.into_iter().take(self.map.len() - CAPACITY * 3 / 4) {
                self.map.remove(&k);
            }
        }
    }

    pub fn get(&mut self, item: &Item) -> Option<TextureId> {
        let key = (item.path.clone(), item.modified);
        let tick = self.tick;
        match self.map.get_mut(&key) {
            Some(e) => {
                e.last_used = tick;
                match &e.slot {
                    Slot::Ready(t) => Some(t.id()),
                    _ => None,
                }
            }
            None => {
                let _ = self.tx.send(Request { key: key.clone(), px: self.px.max(16) });
                self.map.insert(key, Entry { slot: Slot::Pending, last_used: tick });
                None
            }
        }
    }
}

/// Lấy icon/ảnh thu nhỏ của file, cỡ `px` x `px`.
fn load(path: &std::path::Path, px: u32) -> Option<ColorImage> {
    unsafe {
        let factory: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()), None).ok()?;
        let size = SIZE { cx: px as i32, cy: px as i32 };
        // Mặc định: có ảnh thu nhỏ (ảnh, video, PDF...) thì lấy, không thì lấy icon; thu về đúng cỡ.
        let hbmp = factory.GetImage(size, SIIGBF_RESIZETOFIT).ok()?;
        let img = bitmap_pixels(hbmp);
        let _ = DeleteObject(HGDIOBJ(hbmp.0));
        let (w, h, rgba) = img?;
        let (side, rgba) = fit(w, h, rgba);
        // Bitmap có alpha của Shell là dạng "premultiplied".
        Some(ColorImage::from_rgba_premultiplied([side, side], &rgba))
    }
}

/// (rộng, cao, RGBA premultiplied).
unsafe fn bitmap_pixels(hbmp: HBITMAP) -> Option<(usize, usize, Vec<u8>)> {
    unsafe {
        let mut bm = BITMAP::default();
        if GetObjectW(HGDIOBJ(hbmp.0), size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as *mut _)) == 0 {
            return None;
        }
        let (w, h) = (bm.bmWidth, bm.bmHeight.abs());
        if w <= 0 || h <= 0 || w > 1024 || h > 1024 {
            return None;
        }
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // từ trên xuống
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut px = vec![0u8; (w * h * 4) as usize];
        let dc = CreateCompatibleDC(None);
        let lines = GetDIBits(dc, hbmp, 0, h as u32, Some(px.as_mut_ptr() as *mut _), &mut info, DIB_RGB_COLORS);
        let _ = DeleteDC(dc);
        if lines == 0 {
            return None;
        }
        // Ảnh thu nhỏ (JPEG...) thường không có kênh alpha (toàn 0) => coi là đục hoàn toàn.
        let has_alpha = px.chunks_exact(4).any(|p| p[3] != 0);
        for p in px.chunks_exact_mut(4) {
            p.swap(0, 2); // BGRA -> RGBA
            if !has_alpha {
                p[3] = 255;
            }
        }
        Some((w as usize, h as usize, px))
    }
}

/// Ảnh thu nhỏ có thể không vuông (ảnh ngang/dọc): đặt giữa một khung vuông trong suốt
/// để icon nào cũng cùng cỡ khi vẽ.
fn fit(w: usize, h: usize, rgba: Vec<u8>) -> (usize, Vec<u8>) {
    if w == h {
        return (w, rgba);
    }
    let side = w.max(h);
    let mut out = vec![0u8; side * side * 4];
    let (ox, oy) = ((side - w) / 2, (side - h) / 2);
    for y in 0..h {
        let src = &rgba[y * w * 4..(y + 1) * w * 4];
        let dst = ((oy + y) * side + ox) * 4;
        out[dst..dst + w * 4].copy_from_slice(src);
    }
    (side, out)
}
