# YuuriTVG 0.2.0 · Bàn giao ngày 13/12/2026

## Bắt đầu ở đây

Repo Git `C:\Users\doget\Documents\LunaTranslator\YuuriTVG`, nhánh `main`. Mở `C:\Users\doget\Desktop\YuuriTVG.lnk` trỏ vào `dist\YuuriTVG.exe --hub`. Đây là bản phát triển tiếp từ bản sao `C:\Users\doget\Documents\YuuriTranslateVG`. Làm việc trong repo mới. Đọc AGENTS.md khi viết mã. TASK_BOARD.md ghi phạm vi từng nhóm. Bản triển khai nằm ngoài Git.

Mục tiêu là dịch game và video trên Windows x64, ưu tiên nhanh, bám vị trí, dễ đọc. UI PecoFence từ `C:\Users\doget\Documents\DayuanJiang\PecoFence\ui`, giữ Apache NOTICE. Các mẫu điều khiển tham khảo [Microsoft Fluent UI](https://github.com/microsoft/fluentui). Giao diện WebView2 đóng gói nội tuyến, không tải trang bên ngoài. CSS sáng/tối, Fluent/kính, chuỗi nguồn zh-CN, `locales/{vi,en}.json`. Mặc định mã nguồn en/Google, máy này đã đặt vi/OPUS Anh → Việt vì Google không khóa trả HTTP 429. `Thử dịch ngoại tuyến` dùng ảnh dựng sẵn và Windows OCR tiếng Anh. Ctrl+Alt+T gọi app, Alt+Q khoanh vùng, Alt+G chạy/dừng, Alt+F lớp phủ, Alt+C lịch sử. X ẩn, Thoát đóng hẳn.

## Kiến trúc và trạng thái

- `crates/ytvg-app/src` có `runtime.rs` điều phối Win32, `web.rs` dùng webview2-com, `pipeline.rs` chạy phiên nền và loại kết quả cũ bằng epoch. `jobs.rs` chạy dịch tay, chọn tệp, xuất JSON, thử ngoại tuyến. `ytvg-core` định nghĩa Config, IPC, Rect pixel vật lý có dấu. Đừng bỏ qua kiểm tra `--smoke` vì WebView2 báo URI mở đầu `data:text/html` nhưng tin nhắn đến từ `about:blank`.
- `ytvg-ocr` dùng GDI + Windows OCR, theo dõi chuyển động, màu và khung. Toàn màn hình dùng màn hình chính. Chọn cửa sổ trước khi khoanh tối đa 5 vùng tương đối. `ytvg-overlay` dùng DirectWrite/Direct2D, mặt nạ màu nền, co chữ và phụ đề kéo bằng Alt. Mặt nạ chưa phục dựng nền phức tạp hay nhận dạng chính xác phông gốc.
- `ytvg-llm` gom câu, bảo vệ biến, cache, fallback và 12 lựa chọn dịch vụ. OPUS dùng Python 3.13 + CTranslate2 qua pipe, mô hình en→vi nằm trong `dist/engine`. Các dịch vụ trả phí cần khóa mới do người dùng tự nhập. Không dùng lại khóa lộ ở chat. DPAPI tại `%APPDATA%\YuuriTVG\keys.dpapi`. `config.json`, cache tùy chọn `translations.json` và lịch sử xuất là dữ liệu riêng. Khi dùng portable thì cấu hình cạnh exe. `audio.rs` dùng WASAPI → Groq. Vision gửi vùng ảnh tới Gemini. Xem `docs/SETUP.md`.
- `luna.rs` nhận lời gốc từ bản chính thức LunaTranslator x64 v12.1.4.9 cài riêng trong `dist/LunaTranslator_x64`. Bật Network Service trong Luna và ghép cổng `2333`, đường dẫn `ws://127.0.0.1:2333/api/ws/text/origin`. Xem `docs/LUNA.md`. `localize.rs` tạo bản sao UTF-8 mới cho RPG Maker MV/MZ, từ điển JSON, CSV/TSV, TXT, SRT/VTT/ASS/SSA. Xem `docs/LOCALIZE.md`.

## Xác minh và phát triển tiếp

Chạy từng dòng từ repo. Rust 2024 MSVC, Windows SDK, WebView2, Python 3.13, Edge và Playwright. Trên máy mới chạy `python scripts/setup-offline.py` để dựng engine trước kiểm tra OPUS.

```powershell
cargo check --workspace --locked
cargo test --workspace --locked
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
python scripts/check-locales.py
python scripts/verify-ui.py
cargo build --release --locked -j 3
python scripts/check-release.py --opus
```

Sau khi chọn Thoát, chép `target\release\YuuriTVG.exe` vào `dist` rồi chạy `dist\YuuriTVG.exe --demo` và `--smoke` với `Start-Process -Wait -PassThru` để xem ExitCode. Tạo lại shortcut bằng `--create-shortcut`. PowerShell máy này chặn tệp ps1 nên đã cài bằng lệnh trực tiếp, không đổi chính sách. `scripts/install.ps1` có tùy chọn `-WithLuna -OfflineVi` trên máy cho phép chạy script. Đừng xóa dist khi nâng cấp vì có mô hình và dữ liệu Luna.

Đã qua 54 test Rust, lint, 148 khóa dịch, Edge trên 3 độ rộng × 3 ngôn ngữ, WebView2 thực, mẫu SRT và JSON RPG Maker. `--demo` nhận dạng và dịch “Start game” thành “Bắt đầu trò chơi”, hiển thị qua DirectWrite. Lần chạy nguội mất 1544 ms trước khi vẽ. Chưa đo trên game thật. WebSocket đã thử máy chủ giả, chưa chạy game qua Luna. Chưa thử API có khóa, Groq âm thanh hoặc Gemini Vision với dữ liệu thật. Việc tiếp theo có giá trị nhất là đo độ trễ sau khi nạp mô hình, kiểm tra bám chữ trong game cụ thể, cải thiện nền chuyển động và gộp cache giữa các phiên.

## Prompt sao chép sang chat mới

> Đọc PROJECT_HANDOFF.md và AGENTS.md trong C:\Users\doget\Documents\LunaTranslator\YuuriTVG, kiểm tra git status rồi tiếp tục từ bản 0.2.0 theo yêu cầu mới. Chủ động triển khai, kiểm tra bằng dữ liệu dựng sẵn, build, cập nhật dist và tài liệu bàn giao. Giữ UI ba ngôn ngữ, khóa DPAPI, file gốc và cấu hình cá nhân. Báo kết quả bằng tiếng Việt, phân biệt rõ phần đã đo với phần chưa thử thực tế.
