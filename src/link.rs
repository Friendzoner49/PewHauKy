//! Cổng nối với PewHauKy (0.3.0), chỉ trên máy này (127.0.0.1).
//! Tracker ghi link.json trong thư mục dữ liệu: cổng đang chạy, một mã riêng cho việc nối và chỗ đặt app.
//! Mã riêng này chỉ dùng được cho các lệnh /link/…: hỏi phụ đề, gửi hoặc rút lại một đề xuất, hỏi kết quả.
//! KHÔNG có lệnh /link/ nào sửa được gì trên YouTube. Thay trên YouTube nằm ở /api/pub/…, cần mã của chính cửa sổ
//! Tracker (không ghi ra tệp nào) và bản xem trước mà bạn vừa mở.

use crate::util::{data_dir, log, random_token, write_atomic};
use crate::{captions, publish, ui, update, youtube};
use serde_json::{json, Value};
use std::sync::{Mutex, OnceLock};

/// Phiên bản cách nói chuyện giữa hai app.
const API: u32 = 1;
static TOKEN: OnceLock<String> = OnceLock::new();
static SEEN: Mutex<u64> = Mutex::new(0);

fn file() -> std::path::PathBuf {
    data_dir().join("link.json")
}
fn write(port: u16, token: &str) {
    let exe = std::env::current_exe().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
    let v = json!({"api": API, "port": port, "token": token, "pid": std::process::id(), "exe": exe, "version": update::VERSION});
    if let Err(e) = write_atomic(&file(), &serde_json::to_vec_pretty(&v).unwrap_or_default()) {
        log(&format!("link.json: {e}"));
    }
}
pub fn start(port: u16) {
    write(port, TOKEN.get_or_init(random_token));
}
/// Đóng app: bỏ cổng và mã, giữ chỗ đặt app để PewHauKy mở lại được. Nếu một cửa sổ Tracker khác đã ghi đè thì thôi.
pub fn stop() {
    let v: Value = std::fs::read(file()).ok().and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or(Value::Null);
    if v["token"].as_str().is_some() && v["token"].as_str() == TOKEN.get().map(String::as_str) {
        write(0, "");
    }
}
/// Lần cuối PewHauKy gọi tới (giây), 0 là chưa.
pub fn seen() -> u64 {
    *SEEN.lock().unwrap()
}

/// So mã, thời gian so không phụ thuộc chỗ sai.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && !a.is_empty() && a.bytes().zip(b.bytes()).fold(0, |x, (p, q)| x | (p ^ q)) == 0
}

/// Trang web gọi tới thì trình duyệt luôn kèm Origin hoặc Sec-Fetch-Site: từ chối, kể cả khi mã đúng.
pub fn allowed(req: &tiny_http::Request) -> bool {
    let h = |k: &'static str| req.headers().iter().find(|h| h.field.equiv(k)).map(|h| h.value.as_str().to_string());
    req.method().as_str() == "POST"
        && h("Origin").is_none()
        && h("Sec-Fetch-Site").is_none()
        && h("X-Link-Token").map(|t| same(&t, TOKEN.get().map(String::as_str).unwrap_or(""))).unwrap_or(false)
}

pub fn handle(path: &str, b: &Value) -> Option<Result<Value, String>> {
    *SEEN.lock().unwrap() = crate::util::now_secs();
    let s = |k: &str| b[k].as_str().unwrap_or("").to_string();
    Some(match path {
        "/link/hello" => {
            let y = youtube::status();
            Ok(json!({"app": "PewPewTracker", "api": API, "version": update::VERSION, "connected": y["connected"], "canWrite": y["canWrite"], "channel": y["channel"]}))
        }
        "/link/captions" => Ok(captions::get(&s("id"), b["now"].as_bool().unwrap_or(false))),
        "/link/propose" => publish::propose(&s("ref"), &s("id"), &s("title"), &s("timeline")).map(|_| {
            ui::bring_front();
            json!({"ok": true})
        }),
        "/link/status" => Ok(publish::state_of(b["refs"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default())),
        "/link/withdraw" => Ok(json!({"ok": publish::withdraw(&s("ref"), "withdrawn")})),
        "/link/show" => {
            ui::bring_front();
            Ok(json!({"ok": true}))
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn so_ma() {
        assert!(same("ab12", "ab12"));
        assert!(!same("ab12", "ab13") && !same("ab12", "ab1") && !same("", ""));
    }
    /// không lệnh nào ở cổng nối được phép thay YouTube
    #[test]
    fn khong_co_lenh_thay() {
        for p in ["/link/apply", "/link/preview", "/link/publish", "/link/undo", "/api/pub/apply"] {
            assert!(handle(p, &Value::Null).is_none(), "{p}");
        }
    }
}
