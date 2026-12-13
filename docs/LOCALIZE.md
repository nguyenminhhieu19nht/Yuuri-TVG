# Dịch tệp trò chơi / Game file translation

## Tiếng Việt

1. Trong YuuriTVG, chọn nhà cung cấp và cặp ngôn ngữ rồi vào **Phòng dịch → Dịch tệp**. Lưu khóa API nếu cần. Văn bản có thể được gửi đến nhà cung cấp và các dịch vụ dự phòng đã cấu hình.
2. Xuất bản sao UTF-8 (có hoặc không có BOM) ra ngoài thư mục trò chơi. Chọn tên tệp đầu ra **chưa tồn tại** trong thư mục có sẵn, giữ cùng phần mở rộng. Lệnh giữ nguyên tệp gốc và không ghi đè bất kỳ tệp nào.
3. Nếu dùng dòng lệnh, mở PowerShell trong thư mục chứa ứng dụng. Chạy một lệnh cho mỗi tệp. Thêm `--portable` ở cuối nếu bạn dùng cấu hình di động.

```powershell
.\YuuriTVG.exe --translate-file ".\menu.en.json" ".\menu.vi.json"
.\YuuriTVG.exe --translate-file ".\Map001.json" ".\Map001.vi.json"
.\YuuriTVG.exe --translate-file ".\strings.csv" ".\strings.vi.csv"
.\YuuriTVG.exe --translate-file ".\intro.en.srt" ".\intro.vi.srt"
.\YuuriTVG.exe --translate-file ".\scene 1.en.vtt" ".\scene 1.vi.vtt" --portable
```

### Phần văn bản được dịch

- **RPG Maker MV/MZ `.json`**. Công cụ tự nhận dạng bản đồ có mảng `events` chứa sự kiện và các danh sách lệnh có `code` và `parameters`, kể cả `CommonEvents.json`. Chỉ dịch lời thoại (`401`), chữ cuộn (`405`), lựa chọn (`102`) và tên người nói ở tham số thứ năm của `101` trong MZ. Tên tệp ảnh, mã lệnh, ghi chú, lệnh plugin và nhãn nhánh `402` được giữ nguyên.
- **Từ điển `.json`**. Với đối tượng thông thường, công cụ dịch mọi giá trị chuỗi trong cả đối tượng và mảng lồng nhau. Khóa và các giá trị khác được giữ nguyên. Cũng hỗ trợ mảng ngoài cùng chỉ chứa chuỗi. Hãy xuất riêng văn bản hiển thị nếu dữ liệu có đường dẫn, mã định danh hoặc cấu hình trò chơi.
- **Bảng `.csv` và `.tsv`**. Dùng dấu phẩy hoặc tab tương ứng. Hàng tiêu đề phải có đúng một cột mang tên `Text`, `Dialogue`, `Value`, `Source`, `SourceString` hoặc `Source Text` (không phân biệt chữ hoa, chữ thường). Bản dịch thay nội dung cột đó trong bản sao. Ví dụ, với bảng chuỗi Unreal Engine `Key,SourceString,Comment`, chỉ `SourceString` được dịch. Các hàng phải có cùng số cột. Có thể dùng dấu nháy kép để bao ô chứa dấu phân cách hoặc nhiều dòng.
- **Văn bản thuần `.txt`**. Mỗi dòng là một câu cần dịch. Chỉ dùng cho văn bản hiển thị đã tách khỏi mã và lệnh.
- **Phụ đề `.srt` và `.vtt`**. Dịch từng dòng thoại, giữ nguyên thời gian, mã đoạn, tùy chọn hiển thị và các khối `NOTE`, `STYLE`, `REGION` của WebVTT.
- **Phụ đề `.ass` và `.ssa`**. Trong `[Events]`, dòng `Format` cần có `Start`, `End` và cột cuối là `Text`. Chỉ dịch `Text` của `Dialogue`. Bỏ qua chú thích và dòng vẽ hình. Giữ nguyên các thẻ như `{\i1}` và dấu ngắt dòng `\N`.

Số chuỗi tính theo từng giá trị, ô, dòng hoặc sự kiện được dịch. Công cụ bỏ qua chuỗi trống và chuỗi chỉ chứa ký hiệu được bảo vệ. Các biến và thẻ thông dụng như `{0}`, `${name}`, `%s`, `<i>`, `[/b]`, `\G` và `\V[2]` được tạm ẩn. Nếu bản dịch làm mất, thêm hoặc đảo thứ tự các ký hiệu được bảo vệ, lệnh dừng trước khi tạo tệp. Kiểm tra cú pháp riêng của trò chơi và độ dài câu trước khi nhập bản dịch bằng công cụ của trò chơi.

## English

1. In YuuriTVG choose the provider and languages, then open **Studio → Translate file**. Save an API key if required. Text may be sent to the provider and configured fallbacks. CLI examples below are optional.
2. Export a UTF-8 copy (with or without a BOM) outside the game directory. Choose an **unused output name** with the same extension in an existing directory. The command preserves the original and refuses to overwrite any file.
3. Open PowerShell in the application directory. Run one command per file. Append `--portable` when using portable settings.

```powershell
.\YuuriTVG.exe --translate-file ".\menu.vi.json" ".\menu.en.json"
.\YuuriTVG.exe --translate-file ".\Map001.json" ".\Map001.en.json"
.\YuuriTVG.exe --translate-file ".\strings.csv" ".\strings.en.csv"
.\YuuriTVG.exe --translate-file ".\intro.vi.srt" ".\intro.en.srt"
.\YuuriTVG.exe --translate-file ".\scene 1.vi.vtt" ".\scene 1.en.vtt" --portable
```

### What gets translated

- **RPG Maker MV/MZ `.json`**. The translator detects maps with an `events` array of event objects and commands with `code` and `parameters`, including `CommonEvents.json` exports. It translates only messages (`401`), scrolling text (`405`), choices (`102`) and the MZ speaker name in the fifth parameter of `101`. Face filenames, scripts, comments, plugin commands and branch labels (`402`) stay intact.
- **Dictionary `.json`**. For ordinary objects, translation covers every string value in nested objects and arrays. Keys and non-string values stay intact. A top-level array of strings also works. Export display text separately if your data includes paths, IDs or game settings.
- **Tables `.csv` and `.tsv`**. Use commas or tabs respectively. The header must contain exactly one column named `Text`, `Dialogue`, `Value`, `Source`, `SourceString` or `Source Text` (case-insensitive). The translation replaces that column's contents in the copy. For example, an Unreal Engine string table with `Key,SourceString,Comment` translates only `SourceString`. Use consistent row widths and double-quote cells containing separators or line breaks.
- **Plain text `.txt`**. Each line is a translation unit. Use display text extracted from scripts and commands.
- **Subtitles `.srt` and `.vtt`**. Dialogue is translated one line at a time. Timing, cue IDs, settings and WebVTT `NOTE`, `STYLE` and `REGION` blocks stay intact.
- **Subtitles `.ass` and `.ssa`**. The `[Events]` section needs a `Format` line with `Start`, `End` and a final `Text` column. Only `Dialogue` text is translated. Comments and drawing events are skipped. Override tags such as `{\i1}` and line breaks such as `\N` stay intact.

The count includes each translated value, cell, line or event. Blank strings and strings made entirely of protected tokens are skipped. The translator masks common placeholders and tags such as `{0}`, `${name}`, `%s`, `<i>`, `[/b]`, `\G` and `\V[2]`. If the provider drops, adds or reorders protected tokens, validation stops the command before it creates the output. Review game-specific syntax and text length before importing the result with the game's own tools.
