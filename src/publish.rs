//! Thay tiêu đề và mô tả của một video đã có trên kênh bằng bản đã duyệt trong PewHauKy.
//! PewHauKy chỉ gửi đề xuất. Bạn mở bản xem trước (tiêu đề, mô tả cũ và mới) trong Tracker, bấm "Thay trên YouTube"
//! thì app mới sửa, và sửa đúng bản bạn vừa xem. Bản cũ được lưu trước khi sửa để hoàn tác.
//! Chỉ gửi phần snippet: chế độ riêng tư, giờ hẹn đăng, ảnh bìa không bị đụng tới.

use crate::util::{data_dir, log, now_secs, random_token, write_atomic};
use crate::youtube::{self, ApiErr};
use crate::{store, ytdl};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Mutex;

const KEEP: usize = 300;
pub const TPL: &str = "Timeline:\n{timeline}";

// ---------- ghép timeline vào mô tả ----------
/// Mốc giờ ở đầu dòng ("8:17", "1:05:10"), ra giây.
pub fn moc(line: &str) -> Option<i64> {
    let l = line.trim_start();
    let n = l.find(|c: char| !c.is_ascii_digit() && c != ':').unwrap_or(l.len());
    let p: Vec<&str> = l[..n].split(':').collect();
    if !(2..=3).contains(&p.len()) || p.iter().any(|x| x.is_empty() || x.len() > 3) || p[1..].iter().any(|x| x.len() != 2) {
        return None;
    }
    if l[n..].starts_with(|c: char| c.is_alphanumeric()) {
        return None;
    }
    let v: Vec<i64> = p.iter().filter_map(|x| x.parse().ok()).collect();
    if v[1..].iter().any(|x| *x > 59) {
        return None;
    }
    Some(v.iter().fold(0, |a, x| a * 60 + x))
}
/// Dòng chỉ có chữ "Timeline" (có thể kèm dấu hay ký hiệu).
fn is_head(line: &str) -> bool {
    line.chars().filter(|c| c.is_alphanumeric()).collect::<String>().eq_ignore_ascii_case("timeline")
}
pub fn clean_tl(s: &str) -> String {
    s.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
}

/// Ghép timeline vào mô tả, mọi chữ khác giữ nguyên từng ký tự. Trả về mô tả mới và cách ghép.
/// - đã có khối từ 3 dòng mốc trở lên, bắt đầu từ giây 0: thay đúng khối đó
/// - có dòng "Timeline:": chèn ngay dưới, và thay các dòng mốc còn sót ngay dưới dòng đó
/// - không có cả hai: thêm vào cuối
/// - mô tả trống: dùng mẫu của bạn, chỗ {timeline}
pub fn merge(old: &str, tl: &str, tpl: &str) -> (String, &'static str) {
    let tl = clean_tl(tl);
    if old.trim().is_empty() {
        let tpl = if tpl.trim().is_empty() { TPL } else { tpl };
        if tpl.contains("{timeline}") {
            return (tpl.replacen("{timeline}", &tl, 1), "template");
        }
        return (merge(tpl, &tl, "").0, "template");
    }
    let l: Vec<&str> = old.split('\n').collect();
    let put = |a: usize, b: usize| {
        let mut o: Vec<&str> = l[..a].to_vec();
        o.extend(tl.split('\n'));
        o.extend(&l[b..]);
        o.join("\n")
    };
    let run = |a: usize| a + l[a..].iter().take_while(|x| moc(x).is_some()).count();
    let mut i = 0;
    while i < l.len() {
        let b = run(i);
        // khối tính từ dòng ở giây 0; một dòng giờ khác nằm sát phía trên (ví dụ giờ phát) thì giữ lại
        if let Some(a) = (i..b).find(|k| moc(l[*k]) == Some(0)) {
            if b - a >= 3 {
                return (put(a, b), "replace");
            }
        }
        i = b.max(i + 1);
    }
    if let Some(h) = l.iter().position(|x| is_head(x)) {
        let a = (h + 1..l.len()).find(|k| !l[*k].trim().is_empty()).filter(|k| moc(l[*k]).is_some());
        return match a {
            Some(a) => (put(a, run(a)), "replace"),
            None => (put(h + 1, h + 1), "insert"),
        };
    }
    let gap = if old.ends_with("\n\n") { "" } else if old.ends_with('\n') { "\n" } else { "\n\n" };
    (format!("{old}{gap}Timeline:\n{tl}"), "append")
}

fn check_tl(tl: &str) -> Result<(), String> {
    let m: Vec<Option<i64>> = tl.lines().map(moc).collect();
    if m.is_empty() || m.iter().any(Option::is_none) || m[0] != Some(0) || m.windows(2).any(|w| w[0] >= w[1]) {
        return Err("Timeline chưa đúng: mỗi dòng cần mốc giờ rồi tới chữ, mốc đầu là 00:00, mốc sau lớn hơn mốc trước.".into());
    }
    Ok(())
}
fn check_text(title: &str, desc: &str) -> Result<(), String> {
    let n = title.chars().count();
    if title.trim().is_empty() || n > 100 {
        return Err(format!("Tiêu đề phải từ 1 đến 100 ký tự, bản này có {n}."));
    }
    let n = desc.chars().count();
    if n > 5000 {
        return Err(format!("Mô tả mới dài {n} ký tự, YouTube chỉ nhận 5000. App không tự cắt, hãy rút bớt mô tả trong YouTube Studio hoặc timeline trong PewHauKy."));
    }
    if [title, desc].iter().any(|s| s.contains(['<', '>'])) {
        return Err("YouTube không nhận dấu < hoặc > trong tiêu đề và mô tả.".into());
    }
    Ok(())
}
/// Điều nên biết về timeline, không chặn.
fn tl_warn(tl: &str, dur: Option<i64>) -> Vec<String> {
    let m: Vec<i64> = tl.lines().filter_map(moc).collect();
    let mut w = vec![];
    if let (Some(d), Some(x)) = (dur.filter(|d| *d > 0), m.last()) {
        if *x >= d {
            w.push("Mốc cuối dài hơn video. Timeline này có thể là của video khác.".into());
        }
    }
    if m.len() < 3 {
        w.push("Có ít hơn 3 mốc nên YouTube sẽ không chia chương.".into());
    } else if m.windows(2).any(|p| p[1] - p[0] < 10) || dur.map(|d| d > 0 && d - m[m.len() - 1] < 10 && d > m[m.len() - 1]).unwrap_or(false) {
        w.push("Có chương ngắn hơn 10 giây nên YouTube có thể không chia chương.".into());
    }
    w
}

// ---------- lưu trữ ----------
// props: đề xuất từ PewHauKy. hist: các lần đã thay, kèm toàn bộ snippet cũ để hoàn tác.
static DB: Mutex<Option<Value>> = Mutex::new(None);
static REV: Mutex<u64> = Mutex::new(0);

fn file() -> std::path::PathBuf {
    data_dir().join("youtube-update.json")
}
fn db<R>(write: bool, f: impl FnOnce(&mut Value) -> R) -> Result<R, String> {
    let mut g = DB.lock().unwrap();
    let v = g.get_or_insert_with(|| {
        let raw = std::fs::read(file());
        let v = raw.as_ref().ok().and_then(|d| serde_json::from_slice::<Value>(d).ok()).filter(Value::is_object);
        if v.is_none() && raw.is_ok() {
            // tệp hỏng: để dành bản cũ, vì trong đó có các mô tả dùng để hoàn tác
            let _ = std::fs::rename(file(), data_dir().join(format!("youtube-update-hong-{}.json", now_secs())));
        }
        let mut v = v.unwrap_or_else(|| json!({}));
        for k in ["props", "hist"] {
            if !v[k].is_array() {
                v[k] = json!([]);
            }
        }
        // app tắt giữa lúc đang gửi: chưa biết YouTube đã nhận chưa
        for h in v["hist"].as_array_mut().unwrap() {
            if h["s"] == "sending" {
                h["s"] = json!("unsure");
            }
        }
        v
    });
    if !write {
        return Ok(f(v));
    }
    let back = v.clone();
    let r = f(v);
    for k in ["props", "hist"] {
        let a = v[k].as_array_mut().unwrap();
        while a.len() > KEEP {
            // không bỏ đề xuất còn chờ
            let i = a.iter().position(|x| x["s"] != "new").unwrap_or(0);
            a.remove(i);
        }
    }
    if let Err(e) = write_atomic(&file(), &serde_json::to_vec_pretty(v).unwrap_or_default()) {
        *v = back;
        return Err(format!("Không ghi được tệp lưu bản cũ: {e}"));
    }
    *REV.lock().unwrap() += 1;
    Ok(r)
}
fn find<'a>(v: &'a mut Value, k: &str, key: &str, id: &str) -> Option<&'a mut Value> {
    v[k].as_array_mut().unwrap().iter_mut().find(|x| x[key].as_str() == Some(id))
}

// ---------- đề xuất từ PewHauKy ----------
pub fn propose(r: &str, id: &str, title: &str, tl: &str) -> Result<(), String> {
    if r.is_empty() || r.len() > 64 || !r.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err("Mã gửi không đúng.".into());
    }
    if !ytdl::valid_id(id) {
        return Err("Mã video không đúng.".into());
    }
    let (title, tl) = (title.trim().to_string(), clean_tl(tl));
    check_tl(&tl)?;
    check_text(&title, &tl)?;
    db(true, |v| {
        if find(v, "props", "ref", r).is_some() {
            return; // gửi lại vì lần trước không nhận được trả lời
        }
        for p in v["props"].as_array_mut().unwrap() {
            if p["id"].as_str() == Some(id) && p["s"] == "new" {
                p["s"] = json!("replaced");
            }
        }
        v["props"].as_array_mut().unwrap().push(json!({"ref": r, "id": id, "title": title, "tl": tl, "at": now_secs(), "s": "new"}));
    })?;
    // bản xem trước đang mở của video này không còn đúng nữa
    PREVIEW.lock().unwrap().retain(|_, p| p.id != id);
    Ok(())
}
/// PewHauKy rút lại (withdrawn), hoặc bạn bấm Bỏ trong Tracker (rejected).
pub fn withdraw(r: &str, s: &str) -> bool {
    let id = db(true, |v| {
        find(v, "props", "ref", r).filter(|p| p["s"] == "new").map(|p| {
            p["s"] = json!(s);
            p["doneAt"] = json!(now_secs());
        })
    });
    PREVIEW.lock().unwrap().retain(|_, p| p.r != r);
    matches!(id, Ok(Some(_)))
}
pub fn state_of(refs: Vec<&str>) -> Value {
    db(false, |v| {
        let mut o = json!({});
        for r in refs {
            o[r] = find(v, "props", "ref", r).map(|p| json!({"s": p["s"], "at": p["doneAt"], "id": p["id"]})).unwrap_or(json!({"s": "unknown"}));
        }
        json!({"items": o})
    })
    .unwrap_or_default()
}
/// Cho giao diện Tracker.
pub fn list() -> Value {
    db(false, |v| {
        let props: Vec<Value> = v["props"].as_array().unwrap().iter().filter(|p| p["s"] == "new").cloned().collect();
        let hist: Vec<Value> = v["hist"].as_array().unwrap().iter().rev().take(30).map(|h| {
            json!({"hid": h["hid"], "id": h["id"], "at": h["at"], "s": h["s"], "undo": h["undo"], "title": h["new"]["title"], "oldTitle": h["old"]["title"]})
        }).collect();
        json!({"rev": *REV.lock().unwrap(), "props": props, "hist": hist, "seen": crate::link::seen()})
    })
    .unwrap_or_default()
}

// ---------- xem trước ----------
struct Prev {
    id: String,
    /// đề xuất (ref) hoặc lần thay cần hoàn tác (hid)
    r: String,
    undo: bool,
    old: Value,
    new: Value,
    at: u64,
}
static PREVIEW: Mutex<Option<HashMap<String, Prev>>> = Mutex::new(None);
trait Map {
    fn retain(&mut self, f: impl FnMut(&String, &mut Prev) -> bool);
}
impl Map for Option<HashMap<String, Prev>> {
    fn retain(&mut self, f: impl FnMut(&String, &mut Prev) -> bool) {
        if let Some(m) = self {
            m.retain(f)
        }
    }
}

/// Phần sửa được của snippet. Các khoá chỉ đọc thì bỏ, khoá lạ vẫn giữ để gửi lại nguyên vẹn.
fn writable(s: &Value) -> Value {
    let mut s = s.clone();
    if let Some(m) = s.as_object_mut() {
        for k in ["publishedAt", "channelId", "channelTitle", "thumbnails", "liveBroadcastContent", "localized"] {
            m.remove(k);
        }
    }
    s
}
fn norm(v: &Value) -> String {
    v.as_str().unwrap_or("").replace("\r\n", "\n").trim().to_string()
}
fn same_text(a: &Value, b: &Value) -> bool {
    norm(&a["title"]) == norm(&b["title"]) && norm(&a["description"]) == norm(&b["description"])
}
fn read(id: &str) -> Result<Value, ApiErr> {
    let v = youtube::api_json("GET", &format!("videos?part=snippet,status,contentDetails&id={id}"), None)?;
    if v["items"][0].is_object() { Ok(v["items"][0].clone()) } else { Err(ApiErr::new("videoNotFound", "")) }
}

/// Đọc bản đang có trên YouTube và dựng bản mới. Không sửa gì.
pub fn preview(b: &Value) -> Result<Value, String> {
    let undo = b["hid"].is_string();
    let r = b[if undo { "hid" } else { "ref" }].as_str().unwrap_or("").to_string();
    let src = db(false, |v| find(v, if undo { "hist" } else { "props" }, if undo { "hid" } else { "ref" }, &r).cloned())?.ok_or("Không thấy mục này nữa.")?;
    if src["s"] != if undo { "done" } else { "new" } {
        return Err("Mục này đã xong hoặc đã được thay bằng bản khác.".into());
    }
    youtube::can_write().map_err(|e| e.vi())?;
    let id = src["id"].as_str().unwrap_or("").to_string();
    let (mine, name) = youtube::my_channel().map_err(|e| e.vi())?;
    let v = read(&id).map_err(|e| e.vi())?;
    if v["snippet"]["channelId"].as_str() != Some(mine.as_str()) {
        return Err(format!("Video này không nằm trên kênh đang nối ({name})."));
    }
    let old = writable(&v["snippet"]);
    if old["categoryId"].as_str().unwrap_or("").is_empty() {
        return Err("Video chưa có danh mục, YouTube bắt buộc phải có khi sửa. Hãy chọn danh mục trong YouTube Studio trước.".into());
    }
    let mut new = old.clone();
    let mut warn = vec![];
    let mut how = "undo";
    if undo {
        new["title"] = src["old"]["title"].clone();
        new["description"] = json!(src["old"]["description"].as_str().unwrap_or(""));
        if !same_text(&old, &src["new"]) {
            warn.push("Video đã được sửa thêm sau lần thay này. Hoàn tác sẽ bỏ cả các chỗ sửa đó.".to_string());
        }
    } else {
        let tpl = store::get()["settings"]["ytTpl"].as_str().unwrap_or("").to_string();
        let tl = src["tl"].as_str().unwrap_or("");
        let m = merge(old["description"].as_str().unwrap_or(""), tl, &tpl);
        new["title"] = src["title"].clone();
        new["description"] = json!(m.0);
        how = m.1;
        warn.extend(tl_warn(tl, v["contentDetails"]["duration"].as_str().and_then(youtube::iso_dur)));
    }
    check_text(new["title"].as_str().unwrap_or(""), new["description"].as_str().unwrap_or(""))?;
    let same = same_text(&old, &new);
    if !same && old["defaultAudioLanguage"].as_str().unwrap_or("").is_empty() {
        // thiếu khoá này thì YouTube tự đặt lại thành tiếng Anh (Mỹ)
        new["defaultAudioLanguage"] = json!("vi");
        warn.push("Video chưa ghi ngôn ngữ nói. YouTube sẽ tự ghi là tiếng Anh khi sửa, nên app ghi là tiếng Việt.".into());
    }
    let nonce = random_token();
    let out = json!({
        "nonce": nonce, "id": id, "undo": undo, "how": how, "same": same, "warn": warn, "channel": name,
        "privacy": v["status"]["privacyStatus"], "publishAt": v["status"]["publishAt"],
        "old": {"title": old["title"], "desc": old["description"].as_str().unwrap_or("")},
        "new": {"title": new["title"], "desc": new["description"]},
    });
    let mut g = PREVIEW.lock().unwrap();
    g.retain(|_, p| p.id != id && now_secs() < p.at + 1800);
    g.get_or_insert_with(HashMap::new).insert(nonce, Prev { id, r, undo, old, new, at: now_secs() });
    Ok(out)
}

// ---------- thay thật ----------
static APPLY: Mutex<()> = Mutex::new(());

/// Đọc lại vài lần, vì YouTube có khi trả bản cũ trong vài giây sau khi sửa.
fn verify(id: &str, new: &Value) -> bool {
    for wait in [0u64, 1500, 2500, 4000] {
        std::thread::sleep(std::time::Duration::from_millis(wait));
        if let Ok(v) = read(id) {
            if same_text(&v["snippet"], new) {
                return true;
            }
        }
    }
    false
}
fn finish(hid: &str, s: &str) -> Result<(), String> {
    let mut title = None;
    db(true, |v| {
        let Some(h) = find(v, "hist", "hid", hid) else { return };
        h["s"] = json!(s);
        let (r, undo, id) = (h["ref"].as_str().unwrap_or("").to_string(), h["undo"].as_str().map(String::from), h["id"].as_str().unwrap_or("").to_string());
        if s != "done" {
            return;
        }
        title = Some((id, h["new"]["title"].clone()));
        let mut pr = r;
        if let Some(u) = &undo {
            if let Some(o) = find(v, "hist", "hid", u) {
                o["s"] = json!("undone");
                pr = o["ref"].as_str().unwrap_or("").to_string();
            }
        }
        if let Some(p) = find(v, "props", "ref", &pr) {
            p["s"] = json!(if undo.is_some() { "undone" } else { "done" });
            p["doneAt"] = json!(now_secs());
        }
    })?;
    if let Some((id, t)) = title {
        store::with(|d| {
            if let Some(m) = d["myVideos"].as_array_mut().and_then(|a| a.iter_mut().find(|x| x["id"].as_str() == Some(&id))) {
                m["title"] = t;
            }
        });
        store::flush();
    }
    Ok(())
}

/// Bạn vừa bấm "Thay trên YouTube" (hoặc "Hoàn tác") ở bản xem trước có mã này.
pub fn apply(b: &Value) -> Result<Value, String> {
    let Ok(_g) = APPLY.try_lock() else { return Err("Đang thay một video khác, chờ chút.".into()) };
    let p = PREVIEW.lock().unwrap().as_mut().and_then(|m| m.remove(b["nonce"].as_str().unwrap_or(""))).filter(|p| now_secs() < p.at + 1800);
    let p = p.ok_or("Bản xem trước đã cũ. Hãy mở lại để xem bản mới nhất rồi bấm.")?;
    let open = db(false, |v| find(v, if p.undo { "hist" } else { "props" }, if p.undo { "hid" } else { "ref" }, &p.r).map(|x| x["s"] == if p.undo { "done" } else { "new" }).unwrap_or(false))?;
    if !open {
        return Err("Mục này đã xong hoặc đã được thay bằng bản khác.".into());
    }
    let now = read(&p.id).map_err(|e| e.vi())?;
    if writable(&now["snippet"]) != p.old {
        return Err("Video vừa được sửa ở chỗ khác sau khi bạn mở bản xem trước. Chưa thay gì, hãy xem lại.".into());
    }
    let hid = random_token();
    let same = same_text(&p.old, &p.new);
    // lưu bản cũ trước. Không lưu được thì không sửa.
    db(true, |v| {
        v["hist"].as_array_mut().unwrap().push(json!({
            "hid": hid, "id": p.id, "at": now_secs(), "s": "sending", "ref": if p.undo { "" } else { &p.r },
            "undo": if p.undo { json!(p.r) } else { Value::Null }, "old": p.old, "new": {"title": p.new["title"], "description": p.new["description"]},
        }))
    })?;
    if !same {
        if let Err(e) = youtube::api("PUT", "videos?part=snippet", Some(&json!({"id": p.id, "snippet": p.new}))) {
            log(&format!("update {}: {} {} {}", p.id, e.code, e.reason, e.msg));
            // YouTube trả lời là không nhận thì chắc chắn chưa đổi. Mất mạng giữa chừng hay lỗi 5xx thì phải đọc lại mới biết.
            if e.code != 0 && e.code < 500 {
                finish(&hid, "failed")?;
                return Err(format!("Chưa thay được. {}", e.vi()));
            }
        }
    }
    let ok = same || verify(&p.id, &p.new);
    finish(&hid, if ok { "done" } else { "unsure" })?;
    log(&format!("update {}: {}", p.id, if ok { "done" } else { "unsure" }));
    Ok(json!({"hid": hid, "s": if ok { "done" } else { "unsure" }}))
}
/// Lần thay chưa rõ kết quả: đọc lại YouTube. Không sửa gì.
pub fn check(b: &Value) -> Result<Value, String> {
    let Ok(_g) = APPLY.try_lock() else { return Err("Đang thay một video khác, chờ chút.".into()) };
    let hid = b["hid"].as_str().unwrap_or("");
    let h = db(false, |v| find(v, "hist", "hid", hid).cloned())?.ok_or("Không thấy mục này nữa.")?;
    if h["s"] != "unsure" {
        return Ok(json!({"s": h["s"]}));
    }
    let v = read(h["id"].as_str().unwrap_or("")).map_err(|e| e.vi())?;
    let s = if same_text(&v["snippet"], &h["new"]) { "done" } else if same_text(&v["snippet"], &h["old"]) { "failed" } else { "unsure" };
    finish(hid, s)?;
    Ok(json!({"s": s}))
}

#[cfg(test)]
mod tests {
    use super::*;
    const NEW: &str = "00:00 Mở đầu\n02:43 Có nên mở quán?\n08:17 Góc mới";
    const LONG: &str = "0:00:00 Mở đầu\n0:21:36 Góc học tập\n1:02:43 Có nên mở quán?\n1:27:00 Kết";

    #[test]
    fn thay_khoi_cu() {
        let old = "Dòng đầu  \r\n\nTimeline:\n0:00 Cũ\n1:00 Cũ 2\n1:02:00 Cũ 3\n\nTheo dõi: @kenh 20:00 mỗi tối\n#pewpew\n";
        let (n, h) = merge(old, NEW, "");
        assert_eq!((n.as_str(), h), ("Dòng đầu  \r\n\nTimeline:\n00:00 Mở đầu\n02:43 Có nên mở quán?\n08:17 Góc mới\n\nTheo dõi: @kenh 20:00 mỗi tối\n#pewpew\n", "replace"));
        // không có dòng Timeline vẫn thay đúng khối
        assert_eq!(merge("a\n00:00 x\n00:30 y\n01:00 z", NEW, "").0, format!("a\n{NEW}"));
    }
    #[test]
    fn video_tu_mot_gio() {
        // khối cũ dạng 0:00:00, và timeline mới dạng 0:00:00
        let old = "Mở\n\n0:00:00 A\n0:10:00 B\n1:05:10 C\nCuối";
        assert_eq!(merge(old, LONG, ""), (format!("Mở\n\n{LONG}\nCuối"), "replace"));
        assert_eq!(merge(old, NEW, "").0, format!("Mở\n\n{NEW}\nCuối"));
        assert_eq!((moc("0:00:00 A"), moc("1:05:10 C")), (Some(0), Some(3910)));
    }
    #[test]
    fn chen_va_them() {
        assert_eq!(merge("Giới thiệu\nTimeline:\n\n#tag", NEW, ""), (format!("Giới thiệu\nTimeline:\n{NEW}\n\n#tag"), "insert"));
        assert_eq!(merge("⏱ TIMELINE ⏱", NEW, "").0, format!("⏱ TIMELINE ⏱\n{NEW}"));
        // khối cũ quá ngắn hoặc không bắt đầu từ 0 mà nằm dưới dòng Timeline: thay, không để lẫn hai timeline
        assert_eq!(merge("Timeline:\n00:00 a\n01:00 b\n\nx", NEW, "").0, format!("Timeline:\n{NEW}\n\nx"));
        assert_eq!(merge("Timeline:\n\n00:05 a\n01:00 b\n02:00 c\nx", NEW, "").0, format!("Timeline:\n\n{NEW}\nx"));
        for (o, g) in [("Chỉ có chữ", "\n\n"), ("Chỉ có chữ\n", "\n"), ("Chỉ có chữ\n\n", "")] {
            assert_eq!(merge(o, NEW, ""), (format!("{o}{g}Timeline:\n{NEW}"), "append"));
        }
        // "timeline" nằm giữa câu không phải là dòng Timeline
        assert_eq!(merge("Xem timeline: ở dưới", NEW, "").1, "append");
        // dòng giờ phát nằm sát trên khối cũ được giữ
        assert_eq!(merge("20:00 thứ ba\n00:00 a\n01:00 b\n02:00 c", NEW, "").0, format!("20:00 thứ ba\n{NEW}"));
    }
    #[test]
    fn mo_ta_trong() {
        assert_eq!(merge(" \n", NEW, ""), (format!("Timeline:\n{NEW}"), "template"));
        assert_eq!(merge("", NEW, "Chào\n{timeline}\n#tag").0, format!("Chào\n{NEW}\n#tag"));
        assert_eq!(merge("", NEW, "Mẫu không có chỗ").0, format!("Mẫu không có chỗ\n\nTimeline:\n{NEW}"));
    }
    #[test]
    fn dang_hai_lan() {
        let olds = ["", "Chữ", "Chữ\nTimeline:\n", "Timeline:\n00:00 a\n", "x\n0:00:00 a\n0:01:00 b\n1:00:00 c\ny", "Timeline:\n\n00:10 a\nz"];
        for o in olds {
            for (a, b) in [(NEW, NEW), (NEW, LONG), (LONG, NEW), (LONG, LONG)] {
                let one = merge(o, a, "").0;
                let two = merge(&one, b, "").0;
                assert_eq!(two, one.replace(a, b), "{o:?}");
                assert_eq!(two.lines().filter(|l| moc(l) == Some(0)).count(), 1, "{two:?}");
            }
        }
    }
    #[test]
    fn kiem_tra_chu() {
        assert!(check_tl(NEW).is_ok() && check_tl(LONG).is_ok());
        for t in ["", "Mở đầu", "00:05 a\n01:00 b", "00:00 a\n02:00 b\n01:00 c", "00:00 a\nchữ"] {
            assert!(check_tl(t).is_err(), "{t:?}");
        }
        assert!(check_text(&"ă".repeat(100), "").is_ok() && check_text(&"ă".repeat(101), "").is_err() && check_text(" ", "").is_err());
        assert!(check_text("a", &"ă".repeat(5000)).is_ok() && check_text("a", &"ă".repeat(5001)).is_err() && check_text("a <b", "").is_err() && check_text("a", "x > y").is_err());
        assert_eq!(tl_warn(NEW, Some(1866)).len(), 0);
        assert_eq!(tl_warn(NEW, Some(400)).len(), 1);
        assert_eq!(tl_warn("00:00 a\n00:05 b\n01:00 c", None).len(), 1);
    }
    #[test]
    fn giu_ca_snippet() {
        let s = json!({"title": "a", "description": "b", "tags": ["x"], "categoryId": "24", "defaultLanguage": "vi", "channelId": "UC", "thumbnails": {}, "localized": {"title": "a"}, "publishedAt": "z", "khoaLa": 1});
        assert_eq!(writable(&s), json!({"title": "a", "description": "b", "tags": ["x"], "categoryId": "24", "defaultLanguage": "vi", "khoaLa": 1}));
        assert!(same_text(&json!({"title": "a ", "description": "b\r\nc\n"}), &json!({"title": "a", "description": "b\nc"})));
        assert!(same_text(&json!({"title": "a"}), &json!({"title": "a", "description": ""})));
    }
}
