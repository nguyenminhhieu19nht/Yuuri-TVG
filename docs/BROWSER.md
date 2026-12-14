# Tiện ích YuuriTVG cho Chrome và Edge

![Tiện ích tiếng Việt](browser-vi.png)

Tiện ích MV3 dịch phụ đề của video HTML5, chữ trong trò chơi web hoặc video
không có phụ đề, và đoạn văn bản được chọn. Chrome và Edge trên Windows dùng
cùng một tiện ích. Dịch ngoại tuyến chạy trên máy bằng OCR của Windows và
OPUS en→vi. Không có ảnh chụp, khung hình, lời thoại hay văn bản nào được gửi
lên mạng ở chế độ này. Chrome chụp tab đang mở; tiện ích cắt vùng và đổi thành
ảnh xám ngay trong service worker, chỉ gửi dải chữ 8-bit giới hạn tới OCR của
Windows. Web page không được đọc ảnh chụp đó. Nội dung có chọn provider Desktop
thì đi theo provider, khóa và glossary của YuuriTVG desktop.

## Cài đặt trên máy phát triển

1. Build bản phát hành và cài gói OPUS như trong [hướng dẫn đóng góp](../CONTRIBUTING.md).
2. Tạo native host cho tài khoản Windows hiện tại:

   ```powershell
   python scripts/browser.py
   ```

   Nếu máy cho phép chạy PowerShell, `scripts/install.ps1 -OfflineVi -Browser` cũng cài shortcut desktop.
3. Mở `chrome://extensions` hoặc `edge://extensions`, bật **Developer mode**,
   bấm **Load unpacked** và chọn thư mục `browser` của repo.
4. Ghim YuuriTVG trên thanh công cụ để chọn chế độ. Cài trên từng trình duyệt
   một lần. Bản này chưa phát hành trên Chrome Web Store hoặc Edge Add-ons.

`scripts/browser.py --remove` xóa đăng ký của cả hai trình duyệt và manifest
phát sinh. Có thể xóa `browser` khỏi trình duyệt ngay trong trang Extensions.
Không cần quyền Administrator. Native host được phép kết nối duy nhất với mã
tiện ích được cố định trong `browser/manifest.json`.

## Sử dụng

- **Dịch phụ đề phim**: phát video, bật track CC/subtitles tích hợp của trang,
  chọn chế độ này. Phụ đề bản dịch đè lên bộ điều khiển video, được dịch theo
  đồng hồ video và ưu tiên câu hiện tại sau tua. Track gốc được ẩn trong lúc
  chạy rồi phục hồi. Tiện ích đọc trước tối đa 15 giây. Nếu trang dùng trình
  phát riêng hoặc video trong iframe, hãy dùng **Khoanh vùng dịch**. Nội dung
  có bảo vệ chống chụp có thể cho ảnh đen.
- **Khoanh vùng dịch**: chọn chặt dải hội thoại hoặc caption rồi kéo quanh chữ.
  OCR Windows tiếng Anh chạy trên vùng xám mỗi 600 ms khi bạn đang xem trang.
  Dịch được bố trí bên ngoài vùng ảnh để không che dòng tiếp theo. Tua chậm,
  giữ game ở cửa sổ/borderless và đưa đúng tab lên trước. `Esc` dừng hoặc hủy.
- **Dịch chữ đã chọn**: bôi đen đoạn cần dịch trên trang rồi chọn chế độ này.
- **Alt+Shift+Y** mở nhanh popup; chọn chế độ để bắt đầu hoặc cập nhật chế độ
  đang chạy. **Esc** hoặc **Dừng dịch** để dừng. Tắt trang, đóng tab hoặc đổi tab sẽ ngừng/
  tạm dừng xử lý. Cấu hình hiển thị được lưu trên trình duyệt; bản dịch và bộ
  nhớ đệm chỉ sống trong phiên.
- Chọn **Desktop** trong popup để dùng đúng provider/source/target đã cấu hình ở
  desktop trong `%APPDATA%\YuuriTVG`. Văn bản có thể gửi cho dịch vụ đã chọn.
  Chế độ này không dùng dịch vụ dự phòng. Mỗi lần mở bảng đều mặc định **OPUS · EN → VI** ngoại tuyến.

### Rắc rối thường gặp

- **Không có host**: build YuuriBrowser.exe, chạy `python scripts/browser.py`
  và khởi động lại Chrome/Edge.
- **Không có model**: chạy `python scripts/setup-offline.py`, khởi động lại
  trình duyệt và dùng **OPUS · EN → VI**.
- **Không thấy track phụ đề**: bật CC của player, kiểm tra ngôn ngữ OCR Windows,
  hoặc dùng khoanh vùng. Không giải mã subtitle kín/DRM.
- **Không khoanh được**: các trang `chrome://`, Web Store/Add-ons, trang nội bộ
  browser và cửa sổ desktop không cho phép content script; dùng YuuriTVG desktop.

## English

![English popup](browser-en.png)

YuuriTVG is a Manifest V3 extension for HTML5 captions, browser game dialogue
and video without a text track, plus selected page text. Chrome and Edge share
the extension on Windows. Offline translation uses Windows OCR and the local
English-to-Vietnamese OPUS model. It sends no screenshot, frame, subtitle or
page text online. Chrome captures the current tab; the service worker crops and
greyscales it in memory, then sends only a bounded 8-bit text band to local
Windows OCR. Web pages cannot access the screenshot. The Desktop provider option
uses the provider, credentials and glossary configured in YuuriTVG desktop.

### Development setup

1. Build the release binary and install OPUS as described in
   [Contributing](../CONTRIBUTING.md).
2. Register the native host for the current Windows user:

   ```powershell
   python scripts/browser.py
   ```

   Where PowerShell scripts are enabled, `scripts/install.ps1 -OfflineVi -Browser` also creates the desktop shortcut.
3. Open `chrome://extensions` or `edge://extensions`, enable Developer mode,
   choose **Load unpacked**, and select this repo's `browser` folder.
4. Pin YuuriTVG and choose a mode. Install once in each browser. This version is
   not published on the Chrome Web Store or Edge Add-ons.

Run `scripts/browser.py --remove` to unregister both browsers and remove the
generated host manifest. Remove the unpacked extension from Extensions as well.
No administrator access is needed. The host accepts messages only from the
fixed extension ID in `browser/manifest.json`.

### Use

- **Video captions**: play a video and enable its built-in CC/subtitle track.
  The translation follows the video clock, prioritizes the current cue after
  seeking and appears over the player controls. The original track is restored
  when stopped. The extension reads up to 15 seconds ahead. For custom players,
  embedded frames or missing tracks, select a region. Protected content may appear black.
- **Select a region**: drag tightly around game dialogue or a burned-in caption.
  Windows English OCR reads a grayscale crop every 600 ms while this tab is in
  front. The translation sits outside the capture band. Play at a modest speed,
  keep the game windowed/borderless and this tab active. Press `Esc` to stop.
- **Translate selection**: highlight a passage on the page before choosing it.
- **Alt+Shift+Y** opens the popup. Choose a mode to start or switch the running
  mode. **Esc** or **Stop translation** stops. Page navigation, closing the tab and switching
  tabs stop/pause work. Display preferences persist in the browser; translation
  results and cache live only in session memory.
- Select **Desktop** to use the desktop provider, source, target and glossary.
  Settings come from `%APPDATA%\YuuriTVG`. The selected online provider may receive page text.
  Fallbacks are disabled. Each time the popup opens it defaults to offline **OPUS · EN → VI**.

### Troubleshooting

- **Native host missing**: build `YuuriBrowser.exe`, run
  `python scripts/browser.py`, and restart Chrome/Edge.
- **Model missing**: run `python scripts/setup-offline.py`, restart the browser,
  then choose **OPUS · EN → VI**.
- **No caption track**: enable CC, check Windows OCR language settings, or use
  region mode. Encrypted/DRM tracks cannot be decoded.
- **Cannot draw**: browser-internal pages, Web Store/Add-ons and browser chrome
  forbid content scripts; use YuuriTVG desktop instead.
