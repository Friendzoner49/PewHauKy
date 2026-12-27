# Phần mềm bên thứ ba

## yt-dlp (đi kèm, thư mục `yt-dlp/`)
- Nguồn: <https://github.com/yt-dlp/yt-dlp>, tệp `yt-dlp.exe` chính thức. Giấy phép: Unlicense (`yt-dlp/LICENSE.txt`).
- PewPew Tracker chỉ gọi yt-dlp để đọc thông tin video, luôn kèm `--skip-download`.

## Microsoft WebView2 (`WebView2Loader.dll`)
- Từ gói NuGet Microsoft.Web.WebView2 (qua crate `webview2-com-sys`), theo giấy phép của Microsoft WebView2 SDK.

## Thư viện Rust
- `wry`, `tao` (Apache-2.0 / MIT), `rfd` (MIT), `tiny_http` (Apache-2.0 / MIT), `serde`, `serde_json` (Apache-2.0 / MIT), `winresource` (MIT), `sha2` cùng `digest`, `block-buffer`, `crypto-common`, `hybrid-array`, `cpufeatures`, `const-oid` (Apache-2.0 / MIT).

## curl (có sẵn trong Windows 10/11, không đi kèm)
- Khi bạn nối YouTube, app gọi `curl.exe` của Windows để đọc dữ liệu từ Google (chỉ đọc).

## tar (có sẵn trong Windows 10/11, không đi kèm)
- Khi cập nhật, app gọi `tar.exe` của Windows để giải nén gói tải từ GitHub.


## Fragma UI (phong cách giao diện, từ bản 0.3.4)

Bảng màu, độ bo góc và kiểu nút trong `web/app.css` (phần ghi "0.3.4") phỏng theo các mẫu ứng dụng làm việc của
Fragma UI, https://github.com/minh-kendo25/Fragma-UI. Không chép mã React, phông chữ hay ảnh nào của dự án đó.

MIT License

Copyright (c) 2026 Fragma UI contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
