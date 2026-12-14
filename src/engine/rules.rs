//! Quy tắc phân loại: đuôi file -> loại -> nhóm Desktop.

use crate::model::ItemKind;

/// Các nhóm Desktop, theo thứ tự hiện trên thanh pill.
pub const GROUPS: [&str; 5] = ["Dự án", "Tài liệu", "Media", "Ứng dụng", "Khác"];

pub fn kind_of(name: &str, is_dir: bool) -> ItemKind {
    if is_dir {
        return ItemKind::Folder;
    }
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "pdf" | "doc" | "docx" | "docm" | "dot" | "dotx" | "rtf" | "odt" | "txt" | "md" | "xls" | "xlsx" | "xlsm"
        | "xlsb" | "csv" | "ods" | "ppt" | "pptx" | "pps" | "ppsx" | "odp" | "xml" | "json" | "log" | "epub" => {
            ItemKind::Document
        }
        "jpg" | "jpeg" | "png" | "gif" | "bmp" | "webp" | "heic" | "heif" | "tif" | "tiff" | "svg" | "ico" | "psd"
        | "ai" | "raw" | "cr2" | "nef" | "dng" => ItemKind::Image,
        "mp4" | "mkv" | "mov" | "avi" | "wmv" | "flv" | "webm" | "m4v" | "3gp" | "mpg" | "mpeg" => ItemKind::Video,
        "mp3" | "wav" | "flac" | "aac" | "m4a" | "ogg" | "wma" | "opus" => ItemKind::Audio,
        "lnk" | "url" | "exe" | "appref-ms" | "msc" | "bat" | "cmd" | "ps1" => ItemKind::App,
        _ => ItemKind::Other,
    }
}

/// Nhóm Desktop (chỉ số trong `GROUPS`) của một loại.
pub fn group_of(kind: ItemKind) -> usize {
    match kind {
        ItemKind::Folder => 0,
        ItemKind::Document => 1,
        ItemKind::Image | ItemKind::Video | ItemKind::Audio => 2,
        ItemKind::App => 3,
        ItemKind::Other => 4,
    }
}

/// File không bao giờ hiện (giống Explorer khi ẩn file hệ thống).
pub fn is_ignored(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    matches!(lower.as_str(), "desktop.ini" | "thumbs.db" | ".ds_store") || lower.starts_with("~$")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify() {
        assert_eq!(kind_of("Dự án", true), ItemKind::Folder);
        assert_eq!(kind_of("Báo cáo.XLSX", false), ItemKind::Document);
        assert_eq!(kind_of("Zalo.lnk", false), ItemKind::App);
        assert_eq!(kind_of("anh.HEIC", false), ItemKind::Image);
        assert_eq!(kind_of("clip.mp4", false), ItemKind::Video);
        assert_eq!(kind_of("README", false), ItemKind::Other);
        assert_eq!(group_of(ItemKind::Audio), 2);
        assert!(is_ignored("desktop.ini") && is_ignored("~$Báo cáo.docx") && !is_ignored("a.docx"));
    }
}
