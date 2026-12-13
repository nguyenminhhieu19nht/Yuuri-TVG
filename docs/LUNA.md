# Nhận lời thoại từ LunaTranslator

1. Trong YuuriTVG chọn **LunaTranslator → Mở LunaTranslator**. Hai ứng dụng chạy trên cùng máy.
2. Trong Luna vào **Settings → Core Settings → Others → Network Service**. Bật **Enable** và chọn cùng cổng với YuuriTVG, mặc định `2333`. Luna lắng nghe trên tất cả giao diện IPv4 nên giữ tường lửa chặn kết nối từ máy khác. Không cần mở cổng trên router.
3. Nhấn **Bắt đầu dịch** trong YuuriTVG. Chỉ lời thoại gốc phát sinh sau khi kết nối mới được nhận. Chế độ này không chụp màn hình hay đọc âm thanh. Văn bản có thể được gửi đến dịch vụ bạn chọn.
4. Nếu chờ kết nối, kiểm tra cổng ở cả hai ứng dụng và mục **Open** trên thẻ Network Service. Nếu đã kết nối mà chưa thấy chữ, thử dùng nguồn Clipboard trong Luna và sao chép một câu mẫu. Bật `/api/ws/text/origin` trong Luna nếu đã tắt. YuuriTVG tự kết nối lại khi bị ngắt. Giới hạn mỗi tin nhắn là 64 KiB.

## LunaTranslator original text

YuuriTVG can use the original text that LunaTranslator publishes through its Network Service. Run both apps on the same PC. Choose **LunaTranslator → Open LunaTranslator** to launch it. This mode skips screen and audio capture.

1. In LunaTranslator, open **Settings → Core Settings → Others → Network Service**. Turn on **Enable** and expand the card to check **Port Number**. The default is **2333**.
2. In YuuriTVG, select **LunaTranslator**, set the same port, and start translation. Keep LunaTranslator running.
3. Generate a new line in LunaTranslator using your chosen text source. The stream only sends new text. For a simple check, select LunaTranslator's Clipboard input and copy a synthetic line such as `テスト 123`.

YuuriTVG connects only to `127.0.0.1`. LunaTranslator v12.1.4.9 [listens on all IPv4 interfaces](https://github.com/HIllya51/LunaTranslator/blob/v12.1.4.9/src/LunaTranslator/network/server/tcpservice.py#L401-L404). Keep inbound access from other machines blocked by Windows Firewall. This integration needs no port forwarding. Your selected translation provider may receive the original text.

## Troubleshooting

- **Waiting for LunaTranslator** — Use **Open** on the Network Service card to check that Luna's navigation page loads. If Luna reports a port conflict, choose an unused port from 1 to 65535 and match it in both apps. The client retries automatically on the configured port.
- **Connected but no text** — Check that LunaTranslator receives a new original line and that `/api/ws/text/origin` is enabled. Blank messages and binary frames are ignored. A frame or complete message over 64 KiB disconnects the client and triggers a retry.

## Protocol verified against v12.1.4.9

The [official WebSocket documentation](https://github.com/HIllya51/LunaTranslator/blob/v12.1.4.9/docs/en/apiservice.md#L88-L96) and [registered handlers](https://github.com/HIllya51/LunaTranslator/blob/v12.1.4.9/src/LunaTranslator/network/server/servicecollection.py#L346-L357) define separate streams for originals and translations. The client connects to `ws://127.0.0.1:2333/api/ws/text/origin` using the [configured port](https://github.com/HIllya51/LunaTranslator/blob/v12.1.4.9/src/LunaTranslator/gui/setting/textinput.py#L529-L586). No subscription message is required. Luna [dispatches each original](https://github.com/HIllya51/LunaTranslator/blob/v12.1.4.9/src/LunaTranslator/textio/textoutput/websocket.py#L12-L19) as a [plain UTF-8 WebSocket text frame](https://github.com/HIllya51/LunaTranslator/blob/v12.1.4.9/src/LunaTranslator/network/server/tcpservice.py#L351-L354).
