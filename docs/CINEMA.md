# Xem phim với YuuriTVG 0.4

**Có tệp phụ đề thì dùng Rạp phim.** Ứng dụng dịch trước khi đến câu thoại và lấy vị trí phát làm đồng hồ. Với phim xem trực tuyến, chọn Phụ đề trực tiếp nếu chỉ thấy chữ trên màn hình. Khi đó tốc độ vẫn phụ thuộc vào OCR và dịch vụ.

![Bản dịch và nguyên văn](cinema-vi.png)

## Dịch trước từ tệp

1. Ở Trang chính, chọn ngôn ngữ và dịch vụ. OPUS dành cho Anh → Việt. Nếu cần ngoại tuyến, bỏ các dịch vụ dự phòng và dừng phiên dịch màn hình hoặc âm thanh đang chạy. Xem [thiết lập](SETUP.md). Nhấn **Rạp phim → Xem mẫu** để thử điều khiển với ba câu có sẵn.
2. Thả video và phụ đề vào Rạp phim hoặc chọn **Mở video**, **Mở phụ đề**. Chỉ mở phụ đề cũng được. Nên thử MP4 H.264/AAC hoặc WebM. Codec phụ thuộc vào WebView2 và Windows. Hãy xuất riêng luồng phụ đề trong MKV nếu có. App chưa tự tách luồng nhúng.
3. Chọn **Dịch trước**. Khoảng 30 giây hợp khi xem thử, 90 giây là mặc định, 5 phút hợp khi mạng thất thường. **Cả phim** xử lý cả các câu đã tua qua và phù hợp để xuất. Số bên cạnh cho biết số câu đã có bản dịch và thời gian dịch nhóm gần nhất. Khi tua, nhóm kế tiếp ưu tiên vị trí mới.
4. Bấm phát khi sẵn sàng. **Tự dừng chờ bản dịch** hoạt động trong phiên dịch trước, tự chạy lại khi có câu. Tắt để hiện nguyên văn trong lúc chờ. Nếu dịch vụ báo lỗi, kiểm tra dịch vụ rồi bấm dịch trước lại. Các câu đã xong được giữ lại trong phiên.
5. Chọn **Bản dịch**, **Song ngữ** hay **Bản gốc**. Vào **Kiểu chữ** để đổi phông, màu, nền, viền, độ đục, chiều rộng và lề. Chuyển trang sẽ dừng phát. Dịch trước có thể tiếp tục ở nền cho đến khi đủ phạm vi đã chọn. Bấm **Dừng dịch trước** để ngừng gửi thêm câu.

### Đồng bộ và sửa lời

- Space phát hoặc dừng, ← và → tua 5 giây, F mở rộng vùng xem trong cửa sổ, Esc trở lại. Có thể phóng lớn cửa sổ Windows. Các phím này dùng khi không nhập liệu. Nút cạnh đồng hồ chuyển câu và lặp một câu. Tốc độ từ 0,5× đến 2×.
- Nếu phụ đề hiện sớm 0,5 giây, nhập `500` ms. Nếu muộn 0,5 giây, nhập `-500`. Dùng `[` và `]` để chỉnh 100 ms. **Đặt lại** đưa độ lệch về 0. Lệch tăng dần thường do dùng phụ đề của bản dựng khác.
- **Lời thoại theo thời gian** hỗ trợ tìm kiếm không dấu, nhảy theo mốc và sửa bản dịch. Chọn **Tới câu hiện tại** sau khi tua. Đổi dịch vụ sẽ dừng phiên. Xóa bản dịch trước khi dịch lại nếu cần dùng cùng ngôn ngữ cho cả phim.
- **Xuất SRT** ghi tệp mới theo kiểu hiển thị và độ lệch hiện tại. Dừng quét trước khi xuất. Bản dịch và song ngữ cần dịch đủ các câu trong danh sách. Câu kết thúc trước hoặc đúng mốc 0 bị bỏ, câu vắt qua 0 được cắt đầu. Chưa có tự lưu, hãy xuất trước khi thoát.
- Nhập UTF-8 SRT, WebVTT, ASS, SSA tối đa 4 MiB, 20.000 câu, 4.000 đơn vị UTF-16 mỗi câu. Rạp phim gộp nhiều dòng, bỏ kiểu chữ và bỏ qua câu không có mốc hợp lệ. Muốn giữ định dạng gốc, dùng **Phòng dịch → Dịch tệp**. Giới hạn xuất SRT là 32 MiB.

## Chữ dính vào video

Chỉ mở video, tua đến đoạn cần dịch, chọn tỷ lệ phía dưới và **Quét chữ trên phim**. Chọn **Dịch trước** để dịch các câu OCR thu được. Trình đọc thứ hai tắt tiếng, đọc trước khoảng 25 giây khi chọn khoảng hữu hạn. Chọn **Cả phim** để quét liên tục từ vị trí bắt đầu. Nếu thay phạm vi khi đang dịch, bấm dịch trước lại. Quét đọc liên tục theo thứ tự. Nếu tua xa, nên mở lại phim rồi quét từ mốc mới.

Windows OCR đọc trên máy, cần gói OCR đúng ngôn ngữ. Mặc định quét 24% phía dưới. Chọn 15% để tránh logo, hoặc 35–50% nếu mất dòng trên. Lọc chữ trắng và vàng giúp loại cảnh tối. Dùng ảnh gốc khi chữ màu khác. Mẫu cách nhau 400 ms nên câu cực ngắn có thể bị bỏ sót và mốc thời gian chỉ gần đúng. Video và vùng ảnh không được gửi tới dịch vụ dịch. Văn bản, thuật ngữ và ngữ cảnh có thể đến dịch vụ và dịch vụ dự phòng đã chọn. Phiên chụp màn hình hay thu âm ở Trang chính hoạt động độc lập.

## Trình duyệt, trình phát ngoài và game

1. Chọn **Trang chính → Phụ đề trực tiếp**. Chọn cửa sổ trước nếu muốn vùng bám theo. Nhấn Alt+Q khoanh sát chữ rồi Alt+G bắt đầu. Nếu không có vùng, ứng dụng chỉ lấy phần dưới cửa sổ hoặc màn hình chính. Chế độ này bỏ qua bộ nhớ tạm, âm thanh và khoảng chờ ổn định của OCR thông thường.
2. Bắt đầu ở 80 ms. Có thể giảm đến 40 ms cho vùng nhỏ hoặc tăng lên 150–250 ms để giảm tải. Đây là chu kỳ quét mục tiêu. Khi OCR chậm hơn chu kỳ, lần quét tiếp theo bắt đầu khi OCR xong. **OPUS tốc độ cao** giảm số phương án dịch, có thể làm giảm chất lượng. Hãy so sánh tại máy trước khi bật lâu dài.
3. **OCR** gồm chụp và nhận dạng. **Tổng** tính từ đầu lượt quét đến khi chuyển bản dịch sang giao diện, chưa gồm chờ đến lượt và vẽ. **Bỏ qua** đếm cập nhật bị thay thế khi dịch. App ưu tiên câu mới và có thể bỏ câu ngắn nếu dịch vụ chậm. Yêu cầu đã gửi đi có thể vẫn được tính phí. Alt+F bật/tắt lớp phủ. Giữ Alt và kéo phụ đề để tránh che chữ.
4. Nếu chỉ có tiếng, dùng nguồn **Bộ nhớ tạm và âm thanh** với Groq. Tùy chọn tăng tốc dùng Whisper Large v3 Turbo, gửi sau khoảng lặng 240 ms hoặc tối đa 3 giây thay cho 480 ms và 8 giây. Có thể ngắt từ và tăng số yêu cầu. Chế độ này gửi âm thanh hệ thống cho Groq. Hãy tắt khi không sử dụng.

## English

**Use Cinema when you have subtitles.** It translates ahead and displays cues against the playback clock. For streaming sites with only visible text, use Live captions. Those still depend on OCR and translation latency.

![Translation and original](cinema-en.png)

### Translate ahead from a file

1. Choose languages and provider on the home screen. OPUS supports English → Vietnamese. For offline use remove fallbacks and stop other running screen or audio sessions. See [setup](SETUP.md). Try **Cinema → Preview sample** for three prepared lines.
2. Drop the video and subtitle files into Cinema or use **Open video** and **Open subtitles**. Subtitle-only preview works too. Try MP4 H.264/AAC or WebM. Codec support depends on Windows and WebView2. Export embedded MKV subtitle tracks separately. The app does not extract them automatically.
3. Click **Translate ahead**. Choose 30 seconds for previews, 90 seconds by default or 5 minutes for unreliable connections. **Whole movie** also processes skipped lines for export. The counter shows translated cues and the most recent batch duration. Seeking prioritizes the new position for the next batch.
4. Play when ready. **Pause for missing translations** automatically resumes after an awaited cue arrives during translation. Switch it off to see the original while waiting. On failure check the provider and restart translation. Completed lines remain in the session.
5. Choose translation, bilingual or original. Style controls change font, colors, background, outline, opacity, width and margins. Changing pages pauses playback. Translation can continue in the background up to the selected horizon. Use **Stop translating** to stop further submissions.

### Sync and edit

- Space toggles playback, arrows seek five seconds, F expands the player within the window and Esc returns. You can maximize the Windows window. Use shortcuts outside input fields. Buttons next to the clock navigate and repeat cues. Speed ranges from 0.5× to 2×.
- For subtitles half a second early enter `500` ms. For half a second late enter `-500`. Use `[` and `]` for 100 ms steps. Reset restores zero. Increasing drift usually means a different cut of the film.
- Search the dialogue timeline without accents. Jump by timestamp, edit translations or locate the current cue after seeking. Switching providers stops translation. Clear translations before retranslating to keep a consistent target language.
- **Export SRT** creates a new file using the current track and offset. Stop scanning first. Translation and bilingual export require every listed cue translated. Cues ending at or before zero are dropped and negative starts clipped. Export before quitting as there is no autosave.
- Input supports UTF-8 SRT, WebVTT, ASS and SSA up to 4 MiB, 20,000 cues and 4,000 UTF-16 units per cue. Cinema joins wrapped lines, discards styling and skips invalid timing. Use **Studio → Translate file** to preserve formatting. SRT export is limited to 32 MiB.

### Burned-in captions

Open only the video, seek to your starting point, choose the bottom band and **Scan burned-in captions**. Use **Translate ahead** to translate OCR results. A second muted decoder scans about 25 seconds ahead with a finite window. **Whole movie** scans continuously from the starting point. Restart translation after changing the window. Scanning is sequential. For a large jump reopen the movie and scan from the new position.

Local Windows OCR needs a matching language pack. Start at 24% of the frame. Try 15% to avoid logos or 35–50% for higher lines. White and yellow filtering helps in dark scenes. Use the original image for other colors. Samples are 400 ms apart, so very short lines may be missed and timestamps are approximate. Video and image crops stay local. Text, glossary and context may reach the selected provider and fallbacks. Home screen capture and audio sessions operate independently.

### Browsers, external players and games

1. Choose **Live captions**. Select a window first to follow it. Alt+Q selects the dialogue region and Alt+G starts. Without regions, only the bottom band of the window or primary monitor is captured. This mode ignores clipboard, audio and standard OCR debounce.
2. Start at 80 ms. Try 40 ms for small regions or 150–250 ms for lower CPU load. When OCR exceeds the target interval, the next scan starts after recognition finishes. **Fast OPUS** considers fewer alternatives and may reduce quality. Compare on your machine before enabling it regularly.
3. **OCR** includes capture and recognition. **Total** runs from scan start to submitting the translated frame, excluding sampling wait and painting. **Skipped** counts superseded updates. Newer lines take priority, so a slow provider may miss short cues. Submitted requests may still incur charges. Alt+F toggles the overlay. Alt-drag to move subtitles.
4. For speech only, use the clipboard and audio source with Groq. Optional Whisper Large v3 Turbo sends after 240 ms of silence or up to 3 seconds instead of 480 ms and 8 seconds. It may split words and increase request volume. System audio is sent to Groq. Turn this off when unused.
