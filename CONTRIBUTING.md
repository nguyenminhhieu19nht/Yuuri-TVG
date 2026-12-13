# Đóng góp / Contributing

Đọc AGENTS.md và PROJECT_HANDOFF.md. Dùng Rust 2024 MSVC, Windows SDK và WebView2 Runtime. Python 3.13 và Playwright với Edge phục vụ kiểm thử UI. Chạy các lệnh dưới đây ở thư mục gốc. `scripts/setup-offline.py` tải gói dịch Anh → Việt vào `dist/engine`. Khi cần chia việc, tách nhánh và worktree theo TASK_BOARD.md. Kiểm thử bằng dữ liệu mẫu. Giữ nguyên thông tin giấy phép. Giao diện lấy chuỗi nguồn tiếng Trung giản thể kèm hai bản dịch Anh và Việt.

Read AGENTS.md and PROJECT_HANDOFF.md. Use Rust 2024 MSVC, Windows SDK and the WebView2 Runtime. UI tests use Python 3.13 and Playwright with Edge. Run these commands from the repo root. `scripts/setup-offline.py` installs the English to Vietnamese model in `dist/engine`. Use separate branches and worktrees for parallel lanes in TASK_BOARD.md. Keep license notices, use synthetic inputs and provide English and Vietnamese translations for Simplified Chinese interface strings.

```powershell
cargo check --workspace --locked
cargo test --workspace --locked
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
python scripts/check-locales.py
python scripts/verify-ui.py
cargo build --release --locked -j 3
python scripts/setup-offline.py
python scripts/check-release.py --opus
```

Sau khi thoát YuuriTVG, chép bản phát hành vào `dist` và tạo shortcut. Có thể đặt bản [LunaTranslator x64](https://github.com/HIllya51/LunaTranslator/releases/tag/v12.1.4.9) ở `dist/LunaTranslator_x64`. Không đưa cấu hình người dùng vào gói phân phối.

Quit YuuriTVG, copy the release into `dist` and create the shortcut. The optional LunaTranslator x64 folder goes in `dist/LunaTranslator_x64`. Exclude user settings from distribution.

```powershell
Copy-Item target\release\YuuriTVG.exe dist\YuuriTVG.exe
Start-Process dist\YuuriTVG.exe -ArgumentList '--create-shortcut' -Wait -PassThru
```
