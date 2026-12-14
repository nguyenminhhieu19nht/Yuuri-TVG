# Dịch tệp trò chơi / Game file translation

## Tiếng Việt

**Lần đầu hãy thử dịch một menu hoặc một cảnh.** Nếu muốn đọc ngay khi chơi, chọn **Màn hình** ở Trang chính. Nếu muốn game tự hiện bản dịch kể cả sau khi đóng YuuriTVG, dùng quy trình tạo và cài gói bên dưới. Nhấn **F1** trong Phòng dịch để xem hướng dẫn ngay trong ứng dụng.

![Chọn một bản đồ trước khi dịch](studio-vi.png)

### 1. Tìm thư mục của đúng một game

| Bạn cài game từ đâu? | Mở thư mục nào? |
|---|---|
| Steam | Library → nhấp phải tên game → Manage → Browse local files. Chọn `steamapps\common\MyGame`, tránh chọn cả `common`. |
| Epic Games | Library → dấu `…` cạnh game → Manage → biểu tượng thư mục cạnh vị trí cài đặt. |
| GOG Galaxy | Chọn game → Manage installation → Show folder. |
| itch.io, game indie ZIP hoặc bản portable | Giải nén trước. Chọn thư mục có tệp chạy của game và thư mục dữ liệu bên cạnh. Trong ứng dụng itch, dùng Manage → Open folder in Explorer nếu có. |
| Xbox trên PC | Nếu có, chọn Manage → Files → Browse và tìm `Content`. Khi chỉ có dữ liệu đóng gói hoặc thư mục bị giới hạn, dùng Màn hình. |

### 2. Nhận diện chữ có thể dịch

Chọn **Phòng dịch → Tệp game và phụ đề → Tự nhận diện → Quét thư mục game**. Quét chạy trên máy. Tên engine chỉ là gợi ý theo dấu hiệu trong thư mục. Nếu chưa thấy câu mẫu, chọn đúng loại rồi quét lại một thư mục nhỏ hơn.

| Dấu hiệu | Nơi nên tìm và lựa chọn phù hợp |
|---|---|
| RPG Maker MV/MZ | `www\data\Map001.json` hoặc `data\CommonEvents.json` → RPG Maker. Thử bản đồ đầu tiên có lời thoại. |
| Unity | `MyGame_Data\StreamingAssets\Locales\en.json` → Từ điển JSON nếu chỉ có chữ hiển thị. Với bảng dịch, chọn CSV / TSV / PO. |
| Unreal | `Content\Localization` → bảng CSV có `SourceString` hoặc PO còn trống. Các tệp `.locres`, `.pak`, `.utoc` cần công cụ xuất của game. |
| Godot | `translations` hoặc `locale` → tìm PO, CSV hoặc JSON phù hợp. Bảng đa ngôn ngữ chỉ có `en,vi,ja` cần xuất riêng một cột chữ hợp lệ. |
| Ren’Py | Xem `game\tl` và tìm văn bản rời được hỗ trợ. Nếu chỉ có `.rpy`, `.rpyc` hoặc `.rpa`, dùng Màn hình. |
| Game khác và video | Tìm `lang`, `i18n`, `strings`, `dialogue`, `subtitles`. Chọn TXT cho thoại đã tách khỏi mã hoặc Phụ đề cho SRT/VTT/ASS/SSA. |

YuuriTVG đọc văn bản UTF-8, mỗi tệp tối đa 16 MiB. Dữ liệu trong `.assets`, `.pck` và kho đóng gói khác cần được xuất bằng công cụ phù hợp. Nếu dùng dữ liệu xuất riêng, hãy nhập lại bằng công cụ của game. Tệp PO có thể cần biên dịch thành MO theo quy trình của game.

### 3. Chọn, dịch và đối chiếu

1. Ở **Trang chính**, chọn ngôn ngữ gốc, đích và dịch vụ. Với OPUS đã cài, chọn Anh → Việt. Thử `Start game` trong Phòng dịch bằng Ctrl+Enter. Khi cần giữ văn bản trên máy, dùng OPUS và gỡ các dịch vụ dự phòng.
2. Đọc đường dẫn, câu mẫu và số chuỗi. Chọn một tệp đúng ngôn ngữ, chẳng hạn `locales\en.json`. Tránh JSON cấu hình, mã định danh, đường dẫn ảnh và TXT chứa lệnh. **Chọn mọi kết quả** áp dụng cho mọi trang đang khớp. Đổi bộ lọc vẫn giữ lựa chọn cũ. Bấm **Chỉ xem tệp đã chọn** để rà lại.
3. Bấm **Dịch và tạo gói**. Kiểm tra số câu, dịch vụ chính và dự phòng trước khi xác nhận vì dịch vụ trực tuyến có thể tính phí. Chọn thư mục chứa gói nằm ngoài game, ví dụ `D:\BanDich`. YuuriTVG tự tạo `MyGame-YuuriTVG-vi` và giữ đường dẫn tương đối của các tệp đã chọn.
4. Mở **Đối chiếu bản dịch**. Mỗi tệp trong 50 tệp đầu có tối đa ba câu mẫu, mỗi vế tối đa 160 ký tự. Câu dài hơn bản gốc trên 50% tính theo số ký tự có thể tràn khung. Tên riêng giữ nguyên có thể vẫn đúng. Nếu cần sửa, thêm cặp từ trong **Cài đặt → Thuật ngữ** rồi tạo gói mới từ bản gốc.

### 4. Cài, thử trong game và khôi phục

1. Đóng game. Bấm **Cài gói dịch…** và chọn thư mục vừa tạo chứa `YuuriTVG-package.json`. Chỉ dùng gói chính bạn đã tạo. Chọn lại **đúng thư mục đã quét**. Nếu quét `MyGame\data` thì chọn lại `data`.
2. Đọc số tệp, đường dẫn nguồn, đích và nơi sao lưu. Khi xác nhận, ứng dụng lưu bản gốc trong `YuuriTVG-backup` cạnh gói trước khi thay tệp. Các lần tiếp theo có thể thêm `-2`, `-3`. Giữ cả thư mục và tệp danh sách bên trong.
3. Mở game ở ngôn ngữ gốc của tệp đã dịch. Nếu thay `en.json`, chọn English. Thử menu, một đoạn thoại và các dấu tiếng Việt. **Cài đặt → Giao diện** chỉnh chữ lớp phủ. Game tự chọn phông và xuống dòng cho tệp đã cài.
4. Muốn quay lại, đóng game → **Khôi phục bản sao lưu…** → chọn `YuuriTVG-backup` tương ứng → thư mục đã quét → xác nhận. Nếu đã cài nhiều lần, hoàn tác từ lần mới nhất. Bản vừa thay ra được lưu ở `YuuriTVG-redo`.

Nếu tệp đã thay đổi, ứng dụng dừng để bảo vệ phiên bản hiện tại. Sau cập nhật game, hãy quét lại. Nếu báo lỗi ghi, đóng game và kiểm tra quyền ghi của thư mục. Khi một thao tác thay thế thất bại, ứng dụng thử hoàn tác các tệp đã đổi. Nếu thông báo liệt kê tệp hoàn tác lỗi, giữ bản sao lưu và kiểm tra từng đường dẫn trước khi khởi động lại game.

### Chỉ dịch một tệp hoặc dùng dòng lệnh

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
- **Gettext `.po`**. Điền `msgstr` trống từ `msgid` số ít. Hỗ trợ chuỗi nhiều dòng. Giữ phần đầu, bản đã dịch, mục `fuzzy` và số nhiều. Ngăn các mục bằng dòng trống.
- **Phụ đề `.srt` và `.vtt`**. Dịch từng dòng thoại, giữ nguyên thời gian, mã đoạn, tùy chọn hiển thị và các khối `NOTE`, `STYLE`, `REGION` của WebVTT.
- **Phụ đề `.ass` và `.ssa`**. Trong `[Events]`, dòng `Format` cần có `Start`, `End` và cột cuối là `Text`. Chỉ dịch `Text` của `Dialogue`. Bỏ qua chú thích và dòng vẽ hình. Giữ nguyên các thẻ như `{\i1}` và dấu ngắt dòng `\N`.

Số chuỗi tính theo từng giá trị, ô, dòng hoặc sự kiện được dịch. Công cụ bỏ qua chuỗi trống và chuỗi chỉ chứa ký hiệu được bảo vệ. Các biến và thẻ thông dụng như `{0}`, `${name}`, `%s`, `<i>`, `[/b]`, `\G` và `\V[2]` được tạm ẩn. Nếu bản dịch làm mất, thêm hoặc đảo thứ tự các ký hiệu được bảo vệ, lệnh dừng trước khi tạo tệp. Kiểm tra cú pháp riêng của trò chơi và độ dài câu trước khi nhập bản dịch bằng công cụ của trò chơi.

## English

**Try one menu or scene first.** Choose **Screen** in Hub to read while playing. To let the game display translations even after closing YuuriTVG, create and install a patch. Press **F1** in Studio to open the built-in guide.

![Selecting one map for a test translation](studio-en.png)

### 1. Find one game folder

| Installation source | Folder to open |
|---|---|
| Steam | Library → right-click the game → Manage → Browse local files. Choose `steamapps\common\MyGame`, avoiding the whole `common` library. |
| Epic Games | Library → `…` beside the game → Manage → folder icon beside the install location. |
| GOG Galaxy | Select the game → Manage installation → Show folder. |
| itch.io, indie ZIP or portable game | Extract first. Select the folder containing the executable and its data. In itch, use Manage → Open folder in Explorer if available. |
| Xbox on PC | Where available, use Manage → Files → Browse and look for `Content`. Use Screen for restricted folders or packed data. |

### 2. Find translatable text

Choose **Studio → Game files & subtitles → Smart scan → Scan game folder**. Scanning is local. Engine names are hints based on files present. If no sample appears, retry a smaller folder with a specific file type.

| Game type | Where to look and which mode to use |
|---|---|
| RPG Maker MV/MZ | `www\data\Map001.json` or `data\CommonEvents.json` → RPG Maker. Try the first map containing dialogue. |
| Unity | `MyGame_Data\StreamingAssets\Locales\en.json` → JSON dictionaries for display-only text. Use CSV / TSV / PO for tables. |
| Unreal | `Content\Localization` → CSV with `SourceString` or untranslated PO. Use official export tools for `.locres`, `.pak` or `.utoc`. |
| Godot | `translations` or `locale` → compatible PO, CSV or JSON. For a multilingual table with only `en,vi,ja`, export a recognized text column first. |
| Ren’Py | Look in `game\tl` for supported loose text. Use Screen if only `.rpy`, `.rpyc` or `.rpa` are present. |
| Other games and video | Check `lang`, `i18n`, `strings`, `dialogue` or `subtitles`. Choose TXT for extracted dialogue or Subtitles for SRT/VTT/ASS/SSA. |

YuuriTVG reads UTF-8 text up to 16 MiB per file. Use suitable export tools for `.assets`, `.pck` and other archives. Reimport separately exported files using the game's own tools. Some games require compiling PO into MO.

### 3. Select, translate and review

1. In **Hub**, choose the source, target and provider. With OPUS installed choose English → Vietnamese. Test `Start game` in Studio using Ctrl+Enter. For offline text processing, use OPUS and remove all fallbacks.
2. Read paths, samples and counts. Pick one source-language file such as `locales\en.json`. Avoid configuration JSON, IDs, image paths and command text. **Select all matches** includes every filtered page. Selections survive filter changes. Check **Selected files only** before continuing.
3. Click **Translate & create patch**. Check the string count, provider and fallbacks before confirming as online services may charge. Choose a parent outside the game such as `D:\Translations`. YuuriTVG creates `MyGame-YuuriTVG-vi` with the selected files in their original relative paths.
4. Open **Review translations**. The first 50 files show up to three samples each, limited to 160 characters per side. Lines over 50% longer by character count may wrap. Unchanged names can be correct. To revise, add terms under **Settings → Glossary** and rebuild from the originals.

### 4. Install, test and restore

1. Close the game. Click **Install patch…** and choose the generated folder containing `YuuriTVG-package.json`. Only use packages you created. Select the **exact folder scanned**. If you scanned `MyGame\data`, select `data` again.
2. Check file count, source, destination and backup location. On confirmation, the app saves originals in `YuuriTVG-backup` beside the patch before replacing files. Later backups may end in `-2`, `-3` and so on. Keep the whole folder including its manifest.
3. Open the game with the original file's language selected. For `en.json`, choose English. Check menus, a dialogue scene and accents. **Settings → Appearance** controls the overlay. The game chooses fonts and wrapping for installed translations.
4. To undo, close the game → **Restore backup…** → corresponding `YuuriTVG-backup` → scanned folder → confirm. Undo multiple installs newest first. The displaced version goes into `YuuriTVG-redo`.

Changed files stop replacement to protect the current version. Rescan after game updates. For write errors, close the game and check folder permissions. If replacement fails, YuuriTVG attempts to roll back earlier files. If the error lists rollback failures, keep the backup and review the paths before reopening the game.

### Translate a single file or use the CLI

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
- **Gettext `.po`**. Fills empty `msgstr` fields from singular `msgid` values. Supports multiline strings. Preserves headers, translations, fuzzy and plural entries. Separate entries with blank lines.
- **Subtitles `.srt` and `.vtt`**. Dialogue is translated one line at a time. Timing, cue IDs, settings and WebVTT `NOTE`, `STYLE` and `REGION` blocks stay intact.
- **Subtitles `.ass` and `.ssa`**. The `[Events]` section needs a `Format` line with `Start`, `End` and a final `Text` column. Only `Dialogue` text is translated. Comments and drawing events are skipped. Override tags such as `{\i1}` and line breaks such as `\N` stay intact.

The count includes each translated value, cell, line or event. Blank strings and strings made entirely of protected tokens are skipped. The translator masks common placeholders and tags such as `{0}`, `${name}`, `%s`, `<i>`, `[/b]`, `\G` and `\V[2]`. If the provider drops, adds or reorders protected tokens, validation stops the command before it creates the output. Review game-specific syntax and text length before importing the result with the game's own tools.
