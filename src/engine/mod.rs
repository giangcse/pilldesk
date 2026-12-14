//! Lõi dữ liệu, không phụ thuộc giao diện hay Win32: cấu hình, phân loại, quét thư mục,
//! theo dõi thay đổi, tìm kiếm không dấu. Chạy (và test) được trên mọi hệ điều hành.

pub mod config;
pub mod rules;
pub mod scan;
pub mod search;
pub mod worker;
