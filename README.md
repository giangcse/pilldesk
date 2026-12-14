# PillDesk

Khối **"Dynamic Island"** đen tuyền neo ở cạnh trên giữa màn hình Windows 11 (giống iPhone). App gom nhóm icon Desktop (chỉ ảo hoá hiển thị, không di chuyển file) và ghim **Folder Portal** từ các ổ D:, E:… Viết **100% Rust** với `eframe`/`egui`, không dùng WebView, Tauri hay Electron.

Mục tiêu: **RAM < 30 MB**, **CPU ~0% khi rảnh**, đóng gói thành **1 file `.exe`**.

## Trạng thái: bản 0.3.0 — giao diện Dynamic Island

| Phase | Nội dung | Trạng thái |
|---|---|---|
| 1 | Cửa sổ trong suốt không viền, font tiếng Việt, neo giữa cạnh trên, khay hệ thống, co giãn cửa sổ, 0% CPU khi rảnh | **Xong** |
| 2 | Quét Desktop + Folder Portal (`config.toml`), `notify` theo dõi realtime, chuẩn hoá NFC, icon Windows thật + LRU cache | **Xong** |
| 3 | Nút `+` ghim thư mục, duyệt thư mục con, Quick Search không dấu (`Alt+Space`), mở file, menu chuột phải | **Xong** |
| 4 | Ẩn/hiện icon Desktop gốc, tự khởi động cùng Windows | **Xong** |
| 4 | Kéo thả (ảo hoá cho nhóm, di chuyển/copy thật cho Portal) | Chưa |

## Cách dùng

- **Khối island** có 3 dạng, chuyển qua lại bằng hiệu ứng lò xo (giãn ra, hơi nảy rồi dừng):
  - **Tự ẩn/hiện:** khối ẩn khi khởi động và tự ẩn sau khi chuột rời đi; rê chuột vào vùng giữa mép trên màn hình để hiện lại. Có thể bật/tắt thủ công bằng menu khay.
  - **Thu gọn:** viên liquid glass trong suốt "Desktop · số mục", có sắc xanh nhẹ, viền và phản quang mềm. Có file mới trên Desktop thì viên giãn ra báo tên file trong 4 giây.
  - **Thanh tab:** rê chuột vào viên thì nó giãn ngang thành hàng tab.
  - **Thẻ:** rê lên một tab (0,28 giây) hoặc bấm vào thì cả khối phình xuống thành thẻ chứa nội dung; nội dung lộ dần theo khối.
- **Hàng tab** hiện các nhóm Desktop có file: **Dự án** (thư mục), **Tài liệu**, **Media** (ảnh, video, nhạc), **Ứng dụng** (lối tắt, .exe), **Khác**. Nhóm trống thì ẩn. Sau vạch ngăn là các **thư mục đã ghim**.
- **Bấm** tab để ghim thẻ lại (bấm ra ngoài hoặc `Esc` để đóng); mở bằng rê chuột thì tự đóng khi chuột rời đi.
- Trong bảng:
  - **bấm file** để mở bằng ứng dụng mặc định;
  - **bấm thư mục** để xem bên trong (nút ‹ hoặc `Esc` để quay lại);
  - **chuột phải** để mở menu: Mở, Mở vị trí file, Ghim lên thanh Pill, Sao chép đường dẫn.
- Nút đáy bảng: **Mở trong Explorer**, **Sắp xếp** (Tên → Mới sửa → Loại), **Bỏ ghim** (với thư mục ghim).
- Nút **+** trên thanh pill: chọn thư mục để ghim. Chuột phải vào tab thư mục ghim để mở hoặc bỏ ghim.
- **Tìm nhanh:** `Alt+Space` hoặc nút kính lúp. Gõ không cần dấu ("bao cao" tìm ra "Báo cáo…"), `↑ ↓` để chọn, `Enter` để mở, `Ctrl+Enter` để mở vị trí file, `Esc` để đóng. Tìm trong Desktop và các thư mục ghim (một cấp).
- **Icon gốc trên Desktop** được ẩn khi PillDesk chạy và **hiện lại khi thoát** (bật/tắt ở menu khay: "Ẩn icon gốc trên Desktop"). File trên Desktop không bị di chuyển hay sửa.
- **Menu khay:** Ẩn/Hiện thanh Pill, Ẩn icon gốc trên Desktop, Ghim thư mục, Mở file cấu hình, Nạp lại cấu hình, Khởi động cùng Windows, Thoát.

### File cấu hình

`%APPDATA%\PillDesk\config.toml` (tự tạo ở lần chạy đầu):

```toml
hide_desktop_icons = true   # ẩn icon gốc trên Desktop khi PillDesk chạy
sort = "name"               # name | modified | kind

[[portals]]
name = "Công việc"          # bỏ dòng này thì lấy tên thư mục
path = 'D:\Công việc'

[[portals]]
path = 'E:\Hồ sơ 2026'
```

Sửa xong chọn **Nạp lại cấu hình** ở menu khay.

> Nếu PillDesk bị tắt ngang (Task Manager, mất điện) khi icon đang ẩn: chạy lại PillDesk rồi thoát bằng menu khay, hoặc chuột phải Desktop > **Xem** > **Hiện biểu tượng màn hình nền**.

## Cấu trúc dự án

```
pilldesk/
├─ Cargo.toml              # profile release tối ưu kích thước
├─ build.rs                # nhúng manifest: asInvoker, Per-Monitor DPI v2
└─ src/
   ├─ main.rs              # chỉ cho chạy 1 bản, khởi động eframe
   ├─ app.rs               # trạng thái pill / bảng / tìm nhanh, tương tác, co giãn cửa sổ
   ├─ layout.rs            # hình học khối island (thu gọn / thanh / thẻ), cửa sổ cố định — có unit test
   ├─ model.rs             # Item / Group / Portal / Tab
   ├─ demo.rs, preview.rs  # bản xem trước giao diện cho Linux/macOS
   ├─ engine/              # lõi dữ liệu, chạy và test được trên mọi hệ điều hành
   │  ├─ config.rs         # serde + toml, [[portals]], ghi an toàn (file tạm + đổi tên)
   │  ├─ rules.rs          # đuôi file -> loại -> nhóm Desktop
   │  ├─ scan.rs           # đọc thư mục, bỏ file ẩn/hệ thống/desktop.ini, NFC, sắp xếp tự nhiên không dấu
   │  ├─ search.rs         # tìm không dấu, chấm điểm
   │  └─ worker.rs         # luồng nền: notify + gom sự kiện, thử lại Portal mất kết nối
   ├─ ui/                  # chỉ dùng egui, không đụng Win32
   │  ├─ theme.rs, glass.rs (bóng đổ), icons.rs
   │  ├─ island.rs         # nền khối đen, nội dung thu gọn, thông báo file mới
   │  ├─ spring.rs         # lò xo tắt dần cho hiệu ứng co giãn — có unit test
   │  ├─ pill.rs           # hàng tab
   │  ├─ popover.rs        # thân thẻ: lưới (3–6 cột tuỳ bề rộng), đường dẫn thư mục con, nút đáy
   │  └─ search.rs         # thân thẻ tìm nhanh
   └─ platform/            # mọi lời gọi Win32 nằm ở đây
      ├─ window.rs         # tool window, vị trí, vùng cắt, phím tắt Alt+Space
      ├─ shell.rs          # Desktop thật (kể cả OneDrive), mở file, mở vị trí, clipboard, chọn thư mục, menu chuột phải
      ├─ icons.rs          # icon/ảnh thu nhỏ thật (IShellItemImageFactory) + LRU cache, luồng riêng
      ├─ native_input.rs   # ô nhập EDIT gốc (gõ tiếng Việt đúng với Unikey/EVKey/Telex)
      ├─ desktop_icons.rs  # ẩn/hiện icon gốc trên Desktop
      ├─ autostart.rs      # HKCU\...\Run
      ├─ tray.rs, single_instance.rs
```

## Build và chạy

Cần Rust 1.95 trở lên (`rustup update`).

```powershell
cargo build --release
.\target\release\pilldesk.exe
```

`cargo run` (bản debug) có thêm cửa sổ console. Chạy test (mọi hệ điều hành): `cargo test`.

Trên Linux/macOS, `cargo run` mở **bản xem trước** giao diện. `PILLDESK_OPEN` = trống (thu gọn) / `bar` / `act` (thông báo) / `0..n` (thẻ của tab) / `"s:từ khoá"` (tìm nhanh); `PILLDESK_DESKTOP=<thư mục>` dùng dữ liệu thật; `PILLDESK_ANIM=1` chạy hiệu ứng lò xo.

## Về cửa sổ

Cửa sổ có kích thước **cố định** (đủ chứa thẻ lớn nhất) và trong suốt; chỉ phần khối được giữ lại bằng window region nên chỗ trống không chặn click. Khi khối tự ẩn, chỉ vùng rê chuột nhỏ ở giữa mép trên còn nhận tương tác. Nhờ cửa sổ không đổi cỡ khi khối co giãn, hiệu ứng mượt và không chớp. Bề mặt liquid glass được dựng bằng các lớp màu trong suốt, phản quang và viền sáng; không chụp màn hình để làm kính mờ.

## Đã kiểm tra

- Lõi dữ liệu (quét, phân loại, sắp xếp, tìm không dấu, cấu hình, theo dõi file thay đổi): unit test + chạy thật trong bản xem trước, kể cả thêm file lúc đang chạy.
- Giao diện: ảnh chụp bản xem trước (cùng mã vẽ egui).
- Hiệu ứng lò xo: unit test (dừng hẳn, vượt đích dưới 6%) + chụp từng khung hình trong bản xem trước.
- Phần Win32: biên dịch chéo, `cargo clippy` sạch — **chưa chạy trên Windows thật**. Cần để ý: hiệu ứng có mượt không, ẩn/hiện icon Desktop, icon thật hiện ra, `Alt+Space` + gõ tiếng Việt, menu chuột phải, hộp chọn thư mục.
