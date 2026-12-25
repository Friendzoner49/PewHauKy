//! Tải phụ đề của một video trên kênh bạn bằng YouTube Data API, cho PewHauKy làm timeline.
//! Mỗi lần xem có phụ đề chưa tốn 50 đơn vị hạn mức, tải về tốn 200 (mỗi ngày có 10.000). Video vừa đăng thường
//! chưa có phụ đề tự động, nên các lần hỏi tự động được giãn ra và có giới hạn mỗi ngày.

use crate::util::{data_dir, log, now_secs, write_atomic};
use crate::youtube::{self, ApiErr};
use serde_json::{json, Value};
use std::sync::Mutex;

/// các lần hỏi tự động trong một ngày dùng tối đa chừng này đơn vị
const AUTO_BUDGET: u64 = 2500;
const LIST_COST: u64 = 50;
static BUSY: Mutex<()> = Mutex::new(());

fn file() -> std::path::PathBuf {
    data_dir().join("captions.json")
}
fn load() -> Value {
    std::fs::read(file()).ok().and_then(|d| serde_json::from_slice(&d).ok()).filter(Value::is_object).unwrap_or_else(|| json!({}))
}
fn save(v: &Value) {
    if let Err(e) = write_atomic(&file(), &serde_json::to_vec(v).unwrap_or_default()) {
        log(&format!("captions.json: {e}"));
    }
}

/// Chờ bao lâu mới hỏi lại một video chưa có phụ đề, theo thời gian đã chờ từ lần hỏi đầu.
fn gap(waited: u64) -> u64 {
    match waited {
        0..=21_600 => 25 * 60,
        21_601..=172_800 => 2 * 3600,
        _ => 12 * 3600,
    }
}

/// Chọn phụ đề: tự động tiếng Việt, rồi phụ đề tiếng Việt bạn tự tải lên, rồi phụ đề tự động tiếng khác.
fn choose(items: &[Value]) -> Option<&Value> {
    let ok = |c: &&Value| c["snippet"]["status"].as_str().unwrap_or("serving") == "serving" && c["snippet"]["isDraft"].as_bool() != Some(true) && c["id"].is_string();
    let auto = |c: &Value| c["snippet"]["trackKind"].as_str().map(|k| k.eq_ignore_ascii_case("asr")).unwrap_or(false);
    let vi = |c: &Value| c["snippet"]["language"].as_str().map(|l| l == "vi" || l.starts_with("vi-")).unwrap_or(false);
    let l: Vec<&Value> = items.iter().filter(ok).collect();
    [&(|c: &Value| auto(c) && vi(c)) as &dyn Fn(&Value) -> bool, &vi, &auto].iter().find_map(|f| l.iter().copied().find(|c| f(c)))
}

fn bad(e: ApiErr) -> Value {
    json!({"state": "error", "code": e.reason, "msg": e.vi()})
}

/// `now`: người dùng vừa bấm, bỏ qua phần giãn nhịp (vẫn cách nhau ít nhất một phút).
/// state: ok (kèm srt), none (chưa có), wait (chưa tới lúc hỏi lại), error.
pub fn get(id: &str, now: bool) -> Value {
    if !crate::ytdl::valid_id(id) {
        return bad(ApiErr::new("badId", "Mã video không đúng."));
    }
    let _g = BUSY.lock().unwrap();
    if let Err(e) = youtube::can_write() {
        return bad(e);
    }
    let t = now_secs();
    let mut m = load();
    // ngày theo giờ bờ Tây nước Mỹ, lúc Google đặt lại hạn mức (lệch một giờ vào mùa hè cũng không sao)
    let day = (t - 8 * 3600) / 86400;
    if m["day"].as_u64() != Some(day) {
        m["day"] = json!(day);
        m["used"] = json!(0);
        if let Some(v) = m["v"].as_object_mut() {
            v.retain(|_, x| x["last"].as_u64().map(|l| t.saturating_sub(l) < 30 * 86400).unwrap_or(false));
        }
    }
    let (first, last) = (m["v"][id]["first"].as_u64().unwrap_or(t), m["v"][id]["last"].as_u64().unwrap_or(0));
    let wait = if now { 60 } else { gap(last.saturating_sub(first)) };
    if last > 0 && t < last + wait {
        return json!({"state": "wait", "next": last + wait});
    }
    if !now && m["used"].as_u64().unwrap_or(0) + LIST_COST > AUTO_BUDGET {
        return json!({"state": "wait", "next": (day + 1) * 86400 + 8 * 3600});
    }
    let r = fetch(id);
    let none = matches!(&r, Ok(v) if v["state"] == "none");
    if none {
        m["v"][id] = json!({"first": first, "last": t});
    } else if let Some(v) = m["v"].as_object_mut() {
        v.remove(id);
    }
    if !now && r.is_ok() {
        m["used"] = json!(m["used"].as_u64().unwrap_or(0) + LIST_COST);
    }
    save(&m);
    match r {
        Ok(mut v) => {
            if none {
                v["next"] = json!(t + gap(t.saturating_sub(first)));
            }
            v
        }
        Err(e) => {
            log(&format!("captions {id}: {} {} {}", e.code, e.reason, e.msg));
            bad(e)
        }
    }
}

fn fetch(id: &str) -> Result<Value, ApiErr> {
    let v = youtube::api_json("GET", &format!("videos?part=snippet,contentDetails&id={id}"), None)?;
    let v = &v["items"][0];
    if !v.is_object() {
        return Err(ApiErr::new("videoNotFound", ""));
    }
    let (mine, name) = youtube::my_channel()?;
    if v["snippet"]["channelId"].as_str() != Some(mine.as_str()) {
        return Err(ApiErr::new("notMine", &format!("Video này không nằm trên kênh đang nối ({name}). YouTube chỉ cho tải phụ đề của video trên kênh mình.")));
    }
    let info = json!({"title": v["snippet"]["title"], "dur": v["contentDetails"]["duration"].as_str().and_then(youtube::iso_dur)});
    let l = youtube::api_json("GET", &format!("captions?part=snippet&videoId={id}"), None)?;
    let items = l["items"].as_array().cloned().unwrap_or_default();
    let Some(c) = choose(&items) else {
        return Ok(json!({"state": "none", "title": info["title"], "dur": info["dur"]}));
    };
    let srt = youtube::api("GET", &format!("captions/{}?tfmt=srt", youtube::enc(c["id"].as_str().unwrap_or(""))), None)?;
    let srt = srt.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    if !srt.contains("-->") {
        return Err(ApiErr::new("badCaption", "YouTube trả về phụ đề trống, thử lại sau."));
    }
    log(&format!("captions {id}: {} bytes, {}", srt.len(), c["snippet"]["language"]));
    Ok(json!({"state": "ok", "srt": srt, "title": info["title"], "dur": info["dur"], "lang": c["snippet"]["language"], "kind": c["snippet"]["trackKind"]}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chon_phu_de() {
        let c = |id: &str, kind: &str, lang: &str, st: &str, draft: bool| json!({"id": id, "snippet": {"trackKind": kind, "language": lang, "status": st, "isDraft": draft}});
        let pick = |l: &[Value]| choose(l).and_then(|x| x["id"].as_str().map(String::from));
        assert_eq!(pick(&[c("a", "standard", "vi", "serving", false), c("b", "asr", "vi", "serving", false)]).as_deref(), Some("b"));
        assert_eq!(pick(&[c("a", "ASR", "en", "serving", false), c("b", "standard", "vi-VN", "serving", false)]).as_deref(), Some("b"));
        assert_eq!(pick(&[c("a", "asr", "en", "serving", false), c("b", "standard", "en", "serving", false)]).as_deref(), Some("a"));
        assert_eq!(pick(&[c("a", "asr", "vi", "syncing", false), c("b", "standard", "vi", "serving", true), c("d", "standard", "en", "serving", false)]), None);
        assert_eq!(pick(&[]), None);
    }
    #[test]
    fn gian_nhip() {
        assert_eq!((gap(0), gap(7 * 3600), gap(5 * 86400)), (1500, 7200, 43200));
        // một video chờ mãi trong ngày đầu: số lần hỏi vẫn nằm trong phần dành cho hỏi tự động
        let (mut t, mut n) = (0, 0);
        while t < 86400 {
            n += 1;
            t += gap(t);
        }
        assert!(n * LIST_COST < AUTO_BUDGET, "{n}");
    }
}
