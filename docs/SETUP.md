# Cấu hình dịch / Translation settings

## Tiếng Việt

**Dịch đám mây.** Thu hồi các khóa từng chia sẻ trong tin nhắn, kiểm tra mức sử dụng và tạo khóa riêng cho ứng dụng bằng liên kết bên dưới. Chọn đúng dự án và đặt giới hạn chi tiêu nếu có. Chi phí và hạn mức tùy tài khoản, mã mô hình và khu vực. Gói thuê bao chat có thể không bao gồm API.

Trong **Dịch vụ và khóa**, chọn nhà cung cấp ở trên, kiểm tra nhà cung cấp cạnh **Khóa API**, dán khóa mới vào ô che ký tự rồi bấm **Thay khóa**. Nút này thay toàn bộ khóa của nhà cung cấp đã chọn. Chọn hoặc nhập mã mô hình rồi bấm **Thử kết nối** để dịch một câu mẫu. Khi thêm dịch vụ dự phòng, văn bản chưa dịch được có thể được gửi sang các dịch vụ đó. Gặp lỗi 429 thì chờ hết giới hạn hoặc chọn dịch vụ khác. Google Dịch không khóa dùng giao diện web không chính thức, có thể bị giới hạn.

**Dữ liệu.** Khóa được mã hóa theo tài khoản Windows trong `%APPDATA%\YuuriTVG\keys.dpapi`. Ngữ cảnh, thuật ngữ và hồ sơ nằm trong `config.json` dạng rõ. Khi bật lưu bộ nhớ đệm, bản dịch nằm trong `translations.json`. Xóa lịch sử không xóa tệp này. Chế độ `--portable` dùng `config` cạnh ứng dụng. Không chia sẻ các thư mục này.

**Nguồn.** Windows OCR nhận dạng trên máy. Chọn đúng ngôn ngữ nguồn, cài gói OCR trong tùy chọn ngôn ngữ Windows nếu thiếu. Tự động dùng ngôn ngữ ưu tiên của Windows khi nhận dạng. Bắt đầu với một vùng nhỏ và khoảng quét 350 ms. Có thể lưu tối đa năm vùng cùng lúc. Chọn 0 ms ở thời gian chờ ổn định để ưu tiên phản hồi. Khoảng quét không phải độ trễ dịch.

Gemini Vision gửi ảnh vùng chọn đến Gemini và trả về phụ đề. Chọn vùng nhỏ trước khi chạy. Chế độ Bộ nhớ tạm và âm thanh bỏ qua OCR. Bật từng nguồn trong Thiết lập nguồn. Âm thanh hệ thống gửi đến Groq để chép lời, sau đó văn bản được dịch bởi dịch vụ đang chọn. Tắt nguồn này khi xử lý nội dung riêng tư. Trong chế độ Màn hình, các nguồn bổ sung đã bật cũng hoạt động. Chế độ Luna chỉ nhận văn bản gốc.

**Ngoại tuyến.** Chọn OPUS với nguồn tiếng Anh và đích tiếng Việt. Tắt dự phòng trực tuyến, Vision và âm thanh để giữ dữ liệu trên máy. Nếu dùng Ollama hoặc LM Studio, khởi động máy chủ cục bộ ở cổng 11434 hoặc 1234 tương ứng, nạp mô hình rồi nhập đúng mã mô hình trong ứng dụng.

## Tạo khóa / Create a key

[Gemini AI Studio](https://aistudio.google.com/apikey) · [Groq](https://console.groq.com/keys) · [OpenRouter](https://openrouter.ai/settings/keys) · [DeepSeek](https://platform.deepseek.com/api_keys) · [OpenAI](https://platform.openai.com/api-keys) · [Claude](https://console.anthropic.com/settings/keys) · [Qwen International](https://www.alibabacloud.com/help/en/model-studio/get-api-key) · [GLM](https://z.ai/manage-apikey/apikey-list)

## English

**Cloud translation.** Revoke credentials shared in messages, check usage and create an application key through the links above. Select a project and set spending limits where available. Pricing and quotas depend on account, model and region. Chat subscriptions may not include API access.

Open **Providers & keys**, choose the translation provider, confirm the provider beside **API keys**, enter the new key in the masked field and replace the provider's key list. Pick or type the model ID and test the connection with a sample line. Remaining text may go to explicitly configured fallback services. For 429 responses, wait for the limit to reset or switch providers. The keyless Google web endpoint is unofficial and rate limited.

**Data.** Windows account encryption protects `%APPDATA%\YuuriTVG\keys.dpapi`. Context, terminology and profiles live in plain `config.json`. Optional persistent translations live in `translations.json`. Clearing history leaves this cache intact. `--portable` uses `config` beside the app. Keep these directories private.

**Input.** Windows OCR runs locally. Select the source language and install its OCR language pack in Windows language options if needed. Automatic OCR uses the preferred Windows languages. Start with a small region and a 350 ms interval. Up to five regions can be active. A zero debounce prioritizes response. The scan interval does not measure translation latency.

Gemini Vision uploads the selected image to Gemini and produces subtitles. Select a small area before starting. Clipboard & audio skips OCR. Enable individual sources in input settings. System audio goes to Groq for transcription, then text goes to your selected translator. Turn this off for private material. Enabled extra sources also work in Screen mode. Luna mode uses original text only.

**Offline.** Select OPUS with English as source and Vietnamese as target. Disable online fallbacks, Vision and audio to keep data local. For Ollama or LM Studio, start the local server on port 11434 or 1234 respectively, load a model and enter its exact ID in YuuriTVG.
