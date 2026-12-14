# YuuriTVG 0.5.0 · Bàn giao ngày 14/12/2026

## Chrome và Edge 0.5.0

Repo riêng tư [Yuuri-TVG](https://github.com/nguyenminhhieu19nht/Yuuri-TVG), nhánh `main`. Xem `docs/BROWSER.md`. `browser/` là tiện ích nạp thủ công trên từng trình duyệt. `crates/ytvg-app/src/browser.rs` tạo `YuuriBrowser.exe` độc lập, dùng stdin/stdout Native Messaging. Mỗi tab đang dịch có một tiến trình và cache riêng. Không ghi log vào stdout. Không dùng cache đĩa hoặc dịch vụ dự phòng. `browser/worker.js` cắt ảnh tab trước khi gửi. `content.js` tạo lớp phủ, chọn vùng và đọc trước TextTrack. Bản thử chỉ xét video trong tài liệu chính.

Máy này đã cập nhật `dist/YuuriTVG.exe` và đăng ký `dist/YuuriBrowser.exe` cho HKCU Chrome/Edge. Bản desktop cũ được giữ ở `dist/YuuriTVG-previous-0.4.0.exe`. Nếu còn tiến trình cũ đang ẩn, chọn Thoát rồi mở lại shortcut. Lần cài mới cần build release, cài OPUS, chạy `python scripts/browser.py` và Load unpacked thư mục `browser`. Khi đổi JS hãy tải lại tiện ích và trang đang dịch. Khi đổi Rust, dừng các phiên trước khi đăng ký lại. Gỡ bằng `python scripts/browser.py --remove` và gỡ tiện ích trong trình duyệt.

Đã qua 66 test Rust, check, fmt, clippy, locales, giao diện desktop và smoke WebView2/OPUS. Chạy `python -m playwright install chromium --no-shell`, `python scripts/verify-browser.py` và `python scripts/verify-browser.py --edge` sau khi đăng ký host. Đã thử dịch chữ, tua WebM với TextTrack, phục hồi phụ đề, cập nhật OCR và Esc trên trang dựng sẵn. Dùng `--screenshots` để tạo lại hình. Chưa thử game/phim thương mại hay dịch vụ trả phí.

## Bắt đầu ở đây

Repo Git `C:\Users\doget\Documents\LunaTranslator\YuuriTVG`, nhánh `main`. Mở `C:\Users\doget\Desktop\YuuriTVG.lnk` trỏ vào `dist\YuuriTVG.exe --hub`. Đây là bản phát triển tiếp từ bản sao `C:\Users\doget\Documents\YuuriTranslateVG`. Làm việc trong repo mới. Đọc AGENTS.md khi viết mã. TASK_BOARD.md ghi phạm vi từng nhóm. Bản triển khai nằm ngoài Git.

Mục tiêu là dịch game và video trên Windows x64, ưu tiên nhanh, bám vị trí, dễ đọc. UI PecoFence từ `C:\Users\doget\Documents\DayuanJiang\PecoFence\ui`, giữ Apache NOTICE. Các mẫu điều khiển tham khảo [Microsoft Fluent UI](https://github.com/microsoft/fluentui). Giao diện WebView2 đóng gói nội tuyến, không tải trang bên ngoài. CSS sáng/tối, Fluent/kính, chuỗi nguồn zh-CN, `locales/{vi,en}.json`. Mặc định mã nguồn en/Google, máy này đã đặt vi/OPUS Anh → Việt vì Google không khóa trả HTTP 429. `Thử dịch ngoại tuyến` dùng ảnh dựng sẵn và Windows OCR tiếng Anh. Ctrl+Alt+T gọi app, Alt+Q khoanh vùng, Alt+G chạy/dừng, Alt+F lớp phủ, Alt+C lịch sử. X ẩn, Thoát đóng hẳn.

## Kiến trúc và trạng thái

- `crates/ytvg-app/src` có `runtime.rs` điều phối Win32, `web.rs` dùng webview2-com, `pipeline.rs` chạy phiên nền và loại kết quả cũ bằng epoch. `jobs.rs` chạy dịch tay, chọn tệp, xuất JSON, thử ngoại tuyến. `ytvg-core` định nghĩa Config, IPC, Rect pixel vật lý có dấu. Đừng bỏ qua kiểm tra `--smoke` vì WebView2 báo URI mở đầu `data:text/html` nhưng tin nhắn đến từ `about:blank`.
- `ytvg-ocr` dùng GDI + Windows OCR, theo dõi chuyển động, màu và khung. Toàn màn hình dùng màn hình chính. Chọn cửa sổ trước khi khoanh tối đa 5 vùng tương đối. `ytvg-overlay` dùng DirectWrite/Direct2D, mặt nạ màu nền, co chữ và phụ đề kéo bằng Alt. Mặt nạ chưa phục dựng nền phức tạp hay nhận dạng chính xác phông gốc.
- `ytvg-llm` gom câu, bảo vệ biến, cache, fallback và 12 lựa chọn dịch vụ. OPUS dùng Python 3.13 + CTranslate2 qua pipe, mô hình en→vi nằm trong `dist/engine`. Các dịch vụ trả phí cần khóa mới do người dùng tự nhập. Không dùng lại khóa lộ ở chat. DPAPI tại `%APPDATA%\YuuriTVG\keys.dpapi`. `config.json`, cache tùy chọn `translations.json` và lịch sử xuất là dữ liệu riêng. Khi dùng portable thì cấu hình cạnh exe. `audio.rs` dùng WASAPI → Groq. Vision gửi vùng ảnh tới Gemini. Xem `docs/SETUP.md`.
- `luna.rs` nhận lời gốc từ bản chính thức LunaTranslator x64 v12.1.4.9 cài riêng trong `dist/LunaTranslator_x64`. Bật Network Service trong Luna và ghép cổng `2333`, đường dẫn `ws://127.0.0.1:2333/api/ws/text/origin`. Xem `docs/LUNA.md`. `localize.rs` tạo bản sao UTF-8 mới cho RPG Maker MV/MZ, từ điển JSON, CSV/TSV, TXT, SRT/VTT/ASS/SSA. Xem `docs/LOCALIZE.md`.

- `package.rs` quét tệp văn bản rời, giữ đường dẫn và SHA-256 theo lần quét. `jobs.rs` xử lý chọn tệp, tiến độ, hộp thoại xác nhận và đối chiếu tối đa 50 tệp. `localize.rs` hỗ trợ thêm PO số ít chưa dịch. Gói v1 gắn với đúng đường dẫn tuyệt đối đã quét. `YuuriTVG-package.json` có hash để phát hiện thay đổi và không có chữ ký. Chỉ dùng gói tự tạo. Sao lưu bên cạnh gói, thay từng tệp qua tệp tạm. Nếu lỗi, cố hoàn tác từng tệp theo thứ tự ngược. Mất điện giữa chừng có thể cần phục hồi thủ công.
- `ui/help.js` chứa bài hướng dẫn theo nhóm và liên kết F1 đến điều khiển. Khi thêm bài, sửa `locales/en.json` và `locales/vi.json`, kiểm tra `scripts/check-locales.py` và `scripts/verify-ui.py`. Cả `web.rs` và bản dựng Edge phải nhúng đủ `__HELP_JS__`, `__STUDIO_JS__` và `__FILM_HTML__`, `__FILM_JS__`, `__FILM_CSS__`. Kiểu chữ áp dụng cho lớp phủ và Rạp phim, không thay font tài nguyên game.

## Rạp phim và phụ đề trực tiếp 0.4.0

- Đọc `docs/CINEMA.md` để xem hướng dẫn Việt/Anh. `ui/film.{html,css,js}` phụ trách phát blob video cục bộ, chọn câu theo đồng hồ video, tìm/sửa, dịch trước 30/90/300 giây hoặc cả phim, song ngữ, tự chờ, độ lệch và xuất SRT. `film.rs` giữ một Router cho từng phiên, dùng session/batch để loại kết quả cũ. `jobs.rs` ghi SRT mới, tránh ghi đè. Timeline ở RAM, cần xuất trước khi thoát. Khi sửa UI, nhúng cả ba tệp trong `web.rs` và `scripts/verify-ui.py`.
- Chữ dính trên hình dùng decoder thứ hai tắt tiếng. Mỗi 400 ms lấy một dải ảnh xám gửi đến Windows OCR trên máy. Giới hạn đọc trước 25 giây khi chọn khoảng hữu hạn. Quét tuần tự từ vị trí bắt đầu, tua xa nên mở lại phim trước khi quét. Codec phụ thuộc WebView2, chưa tự tách track nhúng. Phiên thu âm hoặc chụp màn hình ở Trang chính hoạt động độc lập.
- `live.rs` tách quét màn hình khỏi dịch bằng `tokio::sync::watch`. Mặc định 80 ms, không chờ ổn định khi đổi câu. Câu mới ngắt future dịch mạng cũ. Chỉ kết quả cùng revision mới được hiện. Chú ý `mark_changed()` như trong AGENTS.md. OPUS nạp sớm, chế độ beam 1 tùy chọn, mặc định beam 2 vì tốc độ đo được dao động. `audio.rs` có Whisper Turbo tùy chọn, khoảng lặng 240 ms và đoạn tối đa 3 giây.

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
python scripts/check-release.py --opus --bench
```

Sau khi chọn Thoát, chép `target\release\YuuriTVG.exe` vào `dist` rồi chạy `dist\YuuriTVG.exe --demo` và `--smoke` với `Start-Process -Wait -PassThru` để xem ExitCode. Tạo lại shortcut bằng `--create-shortcut`. PowerShell máy này chặn tệp ps1 nên đã cài bằng lệnh trực tiếp, không đổi chính sách. `scripts/install.ps1` có tùy chọn `-WithLuna -OfflineVi` trên máy cho phép chạy script. Đừng xóa dist khi nâng cấp vì có mô hình và dữ liệu Luna.

Đã qua 64 test Rust, check/fmt/clippy, 426 chuỗi UI, Edge 3 độ rộng × 3 ngôn ngữ. `scripts/fixture.webm` là video tự dựng không âm thanh. `--smoke-film` chạy WebView2 → video → crop → Windows OCR → OPUS → nội dung SRT trong bộ nhớ. `--translate-file` kiểm tra ghi SRT trên đĩa. `--smoke`, `--smoke-film`, `--demo` trong dist đều trả 0. SHA-256 khớp release. Shortcut Desktop đúng. Bản cũ còn ở `dist/YuuriTVG-previous-20261214-132734.exe`. Nếu tiến trình cũ đang ẩn ở khay, chọn Thoát và mở lại shortcut để dùng 0.4.0.

Một lượt benchmark release với 12 câu tiếng Anh giả lập cho median OCR + OPUS sau nạp là 44 ms, tối đa 72 ms, dịch cả nhóm 12 câu với worker mới mất 1.1 giây. Kết quả dao động mạnh theo tải máy. Không tính chờ lấy mẫu hay vẽ lớp phủ. Chưa đo trên phim hoặc game thật, dịch vụ trả phí, âm thanh hay Gemini Vision. Ưu tiên tiếp theo là đo sai số thời gian OCR ở cảnh chuyển động, thử codec và phụ đề nhúng trên video được phép dùng.

## Prompt sao chép sang chat mới

> Đọc PROJECT_HANDOFF.md, TASK_BOARD.md, AGENTS.md, docs/BROWSER.md và docs/CINEMA.md trong C:\Users\doget\Documents\LunaTranslator\YuuriTVG, kiểm tra git status rồi tiếp tục từ bản 0.5.0 theo yêu cầu mới. Chủ động triển khai, kiểm tra bằng dữ liệu dựng sẵn, build, cập nhật dist và tài liệu bàn giao. Giữ UI ba ngôn ngữ, khóa DPAPI, file gốc và cấu hình cá nhân. Báo kết quả bằng tiếng Việt, phân biệt rõ phần đã đo với phần chưa thử thực tế.
