//! Cấu hình người dùng: `%APPDATA%\PillDesk\config.toml`.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sort {
    #[default]
    Name,
    Modified,
    Kind,
}

impl Sort {
    pub fn next(self) -> Self {
        match self {
            Sort::Name => Sort::Modified,
            Sort::Modified => Sort::Kind,
            Sort::Kind => Sort::Name,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Sort::Name => "Tên",
            Sort::Modified => "Mới sửa",
            Sort::Kind => "Loại",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortalCfg {
    /// Tên hiện trên thanh pill; bỏ trống = tên thư mục.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub path: PathBuf,
}

impl PortalCfg {
    pub fn display_name(&self) -> String {
        self.name.clone().filter(|n| !n.trim().is_empty()).unwrap_or_else(|| {
            self.path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| self.path.to_string_lossy().into_owned())
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Ẩn icon gốc trên Desktop của Windows khi PillDesk đang chạy (thoát app thì hiện lại).
    pub hide_desktop_icons: bool,
    pub sort: Sort,
    #[serde(rename = "portals")]
    pub portals: Vec<PortalCfg>,
}

impl Default for Config {
    fn default() -> Self {
        Self { hide_desktop_icons: true, sort: Sort::Name, portals: Vec::new() }
    }
}

const HEADER: &str = "# Cấu hình PillDesk. Sửa xong chọn \"Nạp lại cấu hình\" ở menu khay.\n\
# hide_desktop_icons: ẩn icon gốc trên Desktop khi PillDesk chạy (true/false)\n\
# sort: name | modified | kind\n\
# Ghim thư mục (Folder Portal):\n\
# [[portals]]\n\
# name = \"Công việc\"   # bỏ dòng này thì lấy tên thư mục\n\
# path = 'D:\\Công việc'\n\n";

pub fn path() -> PathBuf {
    #[cfg(windows)]
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    #[cfg(not(windows))]
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("PillDesk").join("config.toml")
}

/// Đọc cấu hình; chưa có file thì tạo file mặc định. File hỏng => dùng mặc định và báo lỗi.
pub fn load() -> (Config, Option<String>) {
    let p = path();
    match std::fs::read_to_string(&p) {
        Ok(text) => match toml::from_str::<Config>(&text) {
            Ok(cfg) => (cfg, None),
            Err(e) => (Config::default(), Some(format!("config.toml lỗi: {e}"))),
        },
        Err(_) => {
            let cfg = Config::default();
            let _ = save(&cfg);
            (cfg, None)
        }
    }
}

pub fn save(cfg: &Config) -> std::io::Result<()> {
    let p = path();
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let body = toml::to_string_pretty(cfg).map_err(std::io::Error::other)?;
    // Ghi ra file tạm rồi đổi tên: tắt máy giữa chừng cũng không hỏng file cũ.
    let tmp = p.with_extension("toml.tmp");
    std::fs::write(&tmp, format!("{HEADER}{body}"))?;
    std::fs::rename(&tmp, &p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_defaults() {
        let cfg = Config {
            hide_desktop_icons: false,
            sort: Sort::Modified,
            portals: vec![
                PortalCfg { name: Some("Công việc".into()), path: PathBuf::from(r"D:\Công việc") },
                PortalCfg { name: None, path: PathBuf::from(r"E:\Hồ sơ 2026") },
            ],
        };
        let text = format!("{HEADER}{}", toml::to_string_pretty(&cfg).unwrap());
        assert_eq!(toml::from_str::<Config>(&text).unwrap(), cfg);
        // File thiếu mục => giá trị mặc định.
        let partial: Config = toml::from_str("[[portals]]\npath = 'D:\\A'\n").unwrap();
        assert!(partial.hide_desktop_icons);
        assert_eq!(partial.portals[0].display_name(), if cfg!(windows) { "A" } else { "D:\\A" });
        assert_eq!(cfg.portals[1].display_name(), if cfg!(windows) { "Hồ sơ 2026" } else { r"E:\Hồ sơ 2026" });
    }
}
