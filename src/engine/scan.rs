//! Đọc thư mục -> danh sách mục (chỉ một cấp, không đệ quy), dựng Model từ cấu hình.

use std::cmp::Ordering;
use std::path::{Path, PathBuf};

use unicode_normalization::UnicodeNormalization;

use super::config::{Config, Sort};
use super::{rules, search};
use crate::model::{Group, Item, Model, Portal};

/// Thư mục quá lớn: chỉ lấy chừng này mục (thanh pill không phải trình quản lý file).
pub const MAX_ENTRIES: usize = 5000;

#[cfg(windows)]
fn is_hidden(meta: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const HIDDEN: u32 = 0x2;
    const SYSTEM: u32 = 0x4;
    meta.file_attributes() & (HIDDEN | SYSTEM) != 0
}

#[cfg(not(windows))]
fn is_hidden(_meta: &std::fs::Metadata) -> bool {
    false
}

/// So sánh tên kiểu Explorer: không phân biệt hoa thường, số so theo giá trị ("2" < "10").
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let mut na = String::new();
                while let Some(c) = a.peek().copied().filter(char::is_ascii_digit) {
                    na.push(c);
                    a.next();
                }
                let mut nb = String::new();
                while let Some(c) = b.peek().copied().filter(char::is_ascii_digit) {
                    nb.push(c);
                    b.next();
                }
                let (ta, tb) = (na.trim_start_matches('0'), nb.trim_start_matches('0'));
                let ord = ta.len().cmp(&tb.len()).then_with(|| ta.cmp(tb));
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            (Some(x), Some(y)) => {
                let ord = x.to_lowercase().cmp(y.to_lowercase());
                if ord != Ordering::Equal {
                    return ord;
                }
                a.next();
                b.next();
            }
        }
    }
}

/// Khoá so sánh tên: bỏ dấu (để "Ảnh" đứng cạnh "anh" như Explorer tiếng Việt) + so số tự nhiên.
#[derive(PartialEq, Eq)]
struct NameKey(String);

impl Ord for NameKey {
    fn cmp(&self, other: &Self) -> Ordering {
        natural_cmp(&self.0, &other.0)
    }
}
impl PartialOrd for NameKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Thư mục luôn đứng trước, rồi theo cách sắp xếp đã chọn.
pub fn sort_items(items: &mut [Item], sort: Sort) {
    use std::cmp::Reverse;
    let name = |i: &Item| (NameKey(search::fold(&i.name)), i.name.clone());
    match sort {
        Sort::Name => items.sort_by_cached_key(|i| (Reverse(i.is_dir()), name(i))),
        Sort::Modified => items.sort_by_cached_key(|i| (Reverse(i.is_dir()), Reverse(i.modified), name(i))),
        Sort::Kind => items.sort_by_cached_key(|i| {
            let ext = i.name.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default();
            (Reverse(i.is_dir()), rules::group_of(i.kind), ext, name(i))
        }),
    }
}

/// Đọc các mục con trực tiếp của `dir` (bỏ file ẩn/hệ thống, desktop.ini...).
pub fn read_dir(dir: &Path, sort: Sort) -> std::io::Result<Vec<Item>> {
    let mut items = Vec::new();
    for entry in std::fs::read_dir(dir)?.flatten() {
        if items.len() >= MAX_ENTRIES {
            break;
        }
        let raw = entry.file_name().to_string_lossy().into_owned();
        if rules::is_ignored(&raw) {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        if is_hidden(&meta) {
            continue;
        }
        // Lối tắt tới thư mục vẫn là lối tắt (.lnk); thư mục thật thì is_dir.
        let is_dir = meta.is_dir();
        // Tên copy từ macOS hay ở dạng NFD (dấu rời): chuẩn hoá về NFC để hiển thị và so khớp đúng.
        let name: String = raw.nfc().collect();
        items.push(Item { kind: rules::kind_of(&name, is_dir), name, path: entry.path(), modified: meta.modified().ok() });
    }
    sort_items(&mut items, sort);
    Ok(items)
}

/// Dựng toàn bộ dữ liệu hiển thị: các nhóm Desktop + các Folder Portal.
pub fn build_model(cfg: &Config, desktop_dirs: &[PathBuf]) -> Model {
    let mut groups: Vec<Group> = rules::GROUPS.iter().map(|n| Group { name: n.to_string(), items: Vec::new() }).collect();
    for dir in desktop_dirs {
        for item in read_dir(dir, cfg.sort).unwrap_or_default() {
            groups[rules::group_of(item.kind)].items.push(item);
        }
    }
    // Desktop chung (Public) trộn với Desktop riêng: sắp lại cả nhóm.
    for g in &mut groups {
        sort_items(&mut g.items, cfg.sort);
    }
    let portals = cfg
        .portals
        .iter()
        .map(|p| {
            let read = read_dir(&p.path, cfg.sort);
            Portal { name: p.display_name(), path: p.path.clone(), available: read.is_ok(), items: read.unwrap_or_default() }
        })
        .collect();
    Model { groups, portals, desktop_dirs: desktop_dirs.to_vec() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ItemKind;

    fn item(name: &str, kind: ItemKind, secs: u64) -> Item {
        Item {
            name: name.into(),
            path: PathBuf::from(name),
            kind,
            modified: Some(std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs)),
        }
    }

    #[test]
    fn natural_order() {
        let mut v = vec!["Tập 10", "tập 2", "Tập 1", "ảnh", "Báo cáo"];
        v.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(v, ["Báo cáo", "Tập 1", "tập 2", "Tập 10", "ảnh"]);
        // Sắp theo tên (bỏ dấu): "ảnh" đứng cạnh chữ a.
        let mut items: Vec<Item> = v.iter().map(|n| item(n, ItemKind::Other, 0)).collect();
        sort_items(&mut items, Sort::Name);
        let names: Vec<&str> = items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["ảnh", "Báo cáo", "Tập 1", "tập 2", "Tập 10"]);
    }

    #[test]
    fn folders_first_then_sort() {
        let mut v = vec![
            item("b.docx", ItemKind::Document, 30),
            item("Zeta", ItemKind::Folder, 10),
            item("a.png", ItemKind::Image, 20),
        ];
        sort_items(&mut v, Sort::Name);
        assert_eq!(v.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(), ["Zeta", "a.png", "b.docx"]);
        sort_items(&mut v, Sort::Modified);
        assert_eq!(v.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(), ["Zeta", "b.docx", "a.png"]);
        sort_items(&mut v, Sort::Kind);
        assert_eq!(v.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(), ["Zeta", "b.docx", "a.png"]);
    }

    #[test]
    fn scan_real_dir_and_group() {
        let dir = std::env::temp_dir().join(format!("pilldesk-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Dự án A")).unwrap();
        for f in ["Báo cáo.xlsx", "Zalo.lnk", "anh.jpg", "desktop.ini", "data.zip"] {
            std::fs::write(dir.join(f), b"x").unwrap();
        }
        // Tên NFD (dấu rời) phải được chuẩn hoá về NFC.
        let nfd: String = "Hồ sơ.pdf".nfd().collect();
        std::fs::write(dir.join(&nfd), b"x").unwrap();

        let cfg = Config {
            portals: vec![
                super::super::config::PortalCfg { name: None, path: dir.clone() },
                super::super::config::PortalCfg { name: Some("Mất".into()), path: dir.join("không-có") },
            ],
            ..Config::default()
        };
        let m = build_model(&cfg, std::slice::from_ref(&dir));
        let names = |g: usize| m.groups[g].items.iter().map(|i| i.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(0), ["Dự án A"]);
        assert_eq!(names(1), ["Báo cáo.xlsx", "Hồ sơ.pdf"]);
        assert_eq!(names(2), ["anh.jpg"]);
        assert_eq!(names(3), ["Zalo.lnk"]);
        assert_eq!(names(4), ["data.zip"]);
        assert_eq!(m.portals[0].items.len(), 6);
        assert!(m.portals[0].available && !m.portals[1].available);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
