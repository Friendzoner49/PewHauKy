//! 0.3.1: so phụ đề của clip với phụ đề các buổi live quanh ngày clip, cho những lần ghép chưa chắc.
//! Clip trên kênh bạn: phụ đề lấy qua YouTube (captions.rs, cần "Nối lại YouTube"). Buổi live của PewPew: phụ đề
//! tự động lấy bằng yt-dlp (không tải video); video 18+ cần đăng nhập, video bị chặn vùng cần VPN.
//! Phụ đề rút gọn thành chữ thường, lưu ở thư mục captext để không phải tải lại. Điểm là tỉ lệ cụm 4 chữ liền nhau
//! của clip có trong buổi live: cùng một đoạn tiếng thì phụ đề tự động gần như trùng, khác buổi thì gần 0.

use crate::util::{data_dir, log, now_secs};
use crate::{captions, store};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};

static RUNNING: AtomicBool = AtomicBool::new(false);
/// số clip mỗi ngày được lấy phụ đề qua YouTube (mỗi clip khoảng 250 đơn vị hạn mức, mỗi ngày có 10.000)
const CLIPS_PER_DAY: u64 = 15;

fn dir() -> std::path::PathBuf {
    data_dir().join("captext")
}

/// Bỏ số thứ tự, mốc thời gian, thẻ và dòng lặp của tệp phụ đề .srt hoặc .vtt, còn lại chữ.
pub fn sub_text(raw: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    for l in raw.lines() {
        let l = l.trim();
        if l.is_empty() || l.contains("-->") || l == "WEBVTT" || l.starts_with("Kind:") || l.starts_with("Language:") || l.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let mut t = String::new();
        let mut tag = false;
        for c in l.chars() {
            match c {
                '<' => tag = true,
                '>' => tag = false,
                _ if !tag => t.push(c),
                _ => {}
            }
        }
        let t = t.trim().to_string();
        // phụ đề tự động .vtt lặp mỗi dòng hai lần khi cuộn
        if !t.is_empty() && out.last() != Some(&t) {
            out.push(t);
        }
    }
    out.join(" ")
}

fn words(text: &str) -> Vec<String> {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect()
}

fn grams(w: &[String]) -> HashSet<String> {
    w.windows(4).map(|g| g.join(" ")).collect()
}

/// Tỉ lệ cụm 4 chữ của clip có trong buổi live (0 đến 1).
pub fn score(clip: &str, live: &str) -> f64 {
    let c = grams(&words(clip));
    if c.len() < 30 {
        return -1.0; // quá ít chữ để so
    }
    let l = grams(&words(live));
    c.iter().filter(|g| l.contains(*g)).count() as f64 / c.len() as f64
}

fn cached(id: &str) -> Option<String> {
    std::fs::read_to_string(dir().join(format!("{id}.txt"))).ok()
}
fn put(id: &str, text: &str) {
    let _ = std::fs::create_dir_all(dir());
    let _ = std::fs::write(dir().join(format!("{id}.txt")), text);
}

/// Chữ trong phụ đề của clip (qua YouTube) hoặc lý do không lấy được.
fn clip_text(id: &str, budget: &mut u64) -> Result<String, String> {
    if let Some(t) = cached(id) {
        return Ok(t);
    }
    if *budget == 0 {
        return Err("hết lượt lấy phụ đề clip hôm nay, mai app thử tiếp".into());
    }
    let r = captions::get(id, true);
    // chỉ tính lượt khi YouTube thật sự trả lời (có hoặc chưa có phụ đề)
    if matches!(r["state"].as_str(), Some("ok") | Some("none")) {
        *budget -= 1;
    }
    match r["state"].as_str() {
        Some("ok") => {
            let t = sub_text(r["srt"].as_str().unwrap_or(""));
            put(id, &t);
            Ok(t)
        }
        Some("none") => Err("clip chưa có phụ đề tự động trên YouTube".into()),
        _ => Err(format!("không lấy được phụ đề clip ({})", r["msg"].as_str().unwrap_or("lỗi"))),
    }
}

/// Chữ trong phụ đề tự động của buổi live (qua yt-dlp) hoặc lý do không lấy được.
fn live_text(id: &str) -> Result<String, String> {
    if let Some(t) = cached(id) {
        return Ok(t);
    }
    let tmp = dir().join("tmp");
    let r = crate::ytdl::stream_subs(id, &tmp);
    let out = match r {
        Ok(p) => {
            let raw = std::fs::read_to_string(&p).unwrap_or_default();
            let _ = std::fs::remove_file(&p);
            let t = sub_text(&raw);
            put(id, &t);
            Ok(t)
        }
        Err((kind, msg)) => Err(match kind.as_str() {
            "age" => "buổi live giới hạn độ tuổi (kênh 18+), yt-dlp cần đăng nhập mới đọc được phụ đề".to_string(),
            "region" | "unavailable" => "buổi live bị chặn ở ngoài Việt Nam, cần bật VPN để đọc phụ đề".to_string(),
            "none" => "buổi live không có phụ đề tiếng Việt".to_string(),
            "net" | "bot" => "lỗi mạng hoặc YouTube đòi xác minh, thử lại sau".to_string(),
            "noytdlp" => msg,
            _ => format!("yt-dlp không đọc được phụ đề buổi live: {msg}"),
        }),
    };
    out
}

/// Chạy so phụ đề cho danh sách {clip, lives:[id…]} ở luồng phụ. Kết quả ghi vào store["capm"][clip].
pub fn run(b: &Value) -> Result<Value, String> {
    if RUNNING.swap(true, Ordering::SeqCst) {
        return Ok(json!({"running": true}));
    }
    let jobs: Vec<(String, Vec<String>)> = b["items"]
        .as_array()
        .into_iter()
        .flatten()
        .take(40)
        .filter_map(|x| {
            let c = x["clip"].as_str().filter(|i| crate::ytdl::valid_id(i))?.to_string();
            let l: Vec<String> = x["lives"].as_array()?.iter().filter_map(|i| i.as_str().filter(|i| crate::ytdl::valid_id(i)).map(String::from)).take(12).collect();
            Some((c, l))
        })
        .collect();
    std::thread::spawn(move || {
        let day = now_secs() / 86400;
        let mut budget = {
            let s = store::get();
            if s["capmDay"].as_u64() == Some(day) { s["capmLeft"].as_u64().unwrap_or(0) } else { CLIPS_PER_DAY }
        };
        for (clip, lives) in jobs {
            let mut res = json!({"at": now_secs(), "scores": {}, "errs": {}});
            match clip_text(&clip, &mut budget) {
                Err(e) => res["err"] = json!(e),
                Ok(ct) => {
                    for l in &lives {
                        match live_text(l) {
                            Ok(lt) => res["scores"][l] = json!((score(&ct, &lt) * 1000.0).round() / 1000.0),
                            Err(e) => res["errs"][l] = json!(e),
                        }
                    }
                }
            }
            store::with(|d| {
                d["capm"][&clip] = res;
                d["capmDay"] = json!(day);
                d["capmLeft"] = json!(budget);
            });
            store::flush();
        }
        log("capm: done");
        RUNNING.store(false, Ordering::SeqCst);
    });
    Ok(json!({"running": true}))
}

pub fn status() -> Value {
    json!({"running": RUNNING.load(Ordering::SeqCst)})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chu_trong_phu_de() {
        let vtt = "WEBVTT\nKind: captions\nLanguage: vi\n\n00:00:01.000 --> 00:00:03.000\nxin <c>chào</c> các bạn\n\n00:00:03.000 --> 00:00:05.000\nxin chào các bạn\nhôm nay mình\n";
        assert_eq!(sub_text(vtt), "xin chào các bạn hôm nay mình");
        let srt = "1\n00:00:01,000 --> 00:00:02,000\nMột hai ba\n\n2\n00:00:02,000 --> 00:00:03,000\nbốn năm\n";
        assert_eq!(sub_text(srt), "Một hai ba bốn năm");
    }
    #[test]
    fn diem() {
        let base: Vec<String> = (0..200).map(|i| format!("w{}", i * 7 % 101)).collect();
        let live = format!("mở đầu buổi live {} kết thúc", base.join(" "));
        let clip = base[20..150].join(" ");
        assert!(score(&clip, &live) > 0.95);
        let other: Vec<String> = (0..200).map(|i| format!("z{i}")).collect();
        assert!(score(&other.join(" "), &live) < 0.01);
        assert!(score("quá ít chữ", &live) < 0.0);
    }
}
