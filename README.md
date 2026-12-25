# PewPew Tracker

![Nền tảng](https://img.shields.io/badge/n%E1%BB%81n%20t%E1%BA%A3ng-Windows%2010%20%7C%2011-0078d4)
![Viết bằng Rust](https://img.shields.io/badge/vi%E1%BA%BFt%20b%E1%BA%B1ng-Rust-dea584)

<sub>Nhánh `pewpew-tracker` của repo [youtube-chat-overlay](https://github.com/Friendzoner49/youtube-chat-overlay). Nhánh chính `master` là app [ChatOverlay](https://github.com/Friendzoner49/youtube-chat-overlay/blob/master/README.vi.md); trang đầu repo có bảng chọn tải app nào.</sub>

App Windows nhỏ gọn giúp theo dõi tiến độ cắt lại các buổi livestream talkshow của PewPew: buổi nào đã có clip, buổi nào còn thiếu, hôm nào đăng gì, và người tải hộ cần lấy video nào.

App không tải video và không xoá tệp. Trên YouTube, app chỉ thay tiêu đề và mô tả của một video, sau khi bạn xem bản cũ, bản mới rồi bấm nút.

![Xem trước PewPew Tracker](docs/media/preview.gif)

<sub>Ảnh động dùng dữ liệu mẫu (tên kênh và tiêu đề đều là giả).</sub>

## Mục lục

- [Tính năng](#tính-năng)
- [Tải về và chạy](#tải-về-và-chạy)
- [Cập nhật](#cập-nhật)
- [Dùng nhanh](#dùng-nhanh)
- [Lịch trên web cho người tải hộ](#lịch-trên-web-cho-người-tải-hộ)
- [Quyền riêng tư và an toàn](#quyền-riêng-tư-và-an-toàn)
- [Dựng từ mã nguồn](#dựng-từ-mã-nguồn)
- [Cấu trúc thư mục](#cấu-trúc-thư-mục)
- [Ghi chú phiên bản](#ghi-chú-phiên-bản)
- [Phần mềm bên thứ ba](#phần-mềm-bên-thứ-ba)

## Tính năng

- **Hàng đợi theo ngày:** bắt đầu từ một video mốc rồi lùi dần về trước. Ngày nào đã có clip trên kênh của bạn thì tự gạch.
- **Khớp clip thông minh:** ngày tính theo giờ Việt Nam. Buổi live chỉ có ngày ước tính vẫn khớp với clip ghi lệch 1 đến 2 ngày, ưu tiên clip trùng thời lượng.
- **Cần làm:** xen kẽ Non-Talkshow (PewPew Show trước, rồi IRL) và Talkshow, kéo thả để đổi thứ tự.
- **Nhãn live-no-talkshow:** buổi bạn bỏ qua vì không có đoạn nói chuyện được tách riêng khỏi buổi đã làm xong.
- **Lịch đăng:** thứ 3 và thứ 5 cho Non-Talkshow, ngày khác cho talkshow cũ. Đọc lịch hẹn giờ từ YouTube nếu bạn nối kênh.
- **Nối với [PewHauKy](https://github.com/Friendzoner49/PewHauKy) (tuỳ chọn):** tải phụ đề tự động của video trên kênh bạn để PewHauKy làm timeline, rồi nhận tiêu đề và timeline đã duyệt. App ghép timeline vào mô tả, cho xem cũ và mới, thay trên YouTube khi bạn bấm, và hoàn tác được.
- **Dung lượng:** cộng dung lượng thư mục video nguồn và thành phẩm, chỉ ra video nguồn của ngày đã xong để bạn tự dọn.
- **Lịch trên web (tuỳ chọn):** một trang miễn phí trên Cloudflare Pages cho người tải hộ, có nút mở thư mục Google Drive để tải video lên.
- **Tự cập nhật:** kiểm tra GitHub Releases mỗi ngày một lần, đối chiếu SHA-256 trước khi thay tệp.
- **Giao diện sáng, tối** theo Windows, tìm kiếm nhanh (Ctrl+F), thu gọn từng mục.

## Tải về và chạy

1. Tải [**PewPewTracker-windows-x64.zip**](https://github.com/Friendzoner49/youtube-chat-overlay/releases/download/tracker-latest/PewPewTracker-windows-x64.zip) (bản mới nhất). Các bản cũ ở [đây](https://github.com/Friendzoner49/youtube-chat-overlay/releases?q=tracker&expanded=true).
2. Giải nén cả thư mục, mở `PewPewTracker.exe`. Không cần cài đặt.
3. Giữ `WebView2Loader.dll` và thư mục `yt-dlp` nằm cạnh `PewPewTracker.exe`.
4. Lần đầu Windows có thể hiện "Windows protected your PC" vì exe chưa ký số: bấm **More info** rồi **Run anyway**.

Yêu cầu: Windows 10 hoặc 11 bản 64 bit, có Microsoft Edge WebView2 Runtime (Windows 11 có sẵn).

## Cập nhật

Từ bản 0.2.23, app tự kiểm tra bản mới khi mở (mỗi ngày một lần). Có bản mới thì góc trên hiện nút **Có bản mới**.

1. Mở **Cài đặt**, mục **Phiên bản**, bấm **Cập nhật lên …**.
2. App tải gói từ trang Releases của repo này (chỉ xét các bản có thẻ `tracker-v…`, bỏ qua bản của ChatOverlay), đối chiếu mã SHA-256, thay tệp của app rồi tự mở lại.

Từ bản 0.2.26, app tự tải ngầm bản mới và cài khi bạn đóng app, không cần bấm (tắt được trong Cài đặt > Phiên bản). Dữ liệu, lịch, kết nối YouTube và trang web của bạn giữ nguyên. Tệp cũ được đổi tên thành `.old` và tự xoá ở lần mở sau.

## Dùng nhanh

1. Mở **Cài đặt**, mục **Dữ liệu từ YouTube**, bấm **Nhập file dữ liệu…** nếu bạn có file dữ liệu dạng `PewPew-du-lieu-….json`. Hàng đợi hiện ngay, không cần VPN.
2. Bấm **Quét lại** ở góc trên: app đọc tiêu đề, ngày, thời lượng của các buổi live và clip trên kênh bạn.
3. Chọn **Thư mục nguồn** và **Thư mục thành phẩm** để app tính dung lượng.
4. Làm xong một ngày thì bấm **Đã làm xong ngày này**. Buổi không có talkshow thì bấm **Bỏ qua** (gắn nhãn live-no-talkshow).
5. Bấm ra ngoài hộp **Cài đặt** là tự lưu rồi đóng. Muốn bỏ thay đổi thì bấm **Đóng không lưu**.

Hướng dẫn đầy đủ bằng tiếng Việt nằm trong [docs/HUONG-DAN.txt](docs/HUONG-DAN.txt) (cũng có trong gói tải về).

## Lịch trên web cho người tải hộ

Phần này tuỳ chọn và miễn phí. App đẩy lịch lên một trang Cloudflare Pages của bạn:

- Ai có link xem đều xem được lịch và mục Cần làm.
- Người có **link người tải** đánh dấu được Đã tải, Bỏ qua, Đã làm ở thẻ **Cần tải**, và thấy nút **Mở Google Drive để tải lên**. Link Drive đặt trong Cài đặt của app, không nằm trong lịch công khai.
- Mỗi video ở thẻ Cần tải có nút **Mở trong ChatOverlay**: [ChatOverlay](https://github.com/Friendzoner49/youtube-chat-overlay) (bản 1.3.1 trở lên) mở ra với link dán sẵn ở tab Tải video, người tải chỉ cần bấm Tải video.
- Thay đổi làm trên web được app trên máy kéo về và ghi lại.

Cách dựng trang: xem mục 15 trong [HUONG-DAN](docs/HUONG-DAN.txt). Mã trang nằm ở [web/worker.js](web/worker.js): một tệp `_worker.js` cùng một KV namespace tên `LICH`.

## Quyền riêng tư và an toàn

- Tracker không tự tải video. `yt-dlp` chỉ được gọi với `--skip-download` để đọc thông tin. Khi bạn bật Tự tải stream cũ và bấm Duyệt, ChatOverlay (cùng máy) tải đúng những video đó.
- App không xoá tệp nào. Chỗ cần dọn chỉ được liệt kê để bạn tự xoá.
- Nối YouTube dùng OAuth của chính bạn với quyền `youtube.force-ssl` (từ 0.3.0; Google không có quyền nào nhỏ hơn cho việc tải phụ đề và sửa mô tả). App chỉ đọc thông tin video, tải phụ đề, và gửi `videos.update` với `part=snippet` khi bạn bấm. App không đăng video, không xoá, không đổi chế độ riêng tư. Kết nối cũ chỉ có quyền đọc vẫn dùng được cho lịch đăng.
- Mã đăng nhập Google được Windows mã hoá (DPAPI), chỉ tài khoản Windows của bạn trên máy đó mở được.
- PewHauKy nói chuyện với app qua `127.0.0.1` bằng một mã riêng. Mã đó chỉ hỏi được phụ đề và gửi đề xuất, không thay được gì trên YouTube. Yêu cầu từ trang web bị từ chối.
- Dữ liệu nằm ở `%LOCALAPPDATA%\PewPewTracker\data.json`. App không gửi dữ liệu đi đâu, trừ khi bạn tự bật Lịch trên web.
- Gói cập nhật chỉ được tải từ trang Releases của repo này và phải khớp mã SHA-256 mà GitHub công bố.

## Dựng từ mã nguồn

Cần [Rust](https://www.rust-lang.org/tools/install) bản ổn định.

Chỉ lấy nhánh Tracker, không kèm mã ChatOverlay:

```
git clone -b pewpew-tracker --single-branch https://github.com/Friendzoner49/youtube-chat-overlay pewpew-tracker
cd pewpew-tracker
```

Trên Windows:

```
cargo build --release
```

Dựng chéo từ Linux:

```
rustup target add x86_64-pc-windows-gnu
sudo apt install mingw-w64
cargo build --release --target x86_64-pc-windows-gnu
```

Tệp chạy nằm ở `target/…/release/pewpew-tracker.exe`. Đổi tên thành `PewPewTracker.exe`, đặt cạnh `WebView2Loader.dll` (từ gói NuGet Microsoft.Web.WebView2) và thư mục `yt-dlp` chứa [yt-dlp.exe](https://github.com/yt-dlp/yt-dlp/releases).

Phát hành bản mới: tăng `version` trong `Cargo.toml`, ghi mục mới ở cuối `docs/HUONG-DAN.txt`, đẩy lên nhánh `pewpew-tracker`. Rồi vào tab **Actions** của repo, chọn **PewPew Tracker release**, bấm **Run workflow**. GitHub tự dựng gói Windows (kèm yt-dlp mới nhất), tạo bản phát hành `tracker-v<version>` kèm `PewPewTracker-windows-x64.zip`, lấy mục cuối của HUONG-DAN làm ghi chú, và không đặt làm "latest" (để không ảnh hưởng ChatOverlay). App đang chạy sẽ tự tải bản đó và cài khi đóng app.

## Cấu trúc thư mục

```
src/            mã Rust
  main.rs       khởi động
  server.rs     máy chủ nội bộ, các đường dẫn /api/… cho giao diện
  ui.rs         cửa sổ WebView2
  store.rs      lưu data.json, nhập file dữ liệu
  ytdl.rs       gọi yt-dlp (chỉ đọc)
  youtube.rs    nối YouTube Data API, đọc lịch đăng
  captions.rs   tải phụ đề cho PewHauKy
  publish.rs    ghép timeline vào mô tả, xem trước, thay, hoàn tác
  link.rs       cổng nối với PewHauKy trên máy này
  disk.rs       tính dung lượng thư mục
  web.rs        đồng bộ với Lịch trên web
  update.rs     tự cập nhật từ GitHub Releases
web/            giao diện (HTML, CSS, JS nhúng vào exe) và worker.js cho Cloudflare Pages
docs/           hướng dẫn, ghi chú bên thứ ba, ảnh xem trước
assets/         biểu tượng app
```

## Ghi chú phiên bản

Xem [các bản phát hành của PewPew Tracker](https://github.com/Friendzoner49/youtube-chat-overlay/releases?q=tracker&expanded=true). Thay đổi của từng bản cũng được ghi ở các mục cuối của [HUONG-DAN](docs/HUONG-DAN.txt).

## Phần mềm bên thứ ba

Gói tải về có kèm yt-dlp (Unlicense) và `WebView2Loader.dll` của Microsoft. Danh sách đầy đủ và giấy phép ở [docs/THIRD-PARTY-NOTICES.md](docs/THIRD-PARTY-NOTICES.md).

## Giấy phép

Mã nguồn nằm trong repo này nên theo [giấy phép của repo](https://github.com/Friendzoner49/youtube-chat-overlay/blob/master/LICENSE).
