//! 0.2.34: tải stream cũ tự động qua ChatOverlay trên cùng máy, chỉ những video bạn đã duyệt.
//! Tracker ghi danh sách vào %LOCALAPPDATA%\ChatOverlay\auto-queue.json; ChatOverlay (đang mở) tải lần lượt
//! video, tiếng và chat vào thư mục video nguồn, rồi ghi tiến độ vào auto-status.json để Tracker hiện.
//! Chỉ chương trình trên máy này ghi được thư mục đó, nên trang web không thể tự bắt đầu tải.

use crate::store;
use crate::ytdl::valid_id;
use serde_json::{json, Value};
use std::path::PathBuf;

fn co_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(PathBuf::from)).unwrap_or_default();
    base.join("ChatOverlay")
}

fn read(name: &str) -> Value {
    std::fs::read_to_string(co_dir().join(name)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null)
}

/// Ghi danh sách tải: {enabled, items:[{id, title}]}. Thư mục lấy từ Cài đặt (thư mục video nguồn).
pub fn set_queue(b: &Value) -> Result<Value, String> {
    let enabled = b["enabled"].as_bool().unwrap_or(false);
    let s = store::get();
    let dir = s["settings"]["srcFolder"].as_str().unwrap_or("").trim().to_string();
    if enabled && (dir.is_empty() || !std::path::Path::new(&dir).is_dir()) {
        return Err("Chưa chọn thư mục video nguồn trong Cài đặt, hoặc thư mục không còn.".into());
    }
    let mut items = Vec::new();
    for it in b["items"].as_array().into_iter().flatten().take(50) {
        let id = it["id"].as_str().unwrap_or("");
        if !valid_id(id) {
            continue;
        }
        let title: String = it["title"].as_str().unwrap_or("").chars().take(200).collect();
        let mut o = json!({ "id": id, "title": title, "dir": dir });
        // bấm Thử lại: ChatOverlay thử lại video đã lỗi, đếm lại từ đầu
        if let Some(r) = it["retry"].as_u64() {
            o["retry"] = json!(r);
        }
        items.push(o);
    }
    let d = co_dir();
    std::fs::create_dir_all(&d).map_err(|e| format!("Không tạo được thư mục của ChatOverlay: {e}"))?;
    let tmp = d.join("auto-queue.json.tmp");
    let q = json!({ "enabled": enabled, "items": items, "from": "PewPew Tracker", "at": crate::util::now_secs() });
    std::fs::write(&tmp, serde_json::to_vec_pretty(&q).unwrap_or_default()).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, d.join("auto-queue.json")).map_err(|e| e.to_string())?;
    Ok(status())
}

/// Danh sách đang giao, tiến độ ChatOverlay ghi lại, và ChatOverlay có đang mở không.
pub fn status() -> Value {
    let q = read("auto-queue.json");
    let st = read("auto-status.json");
    let link = read("link.json");
    json!({
        "enabled": q["enabled"].as_bool().unwrap_or(false),
        "items": q["items"].clone(),
        "status": st["items"].clone(),
        "coApp": st["app"].clone(),
        "coOpen": link["port"].is_number(),
        "coAt": st["at"].clone(),
    })
}
