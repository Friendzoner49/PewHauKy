<p align="center"><img src="assets/logo.png" width="109" alt="Logo PewHauKy"></p>
<h1 align="center">PewHauKy</h1>
<p align="center">Cắt ghép talkshow và buổi live rất dài, đè được live chat lên video. Dành cho Windows.</p>
<p align="center"><a href="README.md">English</a> · <b>Tiếng Việt</b> · <a href="README.ru.md">Русский</a></p>

<p align="center">
  <a href="https://github.com/Friendzoner49/PewHauKy/releases/latest"><img src="https://img.shields.io/github/v/release/Friendzoner49/PewHauKy?label=phi%C3%AAn%20b%E1%BA%A3n&color=125fd6" alt="phiên bản"></a>
  <img src="https://img.shields.io/badge/n%E1%BB%81n%20t%E1%BA%A3ng-Windows%2010%20%7C%2011-125fd6" alt="Windows 10 | 11">
  <a href="LICENSE"><img src="https://img.shields.io/badge/gi%E1%BA%A5y%20ph%C3%A9p-GPL--3.0-2ea552" alt="GPL-3.0"></a>
</p>

<p align="center"><a href="https://github.com/Friendzoner49/PewHauKy/releases/latest"><img src="assets/download-vi.svg" height="64" alt="Tải về cho Windows"></a></p>
<p align="center"><a href="https://github.com/Friendzoner49/PewHauKy/releases">Mọi phiên bản và ghi chú thay đổi</a></p>

<p align="center"><a href="#app-làm-được-gì">App làm được gì</a> · <a href="#cài-đặt">Cài đặt</a> · <a href="#bắt-đầu-nhanh">Bắt đầu nhanh</a> · <a href="#nên-biết">Nên biết</a> · <a href="#báo-lỗi">Báo lỗi</a> · <a href="#dựng-từ-mã-nguồn">Dựng từ mã nguồn</a></p>

PewHauKy là app Windows gọn nhẹ để cắt và ghép các video rất dài, như talkshow hay buổi phát trực tiếp 7 đến 12 tiếng. App còn đè được khung live chat nền trong suốt lên hình. Giao diện có tiếng Việt, tiếng Anh và tiếng Nga.

PewHauKy là bản remake VideoReDo, viết lại từ đầu bằng Rust. App giữ cách làm quen thuộc của VideoReDo: đánh dấu, cắt, ghép và chép nguyên những đoạn không cần mã hóa lại. Thêm vào đó là live chat đè lên video, hàng đợi xuất và mã hóa bằng card đồ họa. Đây là dự án độc lập, không dùng mã nguồn của VideoReDo và không liên kết với hãng làm ra VideoReDo.

![Màn hình chính](docs/main-vi.png)

## App làm được gì

- **Cắt video dài:** đánh dấu đầu, đánh dấu cuối, bấm một phím. Xem trước bằng dải ảnh và sóng âm, chính xác tới từng khung. Rê chuột trên thanh thời gian để thấy hình ở chỗ đó, kéo hai mốc bằng chuột, lăn chuột để tiến lùi, giữ Alt rồi lăn để phóng to.
- **Ghép video:** nối nhiều buổi lại và xuất thành một file.
- **Đè live chat:** kéo và đổi cỡ file MOV trong suốt (ProRes 4444), ví dụ file xuất từ ChatOverlay. Chat được cắt theo video, và app nhớ vị trí theo từng độ phân giải.
- **Kiểm tra thời lượng chat:** chat và video lệch nhau quá 1 giây thì app báo lỗi và không thêm.
- **Xuất nhanh:** đoạn không có chat được chép nguyên khi video gốc cho phép. Phần còn lại mã hóa bằng card đồ họa (NVIDIA NVENC, AMD AMF), hoặc bằng CPU nếu máy không có.
- **Xuất ở nền:** xếp nhiều video vào hàng đợi và cắt tiếp video khác.
- **Hợp với YouTube:** bitrate dựa trên mức YouTube khuyến nghị, và app ước tính dung lượng trước khi xuất.
- **Tiến độ trên thanh taskbar:** icon của app đầy dần khi đang xuất, kể cả lúc cửa sổ đã thu nhỏ.
- **Tự cập nhật:** có bản mới trên GitHub thì app hiện một nút. App chỉ tải và thay bản mới khi bạn đồng ý.
- **Phím tắt tự đặt:** đổi được từng phím. Để chuột vào nút nào thì hiện chức năng và phím của nút đó.

## Cài đặt

1. Mở [bản mới nhất](../../releases/latest), tải file có đuôi `windows.zip` rồi giải nén.
2. Mở `PewHauKy.exe`, không cần cài gì thêm.

App chưa có chữ ký số nên lần đầu Windows có thể hiện "Windows protected your PC". App cần Windows 10 hoặc 11 bản 64-bit.

App tự chọn ngôn ngữ theo Windows. Đổi lúc nào cũng được trong menu **Ngôn ngữ**. Cỡ chữ và nút nằm trong **Tệp > Cài đặt**.

Nút mặt trời hoặc mặt trăng ở góc trên bên phải đổi nền sáng, tối. App cũng tự đổi theo giờ của máy: sáng từ 6:00, tối từ 18:00. Bạn tắt được việc này trong **Tệp > Cài đặt**.

Muốn cập nhật thì bấm **Trợ giúp > Kiểm tra bản mới**. Khi mở, app cũng đọc danh sách bản phát hành trên GitHub, nhiều nhất 20 giờ một lần, và không gửi gì về bạn hay video của bạn. Bạn tắt được việc này trong **Tệp > Cài đặt**.

## Bắt đầu nhanh

1. Kéo video vào cửa sổ. Nếu có file chat cùng tên nằm cạnh, app sẽ gợi ý thêm vào.
2. Bấm `I` ở đầu đoạn, `O` ở cuối đoạn, rồi `X` để cắt bỏ. Bấm `T` nếu chỉ muốn giữ đoạn đó.
3. Bấm **Xuất video**, xem lại cài đặt, rồi bấm **Bắt đầu xuất**.

| Phím | Chức năng | Phím | Chức năng |
| --- | --- | --- | --- |
| `Space` | Phát hoặc dừng | `Ctrl+O` | Mở video |
| `←` `→` | 1 khung | `Ctrl+J` | Ghép thêm video |
| `Ctrl+←` `Ctrl+→` | 5 giây | `Ctrl+L` | Thêm chat |
| `PageUp` `PageDown` | 1 phút | `Ctrl+S` | Lưu dự án |
| `=` `-` `0` | Phóng to, thu nhỏ, hiện cả video | `Ctrl+E` | Xuất video |
| `Ctrl+Z` `Ctrl+Y` | Hoàn tác, làm lại | `Ctrl+U` | Hàng đợi xuất |

Danh sách đầy đủ ở menu **Trợ giúp > Phím tắt**.

## Nên biết

- Đoạn có chat luôn phải mã hóa lại. Đoạn không có chat chỉ được chép nguyên khi định dạng, cỡ hình và fps giống file xuất.
- Nếu video gốc là AV1 hoặc VP9 bitrate thấp, mức YouTube khuyến nghị có thể làm file xuất nặng gấp mấy lần file gốc. Muốn nhẹ hơn thì chọn H.265, **Nhẹ hơn 30%** hoặc tự đặt bitrate.
- Video dọc mở, cắt, ghép và xuất được như video ngang, kể cả video quay bằng điện thoại. Video điện thoại có cờ xoay hoặc HDR luôn được mã hóa lại, và HDR được đổi sang màu SDR thường.
- Khi ghép video dọc với video ngang, khung hình theo video dài nhất, video còn lại có viền đen.
- Tab **Timeline & tiêu đề** là phần tùy chọn. Tab này cần một bộ máy riêng cài trên máy, không nằm trong kho mã này. Bản thân PewHauKy không gọi dịch vụ AI nào. Các phần khác chạy bình thường khi không có bộ máy.
- Khi có [PewPew Tracker](https://github.com/Friendzoner49/PewHauKy/tree/pewpew-tracker) trên cùng máy, tab này lấy được phụ đề tự động của video trên kênh bạn, và đẩy tiêu đề, timeline đã duyệt sang Tracker. YouTube chỉ đổi khi bạn bấm trong Tracker. PewHauKy không giữ mã đăng nhập YouTube.

## PewPew Tracker

Nhánh [`pewpew-tracker`](https://github.com/Friendzoner49/PewHauKy/tree/pewpew-tracker) của repo này là PewPew Tracker: app Windows theo dõi tiến độ cắt talkshow từ các buổi live cũ, ghép clip đã đăng với buổi live, lập danh sách cần tải. Giao diện tiếng Việt.

- Tải: [**PewPewTracker-windows-x64.zip**](https://github.com/Friendzoner49/PewHauKy/releases/download/tracker-latest/PewPewTracker-windows-x64.zip). Các bản cũ ở [đây](https://github.com/Friendzoner49/PewHauKy/releases?q=tracker&expanded=true).
- Bản phát hành của Tracker dùng thẻ `tracker-v…` và không bao giờ được đặt làm bản mới nhất, nên link tải và bộ cập nhật của PewHauKy không bị ảnh hưởng. Để phát hành: tab **Actions**, chọn **PewPew Tracker release**, bấm **Run workflow** trên nhánh `main`.
- Mã nguồn của Tracker theo giấy phép MIT (tệp `LICENSE` trên nhánh đó).

## Báo lỗi

Vào menu **Trợ giúp > Lấy file log để gửi báo lỗi** rồi đính kèm file đó vào issue. File log ghi loại card, driver, cài đặt xuất và lỗi. Trong đó có cả tên và thư mục các file video của bạn, nên hãy xem qua trước khi đăng.

## Dựng từ mã nguồn

Xem phần [Build from source](README.md#build-from-source) trong bản tiếng Anh.

## Giấy phép

GPL-3.0-or-later, xem [LICENSE](LICENSE). PewHauKy.exe có gắn FFmpeg và x264 theo GPL, nên ai chia sẻ file exe thì cũng phải chia sẻ mã nguồn này. Các thư viện khác ở [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt).

Giao diện app dựa theo ý tưởng từ các bản ghi chú thiết kế trong [awesome-design-md](https://github.com/VoltAgent/awesome-design-md).
