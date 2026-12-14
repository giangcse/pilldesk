//! Luồng nền: quét Desktop + Folder Portal, theo dõi thay đổi bằng `notify`, gửi Model mới về
//! luồng giao diện. Không có vòng lặp thăm dò: luồng ngủ cho tới khi có sự kiện file / lệnh.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use notify::{RecommendedWatcher, RecursiveMode, Watcher};

use super::config::Config;
use super::scan;
use crate::model::Model;

/// Gom các sự kiện file dồn dập (giải nén, copy nhiều file) thành một lần quét.
const DEBOUNCE: Duration = Duration::from_millis(350);
/// Portal không truy cập được (ổ rút ra, mạng mất): thử lại định kỳ.
const RETRY_OFFLINE: Duration = Duration::from_secs(20);

enum Msg {
    Reload(Config),
    Rescan,
    FsChanged,
}

pub struct Engine {
    tx: Sender<Msg>,
    pub rx: Receiver<Model>,
}

impl Engine {
    /// `wake`: đánh thức giao diện khi có Model mới (thường là `ctx.request_repaint()`).
    pub fn start(cfg: Config, desktop_dirs: Vec<PathBuf>, wake: Arc<dyn Fn() + Send + Sync>) -> Self {
        let (tx, rx_msg) = mpsc::channel::<Msg>();
        let (tx_model, rx) = mpsc::channel::<Model>();
        let fs_tx = tx.clone();
        std::thread::Builder::new()
            .name("pilldesk-engine".into())
            .spawn(move || run(cfg, desktop_dirs, rx_msg, fs_tx, tx_model, wake))
            .expect("tạo luồng quét");
        Self { tx, rx }
    }

    pub fn reload(&self, cfg: Config) {
        let _ = self.tx.send(Msg::Reload(cfg));
    }

    pub fn rescan(&self) {
        let _ = self.tx.send(Msg::Rescan);
    }
}

fn watch_all(cfg: &Config, desktop_dirs: &[PathBuf], fs_tx: &Sender<Msg>) -> Option<RecommendedWatcher> {
    let tx = fs_tx.clone();
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        // Chỉ quan tâm "có gì đó đổi"; loại sự kiện không quan trọng vì sẽ quét lại cả thư mục.
        if res.is_ok_and(|e| !e.kind.is_access()) {
            let _ = tx.send(Msg::FsChanged);
        }
    })
    .ok()?;
    for dir in desktop_dirs.iter().chain(cfg.portals.iter().map(|p| &p.path)) {
        let _ = watcher.watch(dir, RecursiveMode::NonRecursive);
    }
    Some(watcher)
}

fn run(
    mut cfg: Config,
    desktop_dirs: Vec<PathBuf>,
    rx: Receiver<Msg>,
    fs_tx: Sender<Msg>,
    tx_model: Sender<Model>,
    wake: Arc<dyn Fn() + Send + Sync>,
) {
    let mut watcher = watch_all(&cfg, &desktop_dirs, &fs_tx);
    // Lần quét đầu do app tự làm lúc khởi động; luồng này chỉ quét lại khi có thay đổi.
    let mut pending: Option<Instant> = None;
    let mut offline = false;
    loop {
        // Ngủ tới hạn quét (nếu có), hoặc tới lần thử lại Portal offline, hoặc chờ vô hạn.
        let timeout = match pending {
            Some(at) => at.saturating_duration_since(Instant::now()),
            None if offline => RETRY_OFFLINE,
            None => Duration::from_secs(3600),
        };
        match rx.recv_timeout(timeout) {
            Ok(Msg::Reload(new_cfg)) => {
                cfg = new_cfg;
                watcher = None; // bỏ theo dõi cũ trước khi tạo mới
                watcher = watch_all(&cfg, &desktop_dirs, &fs_tx).or(watcher);
                pending = Some(Instant::now());
            }
            Ok(Msg::Rescan) => pending = Some(Instant::now()),
            Ok(Msg::FsChanged) => {
                pending.get_or_insert_with(|| Instant::now() + DEBOUNCE);
            }
            Err(RecvTimeoutError::Timeout) => {
                if pending.is_none() && offline {
                    pending = Some(Instant::now());
                }
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
        if pending.is_some_and(|at| at <= Instant::now()) {
            pending = None;
            let model = scan::build_model(&cfg, &desktop_dirs);
            let now_offline = model.portals.iter().any(|p| !p.available);
            if offline && !now_offline {
                // Ổ đĩa vừa cắm lại: theo dõi lại thư mục của nó.
                watcher = watch_all(&cfg, &desktop_dirs, &fs_tx).or(watcher);
            }
            offline = now_offline;
            if tx_model.send(model).is_err() {
                return;
            }
            wake();
        }
    }
}
