# 0.5.0 · 2026-12-14

- Thêm [tiện ích Chrome/Edge](docs/BROWSER.md) dịch trước phụ đề HTML5, khoanh vùng OCR và dịch chữ đã chọn. Chỉnh giao diện song ngữ, cỡ chữ và vị trí. Kết nối trực tiếp với YuuriBrowser trên Windows.
- Added the [Chrome/Edge extension](docs/BROWSER.md#english) with HTML5 caption prefetch, OCR regions, text selection and configurable bilingual overlays. Native Messaging connects directly to YuuriBrowser on Windows.

# 0.4.0 · 2026-12-14

Rạp phim phát video cục bộ, dịch trước SRT/VTT/ASS/SSA và quét trước chữ dính vào hình bằng Windows OCR. Thêm đồng bộ theo thời gian phát, chờ khi chậm, song ngữ, tua theo câu, lặp câu, sửa và xuất SRT. Phụ đề trực tiếp ưu tiên khung hình mới, lọc màu chữ, nạp sớm OPUS và đo thời gian. Thêm Whisper Turbo tùy chọn và hướng dẫn F1.

Cinema plays local video, translates SRT/VTT/ASS/SSA ahead and scans burned-in text in advance with Windows OCR. Added playback-clock synchronization, pause on missing translations, bilingual viewing, cue seeking and looping, editing and SRT export. Live captions prioritize fresh frames with color filters, early OPUS loading and timing. Added optional Whisper Turbo and F1 guidance.

# 0.3.0 · 2026-12-14

Thêm quét thư mục game, lọc và chọn tệp, đếm chuỗi, dịch PO, đối chiếu câu mẫu và cảnh báo độ dài. Gói dịch giữ cấu trúc thư mục, kiểm tra nội dung bằng SHA-256, sao lưu trước khi thay tệp và hỗ trợ khôi phục. Hướng dẫn F1 có 40 bài, tìm kiếm không dấu và liên kết đến thông số. Lớp phủ có xem thử, kiểu chữ, màu, viền, độ đục, căn lề và bố cục phụ đề theo hồ sơ game.

Added game folder scanning, file filters and selection, string counts, PO support, sample comparisons and length warnings. Patches preserve resource paths, check content with SHA-256 and back up originals before replacement with a restore option. The F1 guide has 40 topics, accent-insensitive search and links to settings. Overlay previews, font styles, colors, outlines, opacity, alignment and subtitle layout are available in game profiles.

# 0.2.0 · 2026-12-13

Giao diện YuuriTVG ba ngôn ngữ, hộp thoại dịch tệp, hồ sơ game, đọc bản dịch, xuất lịch sử. Thêm cầu nối Luna, OPUS Anh → Việt, thử ngoại tuyến, OCR bám chữ và lớp phủ tự điều chỉnh. Bổ sung kiểm tra WebView2 thực, dữ liệu RPG Maker, phụ đề và bảng chuỗi. Thư mục cấu hình chuyển sang YuuriTVG. Cấu hình cũ không tự nhập.

Three-language YuuriTVG hub, file picker, game profiles, speech and history export. Added Luna bridge, OPUS English to Vietnamese, offline demo, tracked OCR and adaptive overlays. Added native WebView2 verification and support for RPG Maker dialogue, subtitles and string tables. The new YuuriTVG settings directory starts fresh.
