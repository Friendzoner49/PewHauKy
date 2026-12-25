//! Nối với app PewPew Tracker trên cùng máy: Tracker giữ kết nối YouTube, PewHauKy thì không.
//! Tracker tải phụ đề về cho app này, và nhận tiêu đề, timeline đã duyệt. Gửi sang chỉ là đề xuất:
//! YouTube chỉ đổi khi người dùng xem bản cũ, bản mới rồi bấm nút ở trong Tracker.
//! Talks to PewPew Tracker over 127.0.0.1. It holds the YouTube login; this app never sees it.
use crate::util::{data_dir, log, save_atomic};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub fn gio() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }

// ------------------------------------------------------------ mã video, tiêu đề, tên file
pub fn ma_dung(s: &str) -> bool { s.len() == 11 && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_') }
/// mã video trong một link YouTube (hoặc chính mã đó)
pub fn ma_link(s: &str) -> Option<String> {
    let s = s.trim();
    if ma_dung(s) { return Some(s.into()); }
    let r = s.strip_prefix("https://").or_else(|| s.strip_prefix("http://")).unwrap_or(s);
    let (host, r) = r.split_once('/')?;
    let host = host.to_ascii_lowercase();
    let h = ["www.", "m.", "music."].iter().find_map(|p| host.strip_prefix(p)).unwrap_or(&host);
    let id = match h {
        "youtu.be" => r,
        "studio.youtube.com" => r.strip_prefix("video/")?,
        "youtube.com" => if let Some((_, q)) = r.split_once('?').filter(|x| x.0 == "watch") { q.split('&').find_map(|k| k.strip_prefix("v="))? } else { ["live/", "shorts/", "embed/"].iter().find_map(|p| r.strip_prefix(p))? },
        _ => return None,
    };
    let id: String = id.chars().take_while(|c| !matches!(c, '?' | '&' | '/' | '#')).collect();
    Some(id).filter(|i| ma_dung(i))
}
/// "[Pewpew] Reup Livestream 5/6/2025 - Câu" -> ngày và loại, để bộ máy khỏi phải hỏi
pub fn tach(t: &str) -> (Option<String>, Option<String>) {
    let c: Vec<char> = t.chars().collect();
    let so = |i: usize, max: usize| { let n = c[i..].iter().take_while(|x| x.is_ascii_digit()).count(); if n >= 1 && n <= max { c[i..i + n].iter().collect::<String>().parse::<u32>().ok().map(|v| (v, i + n)) } else { None } };
    for i in 0..c.len() {
        if !c[i].is_ascii_digit() || i > 0 && (c[i - 1].is_ascii_digit() || matches!(c[i - 1], '/' | '.' | '-')) { continue; }
        let Some((d, j)) = so(i, 2) else { continue };
        let Some(s) = c.get(j).copied().filter(|x| matches!(x, '/' | '.' | '-')) else { continue };
        let Some((m, k)) = so(j + 1, 2) else { continue };
        if c.get(k) != Some(&s) { continue; }
        let Some((y, _)) = so(k + 1, 4) else { continue };
        if !(1..=31).contains(&d) || !(1..=12).contains(&m) || !(2010..2100).contains(&y) { continue; }
        let truoc: String = c[..i].iter().collect();
        let loai = truoc.rfind("Reup ").map(|p| truoc[p + 5..].trim().to_string()).filter(|l| !l.is_empty() && l.chars().count() <= 30 && !l.starts_with('-') && l.chars().all(|x| x.is_alphanumeric() || x == ' ' || x == '-'));
        return (Some(format!("{d}/{m}/{y}")), loai);
    }
    (None, None)
}
/// tên file từ tiêu đề video: bộ máy đọc tên này, nên giữ ngày và chữ, chỉ thay ký tự Windows không nhận
fn ten_file(t: &str) -> String {
    let s: String = t.chars().map(|c| match c { '/' | '\\' | ':' | '|' => '.', '<' | '>' | '"' | '?' | '*' => ' ', c if c.is_control() => ' ', c => c }).collect();
    let s: String = s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(110).collect();
    let s = s.trim_matches(|c| c == '.' || c == ' ');
    if s.is_empty() { "phu-de".into() } else { s.into() }
}

// ------------------------------------------------------------ sổ lưu trên máy
/// một lần đẩy tiêu đề và timeline sang Tracker
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub struct Gui {
    pub r: String, pub id: String, pub yid: String, pub td: String, pub tl: String,
    /// gui: chưa gửi được; new: đang chờ bấm trong Tracker; done, undone, rejected, replaced, withdrawn, unknown: như Tracker báo; loi: Tracker không nhận
    pub s: String,
    #[serde(default)] pub loi: String,
    /// đã báo bộ máy là video lên YouTube rồi
    #[serde(default)] pub bao: bool,
    /// người dùng rút lại, hoặc đã sửa tiếp nên bản này cũ
    #[serde(default)] pub rut: bool,
}
impl Gui { pub fn cho(&self) -> bool { self.s == "gui" || self.s == "new" } }
#[derive(Serialize, Deserialize, Clone, Default, Debug)]
pub struct So {
    /// mã trong bộ máy -> mã YouTube, khi bộ máy chưa ghi được
    #[serde(default)] pub yid: HashMap<String, String>,
    /// mã trong bộ máy -> lần đẩy mới nhất
    #[serde(default)] pub gui: HashMap<String, Gui>,
    /// mã YouTube -> phụ đề đã tải và dòng đã làm từ nó
    #[serde(default)] pub phu_de: HashMap<String, PhuDe>,
}
#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
pub struct PhuDe { pub file: String, #[serde(default)] pub ngay: Option<String>, #[serde(default)] pub loai: Option<String>, #[serde(default)] pub dai: Option<i64>, #[serde(default)] pub id: Option<String> }
fn so_file() -> PathBuf { data_dir().join("tracker.json") }
impl So {
    pub fn doc() -> So { std::fs::read_to_string(so_file()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default() }
    pub fn ghi(&self) { if let Err(e) = save_atomic(&so_file(), &serde_json::to_string_pretty(self).unwrap_or_default()) { log(&e); } }
}
/// lưu phụ đề vừa nhận vào thư mục riêng của video đó
fn luu_phu_de(yid: &str, v: &Value) -> Result<PhuDe, String> {
    let t = v["title"].as_str().unwrap_or("");
    let d = data_dir().join("phu-de").join(yid);
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let f = d.join(format!("{}.srt", ten_file(t)));
    save_atomic(&f, v["srt"].as_str().unwrap_or(""))?;
    let (ngay, loai) = tach(t);
    Ok(PhuDe { file: f.to_string_lossy().into_owned(), ngay, loai, dai: v["dur"].as_i64().filter(|d| *d > 0), id: None })
}

// ------------------------------------------------------------ gọi Tracker
#[derive(Clone, PartialEq, Debug, Default)]
pub enum Tt { #[default] ChuaBiet, /** chưa từng có bản Tracker biết nối */ ChuaCo, Tat, /** đang mở nhưng phiên bản nối khác */ KhacBan, Mo { noi: bool, sua: bool } }
#[derive(Clone, Default, Debug)]
struct Dc { port: u16, token: String, pid: u32, exe: String, api: u32 }
fn tracker_dir() -> PathBuf {
    #[cfg(not(windows))]
    if let Some(d) = std::env::var_os("PEW_TRACKER") { return d.into(); }
    std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("PewPewTracker")).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/pewpew-tracker"))
}
fn dia_chi() -> Option<Dc> {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(tracker_dir().join("link.json")).ok()?).ok()?;
    let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
    let token = s("token");
    if token.contains(|c: char| !c.is_ascii_alphanumeric()) { return None; }
    Some(Dc { port: v["port"].as_u64().unwrap_or(0) as u16, token, pid: v["pid"].as_u64().unwrap_or(0) as u32, exe: s("exe"), api: v["api"].as_u64().unwrap_or(0) as u32 })
}
/// Ok(None): không nối được, tức là Tracker đang đóng. Err: Tracker trả lời là không làm được.
fn goi(d: &Dc, lenh: &str, b: &Value, han: u64) -> Result<Option<Value>, String> {
    if d.port == 0 || d.token.is_empty() { return Ok(None); }
    let Ok(mut s) = TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], d.port)), Duration::from_millis(800)) else { return Ok(None) };
    let _ = s.set_read_timeout(Some(Duration::from_secs(han)));
    let _ = s.set_write_timeout(Some(Duration::from_secs(10)));
    let b = b.to_string();
    let q = format!("POST /link/{lenh} HTTP/1.0\r\nHost: 127.0.0.1:{}\r\nX-Link-Token: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{b}", d.port, d.token, b.len());
    let mut r = vec![];
    if s.write_all(q.as_bytes()).is_err() || s.take(64 << 20).read_to_end(&mut r).is_err() { return Ok(None); }
    tra_loi(&r)
}
fn tra_loi(r: &[u8]) -> Result<Option<Value>, String> {
    let Some(i) = r.windows(4).position(|w| w == b"\r\n\r\n") else { return Ok(None) };
    let ma: u16 = String::from_utf8_lossy(&r[..i]).split(' ').nth(1).and_then(|x| x.parse().ok()).unwrap_or(0);
    let v: Value = serde_json::from_slice(&r[i + 4..]).unwrap_or(Value::Null);
    match ma {
        200 if v.is_object() => Ok(Some(v)),
        // cổng cũ nay thuộc về chương trình khác, hoặc mã đã đổi: coi như Tracker đang đóng
        400 if v["error"].is_string() => Err(v["error"].as_str().unwrap_or("").into()),
        _ => Ok(None),
    }
}
/// cho phép cửa sổ Tracker tự hiện lên trước
fn nhuong(_pid: u32) {
    #[cfg(windows)]
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(_pid); }
}
fn mo_exe(d: &Dc) -> Result<(), String> {
    let p = PathBuf::from(&d.exe);
    let ten = p.file_stem().map(|s| s.to_string_lossy().to_lowercase().replace('-', "")).unwrap_or_default();
    if !p.is_absolute() || !p.is_file() || !ten.starts_with("pewpewtracker") { return Err(String::new()); }
    let mut c = std::process::Command::new(&p);
    if let Some(d) = p.parent() { c.current_dir(d); }
    c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    c.spawn().map(|_| ()).map_err(|e| e.to_string())
}

// ------------------------------------------------------------ luồng nền
#[derive(Clone, PartialEq, Debug)]
pub enum Xin { PhuDe { yid: String, ngay: bool }, Gui(Gui), Hoi(Vec<String>), Rut(String), Hien }
#[derive(Clone, PartialEq, Debug)]
pub enum Ra {
    /// phụ đề đã nằm trong file
    PhuDe(String, PhuDe),
    /// chưa có phụ đề, hỏi lại lúc này
    ChuaCo(String, u64),
    PhuDeLoi(String, String, String),
    DaGui(String, Result<(), String>),
    Kq(HashMap<String, String>),
    DaRut(String),
    KhongMo,
}
#[derive(Default)]
struct Trong { viec: VecDeque<Xin>, ra: Vec<Ra>, tt: Tt, thoi: bool, mo_luc: Option<Instant>, dang: Option<Xin> }
struct Chung { m: Mutex<Trong>, cv: Condvar, wake: Box<dyn Fn() + Send + Sync> }
pub struct Noi(Arc<Chung>);
impl Noi {
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Noi {
        let c = Arc::new(Chung { m: Default::default(), cv: Condvar::new(), wake: Box::new(wake) });
        let d = c.clone();
        std::thread::Builder::new().name("tracker".into()).spawn(move || vong(&d)).ok();
        Noi(c)
    }
    pub fn xin(&self, x: Xin) { let mut t = self.0.m.lock().unwrap(); if !t.viec.contains(&x) && t.dang.as_ref() != Some(&x) { t.viec.push_back(x); self.0.cv.notify_all(); } }
    pub fn lay(&self) -> Vec<Ra> { std::mem::take(&mut self.0.m.lock().unwrap().ra) }
    pub fn tt(&self) -> Tt { self.0.m.lock().unwrap().tt.clone() }
    /// Tracker vừa được mở và chưa trả lời
    pub fn dang_mo(&self) -> bool { self.0.m.lock().unwrap().mo_luc.map(|t| t.elapsed() < MO).unwrap_or(false) }
    pub fn dang_lay(&self, yid: &str) -> bool { let t = self.0.m.lock().unwrap(); t.dang.iter().chain(t.viec.iter()).any(|x| matches!(x, Xin::PhuDe { yid: y, .. } if y == yid)) }
    pub fn dong(&self) { self.0.m.lock().unwrap().thoi = true; self.0.cv.notify_all(); }
}
const MO: Duration = Duration::from_secs(40);
fn chao(d: &Dc) -> Tt {
    match goi(d, "hello", &json!({}), 20) {
        Ok(Some(v)) if v["app"] == "PewPewTracker" => if v["api"] == 1 { Tt::Mo { noi: v["connected"] == true, sua: v["canWrite"] == true } } else { Tt::KhacBan },
        _ => Tt::Tat,
    }
}
fn vong(c: &Chung) {
    let mut nghi = Duration::ZERO;
    loop {
        let x = {
            let mut t = c.m.lock().unwrap();
            t.dang = None;
            if t.viec.is_empty() && !t.thoi { t = c.cv.wait_timeout(t, nghi).unwrap().0; }
            if t.thoi { return; }
            let x = t.viec.pop_front();
            t.dang = x.clone();
            x
        };
        let d = dia_chi();
        let tt = match &d { None => Tt::ChuaCo, Some(d) if d.api != 1 => Tt::KhacBan, Some(d) => chao(d) };
        let mo = matches!(tt, Tt::Mo { .. });
        let mut ra = vec![];
        let d = d.unwrap_or_default();
        match x {
            None => {}
            Some(Xin::Hien) if mo => { nhuong(d.pid); let _ = goi(&d, "show", &json!({}), 10); }
            Some(Xin::Hien) => {
                let cho = c.m.lock().unwrap().mo_luc.map(|t| t.elapsed() < MO).unwrap_or(false);
                if !cho { match mo_exe(&d) { Ok(()) => c.m.lock().unwrap().mo_luc = Some(Instant::now()), Err(e) => { if !e.is_empty() { log(&format!("Tracker: {e}")); } ra.push(Ra::KhongMo); } } }
            }
            Some(Xin::PhuDe { yid, ngay }) if mo => ra.push(match goi(&d, "captions", &json!({"id": yid, "now": ngay}), 300) {
                Ok(Some(v)) => match v["state"].as_str() {
                    Some("ok") => match luu_phu_de(&yid, &v) { Ok(p) => Ra::PhuDe(yid, p), Err(e) => Ra::PhuDeLoi(yid, "ghi-file".into(), e) },
                    Some("none") | Some("wait") => Ra::ChuaCo(yid, v["next"].as_u64().unwrap_or(0).max(gio() + 60)),
                    _ => Ra::PhuDeLoi(yid, v["code"].as_str().unwrap_or("").into(), v["msg"].as_str().unwrap_or("").into()),
                },
                Ok(None) => Ra::ChuaCo(yid, gio() + 60),
                Err(e) => Ra::PhuDeLoi(yid, String::new(), e),
            }),
            Some(Xin::PhuDe { yid, .. }) => ra.push(Ra::ChuaCo(yid, gio() + 20)),
            Some(Xin::Gui(g)) if mo => { nhuong(d.pid); match goi(&d, "propose", &json!({"ref": g.r, "id": g.yid, "title": g.td, "timeline": g.tl}), 20) { Ok(Some(_)) => ra.push(Ra::DaGui(g.r, Ok(()))), Err(e) => ra.push(Ra::DaGui(g.r, Err(e))), Ok(None) => {} } }
            Some(Xin::Gui(_)) => {}
            Some(Xin::Hoi(l)) if mo => if let Ok(Some(v)) = goi(&d, "status", &json!({ "refs": l }), 20) { ra.push(Ra::Kq(v["items"].as_object().map(|m| m.iter().map(|(k, x)| (k.clone(), x["s"].as_str().unwrap_or("").into())).collect()).unwrap_or_default())); },
            Some(Xin::Hoi(_)) => {}
            Some(Xin::Rut(r)) if mo => if let Ok(Some(_)) = goi(&d, "withdraw", &json!({"ref": r}), 20) { ra.push(Ra::DaRut(r)); },
            Some(Xin::Rut(_)) => {}
        }
        let mut t = c.m.lock().unwrap();
        if mo { t.mo_luc = None; }
        nghi = Duration::from_secs(if t.mo_luc.is_some() { 1 } else { 4 });
        let doi = t.tt != tt || !ra.is_empty();
        t.tt = tt;
        t.ra.extend(ra);
        drop(t);
        if doi { (c.wake)(); }
    }
}
/// mã riêng cho mỗi lần đẩy
pub fn ma_moi(id: &str) -> String {
    use sha2::{Digest, Sha256};
    let t = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    Sha256::digest(format!("{id} {t} {}", std::process::id()).as_bytes())[..12].iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn link_ra_ma() {
        for s in ["aBcDeFgHi_1", " https://youtu.be/aBcDeFgHi_1?si=x ", "https://www.youtube.com/watch?v=aBcDeFgHi_1&t=5", "https://youtube.com/watch?app=desktop&v=aBcDeFgHi_1", "https://studio.youtube.com/video/aBcDeFgHi_1/edit", "youtube.com/live/aBcDeFgHi_1", "https://m.youtube.com/shorts/aBcDeFgHi_1#a"] { assert_eq!(ma_link(s).as_deref(), Some("aBcDeFgHi_1"), "{s}"); }
        for s in ["", "https://vimeo.com/aBcDeFgHi_1", "https://youtube.com.evil.example/watch?v=aBcDeFgHi_1", "https://youtu.be/ngan", "D:\\phim\\a.srt"] { assert_eq!(ma_link(s), None, "{s}"); }
    }
    #[test]
    fn ngay_trong_tieu_de() {
        let t = |s: &str| { let (a, b) = tach(s); (a.unwrap_or_default(), b.unwrap_or_default()) };
        assert_eq!(t("[Pewpew] Reup Livestream 5/6/2025 - Câu thử"), ("5/6/2025".into(), "Livestream".into()));
        assert_eq!(t("[Pewpew] Reup Talkshow 26/12/2026 - Chia 3/4 phần"), ("26/12/2026".into(), "Talkshow".into()));
        assert_eq!(t("Ban cat 26.12.2026"), ("26/12/2026".into(), "".into()));
        assert_eq!(t("Reup 05-01-2026"), ("5/1/2026".into(), "".into()));
        for s in ["", "Tập 12", "2026-12-26", "31/13/2026", "1/2", "100/1/2026", "v1.2.3"] { assert_eq!(t(s), ("".into(), "".into()), "{s}"); }
    }
    #[test]
    fn ten_file_windows() {
        assert_eq!(ten_file("[Pewpew] Reup Livestream 5/6/2025 - \"Sao?\" <a>:b."), "[Pewpew] Reup Livestream 5.6.2025 - Sao a .b");
        assert_eq!(ten_file(" ?*. "), "phu-de");
        assert!(ten_file(&"ă".repeat(300)).chars().count() == 110);
    }
    #[test]
    fn doc_tra_loi() {
        assert_eq!(tra_loi(b"HTTP/1.0 200 OK\r\nA: b\r\n\r\n{\"a\":1}"), Ok(Some(json!({"a": 1}))));
        assert_eq!(tra_loi("HTTP/1.1 400 Bad Request\r\n\r\n{\"error\":\"Sai\"}".as_bytes()), Err("Sai".into()));
        for r in ["", "HTTP/1.1 403 Forbidden\r\n\r\nforbidden", "HTTP/1.1 200 OK\r\n\r\n<html>", "HTTP/1.1 400 Bad\r\n\r\n{}", "rac"] { assert_eq!(tra_loi(r.as_bytes()), Ok(None), "{r}"); }
    }
    #[test]
    fn so_cu_moi() {
        // sổ thiếu khoá hoặc hỏng thì bắt đầu lại, không làm sập app
        let s: So = serde_json::from_str("{\"yid\":{\"SRT-1\":\"aBcDeFgHi_1\"},\"la\":1}").unwrap();
        assert_eq!((s.yid.len(), s.gui.len()), (1, 0));
        assert!(ma_moi("a") != ma_moi("a") && ma_moi("a").len() == 24);
    }
}
