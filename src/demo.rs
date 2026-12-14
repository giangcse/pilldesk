//! Dữ liệu mẫu cho bản xem trước giao diện (Linux/macOS). Bản Windows dùng dữ liệu thật.

use std::path::PathBuf;

use crate::model::{Group, Item, ItemKind, Model, Portal};

fn items(list: &[(&str, ItemKind)]) -> Vec<Item> {
    list.iter()
        .map(|&(name, kind)| Item { name: name.to_string(), path: PathBuf::from("/demo").join(name), kind, modified: None })
        .collect()
}

pub fn model() -> Model {
    use ItemKind::*;
    Model {
        groups: vec![
            Group {
                name: "Dự án".into(),
                items: items(&[
                    ("Dự án Hạ tầng số 2026", Folder),
                    ("2026_Báo giá VNPT", Folder),
                    ("Hồ sơ thầu Cần Thơ", Folder),
                    ("Dự án rút gọn link", Folder),
                    ("2026_Kế hoạch Q1", Folder),
                    ("Hồ sơ nghiệm thu", Folder),
                ]),
            },
            Group {
                name: "Tài liệu".into(),
                items: items(&[
                    ("Báo cáo tổng hợp tháng 11.xlsx", Document),
                    ("Hợp đồng nguyên tắc.docx", Document),
                    ("Biên bản bàn giao.pdf", Document),
                    ("Danh sách đối tác.csv", Document),
                    ("Ghi chú họp giao ban.txt", Document),
                    ("Kế hoạch triển khai hạ tầng số.pptx", Document),
                    ("Dự toán chi tiết.xls", Document),
                    ("Quy trình phê duyệt báo giá.pdf", Document),
                ]),
            },
            Group {
                name: "Media".into(),
                items: items(&[
                    ("Ảnh khảo sát trạm.jpg", Image),
                    ("Sơ đồ mạng.png", Image),
                    ("Logo.svg", Image),
                    ("Video hướng dẫn.mp4", Video),
                ]),
            },
            Group {
                name: "Ứng dụng".into(),
                items: items(&[
                    ("Visual Studio Code.lnk", App),
                    ("Zalo.lnk", App),
                    ("Google Chrome.lnk", App),
                    ("Postman.lnk", App),
                    ("Cổng thông tin nội bộ.url", App),
                    ("FastFind.exe", App),
                ]),
            },
            Group { name: "Khác".into(), items: Vec::new() },
        ],
        portals: vec![
            Portal {
                name: "Công việc".into(),
                path: r"D:\Công việc".into(),
                available: true,
                items: items(&[
                    ("Dự án 2026", Folder),
                    ("Báo giá", Folder),
                    ("Hợp đồng", Folder),
                    ("Mẫu biểu", Folder),
                    ("Tờ trình phê duyệt.docx", Document),
                    ("Tiến độ triển khai.xlsx", Document),
                    ("Ảnh hiện trường.zip", Other),
                    ("Danh bạ đối tác.xlsx", Document),
                    ("Sơ đồ tổ chức.png", Image),
                    ("Hướng dẫn nội bộ.pdf", Document),
                    ("Lịch công tác.xlsx", Document),
                    ("Biểu mẫu thanh toán.docx", Document),
                ]),
            },
            Portal {
                name: "Hồ sơ 2026".into(),
                path: r"E:\Hồ sơ 2026".into(),
                available: true,
                items: items(&[
                    ("Tháng 01", Folder),
                    ("Tháng 02", Folder),
                    ("Tháng 03", Folder),
                    ("Tổng hợp quý I.xlsx", Document),
                ]),
            },
        ],
        desktop_dirs: Vec::new(),
    }
}
