//! Dữ liệu mà giao diện hiển thị, do bộ quét (`engine/`) điền vào.

use std::path::PathBuf;
use std::time::SystemTime;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ItemKind {
    Folder,
    Document,
    Image,
    Video,
    Audio,
    App,
    Other,
}

#[derive(Clone, Debug)]
pub struct Item {
    /// Tên hiển thị (đã chuẩn hoá NFC).
    pub name: String,
    pub path: PathBuf,
    pub kind: ItemKind,
    pub modified: Option<SystemTime>,
}

impl Item {
    pub fn is_dir(&self) -> bool {
        self.kind == ItemKind::Folder
    }
}

/// Nhóm Desktop ảo (không di chuyển file gốc).
#[derive(Clone, Debug)]
pub struct Group {
    pub name: String,
    pub items: Vec<Item>,
}

/// Thư mục được ghim lên thanh pill.
#[derive(Clone, Debug)]
pub struct Portal {
    pub name: String,
    pub path: PathBuf,
    pub items: Vec<Item>,
    /// Đọc được thư mục không (ổ đĩa rút ra / mạng mất => false).
    pub available: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Model {
    /// Luôn đủ các nhóm theo thứ tự cố định (xem `engine::rules::GROUPS`); nhóm rỗng thì
    /// thanh pill không hiện. Nhờ vậy chỉ số tab không đổi khi một nhóm trống đi.
    pub groups: Vec<Group>,
    pub portals: Vec<Portal>,
    /// Thư mục Desktop đang hiển thị (của người dùng + Public).
    pub desktop_dirs: Vec<PathBuf>,
}

/// Tab trên thanh pill.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tab {
    Group(usize),
    Portal(usize),
}

impl Model {
    pub fn title(&self, tab: Tab) -> &str {
        match tab {
            Tab::Group(i) => self.groups.get(i).map(|g| g.name.as_str()).unwrap_or(""),
            Tab::Portal(i) => self.portals.get(i).map(|p| p.name.as_str()).unwrap_or(""),
        }
    }

    pub fn items(&self, tab: Tab) -> &[Item] {
        match tab {
            Tab::Group(i) => self.groups.get(i).map(|g| g.items.as_slice()).unwrap_or(&[]),
            Tab::Portal(i) => self.portals.get(i).map(|p| p.items.as_slice()).unwrap_or(&[]),
        }
    }

    /// Tab còn hiện trên thanh pill không (nhóm còn mục, Portal còn được ghim).
    pub fn has(&self, tab: Tab) -> bool {
        match tab {
            Tab::Group(i) => self.groups.get(i).is_some_and(|g| !g.items.is_empty()),
            Tab::Portal(i) => i < self.portals.len(),
        }
    }

    /// Mọi mục để tìm kiếm nhanh: (mục, nơi chứa).
    pub fn searchable(&self) -> impl Iterator<Item = (&Item, &str)> {
        let desktop = self.groups.iter().flat_map(|g| g.items.iter().map(|i| (i, "Desktop")));
        let portals = self.portals.iter().flat_map(|p| p.items.iter().map(move |i| (i, p.name.as_str())));
        desktop.chain(portals)
    }
}
