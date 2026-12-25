//! Kết nối YouTube (tuỳ chọn).
//! Dùng OAuth của chính bạn (Google Cloud, loại "Desktop app", quyền youtube.force-ssl từ bản 0.3.0).
//! App đọc danh sách video trên kênh của bạn, kể cả video riêng tư/hẹn giờ, để tự điền lịch đăng (file này),
//! tải phụ đề của video trên kênh cho PewHauKy (captions.rs), và thay tiêu đề, mô tả của một video khi bạn
//! xem bản cũ, bản mới rồi bấm nút (publish.rs). App KHÔNG tải video lên, KHÔNG xoá, KHÔNG đổi chế độ riêng tư.
//! Kết nối cũ chỉ có quyền đọc vẫn dùng được cho lịch đăng; hai việc sau cần nối lại một lần.
//! Gọi mạng bằng curl có sẵn trong Windows 10/11 (thông số đưa qua stdin, không lộ trên dòng lệnh).

use crate::util::{data_dir, log, now_secs, random_token};
use crate::{store, ui};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::Write;
use std::process::Stdio;
use std::sync::Mutex;

const SCOPE: &str = "https://www.googleapis.com/auth/youtube.force-ssl";
const MAX_PAGES: usize = 6; // 300 video mới nhất trên kênh

struct Pending {
    state: String,
    verifier: String,
    redirect: String,
    at: u64,
}
static PENDING: Mutex<Option<Pending>> = Mutex::new(None);
static SYNCING: Mutex<bool> = Mutex::new(false);

fn file() -> std::path::PathBuf {
    data_dir().join("youtube.json")
}
/// youtube.json: mã đăng nhập (refresh, clientSecret) được Windows mã hoá theo tài khoản Windows của bạn (DPAPI),
/// chỉ mở được trên máy này. File cũ chưa mã hoá vẫn đọc được và được mã hoá ở lần lưu sau.
const SECRETS: [&str; 2] = ["refresh", "clientSecret"];
static FILE: Mutex<()> = Mutex::new(());

fn load() -> Value {
    let mut v: Value = std::fs::read(file()).ok().and_then(|d| serde_json::from_slice(&d).ok()).filter(Value::is_object).unwrap_or_else(|| json!({}));
    for k in SECRETS {
        let e = format!("{k}Enc");
        if let Some(x) = v[&e].as_str().and_then(crate::util::unprotect) {
            v[k] = json!(x);
        }
        v.as_object_mut().map(|m| m.remove(&e));
    }
    v
}
fn save(v: &Value) {
    let mut v = v.clone();
    for k in SECRETS {
        if let Some(x) = v[k].as_str().filter(|s| !s.is_empty()).and_then(crate::util::protect) {
            v[format!("{k}Enc")] = json!(x);
            v.as_object_mut().map(|m| m.remove(k));
        }
    }
    if let Err(e) = crate::util::write_atomic(&file(), &serde_json::to_vec_pretty(&v).unwrap_or_default()) {
        log(&format!("youtube save: {e}"));
    }
}
/// Đọc, sửa rồi ghi trong một lần khoá, để lần đọc lịch chạy ngầm không ghi đè kết nối vừa đổi.
fn change<R>(f: impl FnOnce(&mut Value) -> R) -> R {
    let _g = FILE.lock().unwrap();
    let mut v = load();
    let r = f(&mut v);
    save(&v);
    r
}

// Địa chỉ Google (chỉ để thử nghiệm mới đổi được bằng biến môi trường)
fn base(kind: &str) -> String {
    if let Some(b) = std::env::var("PPT_GOOGLE_TEST_BASE").ok().filter(|b| b.starts_with("http://127.0.0.1:")) {
        return format!("{b}/{kind}");
    }
    match kind {
        "auth" => "https://accounts.google.com/o/oauth2/v2/auth".into(),
        "token" => "https://oauth2.googleapis.com/token".into(),
        "revoke" => "https://oauth2.googleapis.com/revoke".into(),
        _ => "https://www.googleapis.com/youtube/v3".into(),
    }
}

/// Trạng thái để hiện trên giao diện (không có mã bí mật).
pub fn status() -> Value {
    let v = load();
    json!({
        "configured": v["clientId"].as_str().map(|s| !s.is_empty()).unwrap_or(false),
        "clientId": v["clientId"].as_str().map(|s| s.chars().take(12).collect::<String>() + "…"),
        "connected": v["refresh"].as_str().map(|s| !s.is_empty()).unwrap_or(false),
        // quyền tải phụ đề và thay tiêu đề, mô tả (kết nối trước bản 0.3.0 chỉ có quyền đọc)
        "canWrite": has_write(&v),
        "channel": v["channel"], "lastSync": v["lastSync"], "lastErr": v["lastErr"], "count": v["count"],
        "scheduled": v["scheduled"], "dates": v["dates"], "syncing": *SYNCING.lock().unwrap(),
        // hết hạn (dự án Google ở chế độ Testing chỉ giữ quyền 7 ngày): app tự hiện bảng xác nhận lại
        "expired": v["expired"].as_bool().unwrap_or(false) && v["clientId"].as_str().map(|s| !s.is_empty()).unwrap_or(false),
    })
}

fn has_write(v: &Value) -> bool {
    v["refresh"].as_str().map(|s| !s.is_empty()).unwrap_or(false) && v["scope"].as_str().map(|s| s.split(' ').any(|x| x == SCOPE)).unwrap_or(false)
}

fn valid_client_id(s: &str) -> bool {
    s.ends_with(".apps.googleusercontent.com") && s.len() < 200 && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
}
fn valid_secret(s: &str) -> bool {
    !s.is_empty() && s.len() < 200 && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c))
}

/// Lưu Client ID và Client secret (gõ tay, hoặc từ file client_secret_….json tải về từ Google Cloud).
pub fn set_client(b: &Value) -> Result<Value, String> {
    let (id, secret) = if b["file"].as_bool().unwrap_or(false) {
        let p = ui::pick("client")?;
        if p.is_empty() {
            return Ok(json!({"cancelled": true}));
        }
        let d = std::fs::read(&p).map_err(|e| format!("Không đọc được tệp: {e}"))?;
        let f: Value = serde_json::from_slice(d.strip_prefix(b"\xEF\xBB\xBF".as_slice()).unwrap_or(&d)).map_err(|_| "Tệp không phải JSON hợp lệ.".to_string())?;
        let c = if f["installed"].is_object() { &f["installed"] } else { &f["web"] };
        (c["client_id"].as_str().unwrap_or("").to_string(), c["client_secret"].as_str().unwrap_or("").to_string())
    } else {
        (b["clientId"].as_str().unwrap_or("").trim().to_string(), b["clientSecret"].as_str().unwrap_or("").trim().to_string())
    };
    if !valid_client_id(&id) {
        return Err("Client ID phải có dạng ….apps.googleusercontent.com".into());
    }
    if !valid_secret(&secret) {
        return Err("Thiếu Client secret (dạng GOCSPX-…).".into());
    }
    change(|v| {
        if v["clientId"].as_str() != Some(&id) {
            *v = json!({}); // đổi client thì phải kết nối lại
        }
        v["clientId"] = json!(id);
        v["clientSecret"] = json!(secret);
    });
    forget_token();
    Ok(status())
}

fn b64url(d: &[u8]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut s = String::new();
    for ch in d.chunks(3) {
        let n = (ch[0] as u32) << 16 | (*ch.get(1).unwrap_or(&0) as u32) << 8 | *ch.get(2).unwrap_or(&0) as u32;
        for i in 0..=ch.len() {
            s.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    s
}

pub fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}
fn dec(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(x) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(x);
                i += 3;
                continue;
            }
        }
        out.push(if b[i] == b'+' { b' ' } else { b[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

/// Bắt đầu kết nối: mở trang đăng nhập Google trong trình duyệt của bạn.
pub fn connect(port: u16) -> Result<Value, String> {
    let v = load();
    let id = v["clientId"].as_str().filter(|s| !s.is_empty()).ok_or("Chưa nhập Client ID và Client secret.")?;
    let state = random_token();
    let verifier = random_token() + &random_token();
    let challenge = b64url(&Sha256::digest(verifier.as_bytes()));
    let redirect = format!("http://127.0.0.1:{port}/oauth");
    let url = format!(
        "{}?client_id={}&redirect_uri={}&response_type=code&scope={}&state={}&code_challenge={}&code_challenge_method=S256&access_type=offline&prompt=consent",
        base("auth"), enc(id), enc(&redirect), enc(SCOPE), state, challenge
    );
    *PENDING.lock().unwrap() = Some(Pending { state, verifier, redirect, at: now_secs() });
    ui::open_url(&url);
    Ok(json!({"ok": true, "url": url}))
}

/// Google chuyển về đây sau khi bạn đồng ý. Trả về trang HTML ngắn.
pub fn callback(query: &str) -> String {
    let q = |k: &str| query.split('&').find_map(|kv| kv.split_once('=').filter(|(a, _)| *a == k).map(|(_, b)| dec(b)));
    let page = |ok: bool, msg: &str| {
        format!(
            "<!doctype html><meta charset=utf-8><title>PewPew Tracker</title><body style=\"font-family:Segoe UI,sans-serif;background:#111;color:#eee;padding:40px\"><h2 style=\"color:{}\">{}</h2><p>Bạn có thể đóng tab này và quay lại PewPew Tracker.</p></body>",
            if ok { "#5ad18a" } else { "#ff7a7a" },
            msg.replace('<', "&lt;")
        )
    };
    let pend = PENDING.lock().unwrap().take();
    let Some(p) = pend.filter(|p| now_secs() - p.at < 900) else {
        return page(false, "Phiên kết nối đã hết hạn. Bấm Kết nối YouTube trong app để thử lại.");
    };
    if q("state").as_deref() != Some(p.state.as_str()) {
        return page(false, "Yêu cầu không khớp. Bấm Kết nối YouTube trong app để thử lại.");
    }
    if let Some(e) = q("error") {
        return page(false, if e == "access_denied" { "Bạn đã không cho phép. App chưa kết nối YouTube." } else { "Google báo lỗi khi kết nối." });
    }
    let Some(code) = q("code") else { return page(false, "Không nhận được mã từ Google.") };
    let v = load();
    let form = format!(
        "grant_type=authorization_code&code={}&client_id={}&client_secret={}&redirect_uri={}&code_verifier={}",
        enc(&code),
        enc(v["clientId"].as_str().unwrap_or("")),
        enc(v["clientSecret"].as_str().unwrap_or("")),
        enc(&p.redirect),
        p.verifier
    );
    match http("POST", &base("token"), Some(&form), None) {
        Ok(t) if t["refresh_token"].is_string() => {
            change(|v| {
                v["refresh"] = t["refresh_token"].clone();
                v["scope"] = t["scope"].clone();
                v["channelId"] = Value::Null;
                v["lastErr"] = Value::Null;
                v["expired"] = Value::Null;
            });
            forget_token();
            std::thread::spawn(|| {
                let _ = sync();
            });
            page(true, if status()["canWrite"] == true { "Đã kết nối YouTube." } else { "Đã kết nối YouTube, nhưng Google chỉ cho quyền đọc. Muốn lấy phụ đề và thay tiêu đề, hãy nối lại và cho phép đủ." })
        }
        Ok(_) => page(false, "Google không trả mã dùng lâu dài. Thử kết nối lại."),
        Err(e) => page(false, &format!("Không đổi được mã: {e}")),
    }
}

pub fn disconnect() -> Result<Value, String> {
    if let Some(r) = load()["refresh"].as_str().filter(|s| !s.is_empty()) {
        let _ = http("POST", &base("revoke"), Some(&format!("token={}", enc(r))), None);
    }
    change(|v| {
        for k in ["refresh", "scope", "channel", "channelId", "lastSync", "lastErr", "count", "scheduled", "expired"] {
            v[k] = Value::Null;
        }
    });
    forget_token();
    Ok(status())
}

pub enum Body<'a> {
    None,
    Form(&'a str),
    Json(&'a Value),
}

/// Gọi HTTPS bằng curl. Mọi thông số đi qua stdin (cấu hình curl), không nằm trên dòng lệnh.
/// Trả về mã HTTP và nội dung. Err là không nhận được trả lời (mất mạng, quá giờ).
fn http_raw(method: &str, url: &str, body: Body, bearer: Option<&str>, max_time: u32) -> Result<(u16, String), String> {
    let q = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let mut cfg = format!("url = \"{}\"\nrequest = \"{}\"\nsilent\nshow-error\nmax-time = {max_time}\nwrite-out = \"\\n%{{http_code}}\"\n", q(url), method);
    if let Some(t) = bearer {
        cfg += &format!("header = \"Authorization: Bearer {}\"\n", q(t));
    }
    match body {
        Body::None => {}
        Body::Form(f) => cfg += &format!("data-raw = \"{}\"\nheader = \"Content-Type: application/x-www-form-urlencoded\"\n", q(f)),
        Body::Json(j) => cfg += &format!("data-raw = \"{}\"\nheader = \"Content-Type: application/json\"\nheader = \"Expect:\"\n", q(&ascii_json(j))),
    }
    let curl = if cfg!(windows) {
        let sys = std::env::var_os("SystemRoot").map(|r| std::path::PathBuf::from(r).join("System32").join("curl.exe"));
        sys.filter(|p| p.is_file()).unwrap_or_else(|| "curl.exe".into())
    } else {
        "curl".into()
    };
    let mut child = crate::util::command(&curl)
        .args(["-q", "-K", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| "Không chạy được curl (cần Windows 10 bản 1803 trở lên).".to_string())?;
    child.stdin.take().unwrap().write_all(cfg.as_bytes()).map_err(|e| e.to_string())?;
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let (body, code) = text.rsplit_once('\n').unwrap_or(("", text.as_str()));
    let code: u16 = code.trim().parse().unwrap_or(0);
    if code == 0 || !out.status.success() {
        let e = String::from_utf8_lossy(&out.stderr);
        return Err(format!("Không kết nối được tới Google ({})", e.trim().chars().take(120).collect::<String>()));
    }
    Ok((code, body.to_string()))
}

/// JSON chỉ gồm ký tự ASCII, để chữ có dấu không phụ thuộc bảng mã của curl trên Windows.
fn ascii_json(v: &Value) -> String {
    let mut o = String::new();
    for c in v.to_string().chars() {
        if c.is_ascii() {
            o.push(c);
        } else {
            for u in c.encode_utf16(&mut [0; 2]) {
                o += &format!("\\u{u:04x}");
            }
        }
    }
    o
}

fn http(method: &str, url: &str, form: Option<&str>, bearer: Option<&str>) -> Result<Value, String> {
    let (code, body) = http_raw(method, url, form.map(Body::Form).unwrap_or(Body::None), bearer, 40)?;
    let v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
    if code >= 400 {
        let msg = v["error"]["message"].as_str().or(v["error_description"].as_str()).or(v["error"].as_str()).unwrap_or("lỗi");
        return Err(format!("{code}: {}", msg.chars().take(160).collect::<String>()));
    }
    Ok(v)
}

/// Lỗi khi gọi YouTube: `code` 0 là không nhận được trả lời, `reason` là mã lỗi của YouTube.
#[derive(Debug, Clone)]
pub struct ApiErr {
    pub code: u16,
    pub reason: String,
    pub msg: String,
}
impl ApiErr {
    pub fn new(reason: &str, msg: &str) -> ApiErr {
        ApiErr { code: 0, reason: reason.into(), msg: msg.into() }
    }
    /// Câu cho người dùng.
    pub fn vi(&self) -> String {
        match self.reason.as_str() {
            "quotaExceeded" | "dailyLimitExceeded" => "Đã hết hạn mức YouTube miễn phí của hôm nay. Google đặt lại lúc nửa đêm giờ bờ Tây nước Mỹ.".into(),
            "rateLimitExceeded" | "userRateLimitExceeded" => "YouTube đang giới hạn tốc độ, thử lại sau vài phút.".into(),
            "insufficientPermissions" | "ACCESS_TOKEN_SCOPE_INSUFFICIENT" => NEED_WRITE.into(),
            "videoNotFound" => "YouTube không thấy video này.".into(),
            "forbidden" => "YouTube không cho tài khoản đang nối làm việc này với video.".into(),
            "invalidTitle" => "YouTube không nhận tiêu đề này.".into(),
            "invalidDescription" => "YouTube không nhận mô tả này.".into(),
            _ if self.code == 0 => self.msg.clone(),
            _ => format!("YouTube báo lỗi {}: {}", self.code, self.msg),
        }
    }
}
pub const NEED_WRITE: &str = "Kết nối YouTube hiện chỉ có quyền đọc. Hãy nối lại YouTube trong Cài đặt của Tracker một lần.";

/// Gọi YouTube Data API bằng quyền đã nối. `path` là phần sau /youtube/v3/.
pub fn api(method: &str, path: &str, body: Option<&Value>) -> Result<String, ApiErr> {
    let net = |m: String| ApiErr { code: 0, reason: String::new(), msg: m };
    let mut again = true;
    loop {
        let tok = token().map_err(net)?;
        let (code, text) = http_raw(method, &format!("{}/{path}", base("api")), body.map(Body::Json).unwrap_or(Body::None), Some(&tok), 90).map_err(net)?;
        if code < 400 {
            return Ok(text);
        }
        if code == 401 && again {
            again = false;
            forget_token();
            continue;
        }
        let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
        let e = &v["error"];
        let mut reason = e["errors"][0]["reason"].as_str().or(e["details"][0]["reason"].as_str()).unwrap_or("").to_string();
        if e["details"].as_array().map(|a| a.iter().any(|d| d["reason"] == "ACCESS_TOKEN_SCOPE_INSUFFICIENT")).unwrap_or(false) {
            reason = "insufficientPermissions".into();
        }
        return Err(ApiErr { code, reason, msg: e["message"].as_str().unwrap_or("không rõ").chars().take(200).collect() });
    }
}
pub fn api_json(method: &str, path: &str, body: Option<&Value>) -> Result<Value, ApiErr> {
    api(method, path, body).and_then(|t| serde_json::from_str(&t).map_err(|_| ApiErr::new("", "YouTube trả lời không đọc được, thử lại sau.")))
}
/// Mã và tên kênh đang nối, hỏi YouTube chứ không lấy bản đã lưu.
pub fn my_channel() -> Result<(String, String), ApiErr> {
    let c = api_json("GET", "channels?part=id,snippet&mine=true", None)?;
    let c = &c["items"][0];
    match c["id"].as_str() {
        Some(id) => Ok((id.into(), c["snippet"]["title"].as_str().unwrap_or("").into())),
        None => Err(ApiErr::new("", "Tài khoản này không có kênh YouTube.")),
    }
}
pub fn can_write() -> Result<(), ApiErr> {
    let v = load();
    if v["refresh"].as_str().map(|s| s.is_empty()).unwrap_or(true) {
        return Err(ApiErr::new("notConnected", "Tracker chưa nối YouTube. Hãy nối trong Cài đặt của Tracker."));
    }
    if !has_write(&v) {
        return Err(ApiErr::new("readOnly", NEED_WRITE));
    }
    Ok(())
}

// mã truy cập dùng được khoảng một giờ, giữ trong bộ nhớ cho đỡ phải xin lại ở mỗi lệnh
static TOKEN: Mutex<Option<(String, String, u64)>> = Mutex::new(None);
fn forget_token() {
    *TOKEN.lock().unwrap() = None;
}
fn token() -> Result<String, String> {
    let mut v = load();
    let r = v["refresh"].as_str().unwrap_or("").to_string();
    if let Some((rr, t, until)) = TOKEN.lock().unwrap().as_ref() {
        if *rr == r && !r.is_empty() && now_secs() < *until {
            return Ok(t.clone());
        }
    }
    let t = access_token(&mut v);
    keep_login(&r, &v);
    t
}
/// Lưu lại quyền vừa đọc được hoặc việc hết hạn, chỉ khi kết nối chưa bị đổi trong lúc đó.
fn keep_login(refresh: &str, new: &Value) {
    change(|v| {
        if v["refresh"].as_str().unwrap_or("") == refresh {
            for k in ["refresh", "scope", "expired"] {
                v[k] = new[k].clone();
            }
        }
    });
}

// ---- ngày giờ ----
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}
/// "2026-12-15T12:00:00Z" (hoặc có +07:00) → giây.
pub fn parse_time(s: &str) -> Option<i64> {
    let n = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
    let days = days_from_civil(n(0, 4)?, n(5, 7)?, n(8, 10)?);
    let mut t = days * 86400 + n(11, 13)? * 3600 + n(14, 16)? * 60 + n(17, 19)?;
    let rest = s.get(19..)?.trim_start_matches(|c: char| c == '.' || c.is_ascii_digit());
    if let Some(sign) = rest.chars().next().filter(|c| *c == '+' || *c == '-') {
        let off = rest[1..3].parse::<i64>().ok()? * 3600 + rest.get(4..6).and_then(|x| x.parse::<i64>().ok()).unwrap_or(0) * 60;
        t -= if sign == '+' { off } else { -off };
    }
    Some(t)
}
/// Ngày theo giờ Việt Nam.
pub fn vn_date(t: i64) -> String {
    let (y, m, d) = civil_from_days((t + 7 * 3600).div_euclid(86400));
    format!("{y:04}-{m:02}-{d:02}")
}

fn access_token(v: &mut Value) -> Result<String, String> {
    let r = v["refresh"].as_str().filter(|s| !s.is_empty()).ok_or("Chưa kết nối YouTube.")?.to_string();
    let form = format!(
        "grant_type=refresh_token&refresh_token={}&client_id={}&client_secret={}",
        enc(&r),
        enc(v["clientId"].as_str().unwrap_or("")),
        enc(v["clientSecret"].as_str().unwrap_or(""))
    );
    match http("POST", &base("token"), Some(&form), None) {
        Ok(t) => {
            if t["scope"].is_string() {
                v["scope"] = t["scope"].clone();
            }
            let a = t["access_token"].as_str().map(String::from).ok_or("Google không trả mã truy cập.")?;
            let life = t["expires_in"].as_u64().unwrap_or(3600).saturating_sub(300);
            *TOKEN.lock().unwrap() = Some((r, a.clone(), now_secs() + life));
            Ok(a)
        }
        Err(e) if e.contains("invalid_grant") || e.contains("expired") || e.contains("revoked") => {
            v["refresh"] = Value::Null;
            v["expired"] = json!(true);
            Err("Kết nối YouTube đã hết hạn hoặc bị thu hồi. Bấm Kết nối lại trong Tracker để xác nhận.".into())
        }
        Err(e) => Err(e),
    }
}

/// Đọc video trên kênh của bạn (kể cả riêng tư, hẹn giờ) và cập nhật lịch. Chỉ đọc.
pub fn sync() -> Result<Value, String> {
    {
        let mut s = SYNCING.lock().unwrap();
        if *s {
            return Err("Đang đọc YouTube, chờ chút.".into());
        }
        *s = true;
    }
    sync_locked()
}

/// Như sync(), nhưng nếu đang có một lần đọc khác (ví dụ lần đọc lúc mở app) thì chờ lần đó xong và trả kết quả
/// của nó, thay vì báo "đang đọc" là lỗi. Chờ tối đa 4 phút.
pub fn sync_or_wait() -> Result<Value, String> {
    match sync() {
        Err(e) if *SYNCING.lock().unwrap() => {
            for _ in 0..240 {
                std::thread::sleep(std::time::Duration::from_secs(1));
                if !*SYNCING.lock().unwrap() {
                    let st = status();
                    return match st["lastErr"].as_str() {
                        Some(err) => Err(err.to_string()),
                        None => Ok(st),
                    };
                }
            }
            Err(e)
        }
        r => r,
    }
}

/// Phần chạy khi đã giữ cờ SYNCING (cờ được bật trước, để giao diện không lỡ trạng thái "đang đọc").
fn sync_locked() -> Result<Value, String> {
    let mut v = load();
    let refresh = v["refresh"].as_str().unwrap_or("").to_string();
    let r = sync_inner(&mut v);
    match &r {
        Ok(_) => v["lastErr"] = Value::Null,
        Err(e) => {
            v["lastErr"] = json!(e);
            log(&format!("youtube sync: {e}"));
        }
    }
    // chỉ ghi phần của lần đọc này, và chỉ khi kết nối chưa bị đổi trong lúc đọc
    change(|cur| {
        if cur["refresh"].as_str().unwrap_or("") == refresh {
            for k in ["refresh", "scope", "expired", "channel", "channelId", "lastSync", "lastErr", "count", "scheduled", "dates"] {
                cur[k] = v[k].clone();
            }
        }
    });
    *SYNCING.lock().unwrap() = false;
    r.map(|_| status())
}

fn sync_inner(v: &mut Value) -> Result<(), String> {
    let tok = access_token(v)?;
    let api = base("api");
    let ch = http("GET", &format!("{api}/channels?part=snippet,contentDetails&mine=true"), None, Some(&tok))?;
    let c = &ch["items"][0];
    let uploads = c["contentDetails"]["relatedPlaylists"]["uploads"].as_str().ok_or("Tài khoản này không có kênh YouTube.")?.to_string();
    v["channel"] = json!(c["snippet"]["title"].as_str().unwrap_or(""));
    v["channelId"] = c["id"].clone();
    // id video, mới nhất trước
    let mut ids: Vec<String> = Vec::new();
    let mut page = String::new();
    for _ in 0..MAX_PAGES {
        let u = format!("{api}/playlistItems?part=contentDetails&maxResults=50&playlistId={}{}", enc(&uploads), if page.is_empty() { String::new() } else { format!("&pageToken={}", enc(&page)) });
        let p = http("GET", &u, None, Some(&tok))?;
        for it in p["items"].as_array().into_iter().flatten() {
            if let Some(id) = it["contentDetails"]["videoId"].as_str().filter(|i| crate::ytdl::valid_id(i)) {
                ids.push(id.to_string());
            }
        }
        match p["nextPageToken"].as_str() {
            Some(n) => page = n.to_string(),
            None => break,
        }
    }
    // chi tiết: tiêu đề, trạng thái, ngày đăng hoặc ngày hẹn
    let mut vids: Vec<Value> = Vec::new();
    for chunk in ids.chunks(50) {
        let p = http("GET", &format!("{api}/videos?part=snippet,status,contentDetails&maxResults=50&id={}", chunk.join(",")), None, Some(&tok))?;
        for it in p["items"].as_array().into_iter().flatten() {
            let id = it["id"].as_str().unwrap_or("");
            let privacy = it["status"]["privacyStatus"].as_str().unwrap_or("");
            let publish_at = it["status"]["publishAt"].as_str().and_then(parse_time);
            let published = it["snippet"]["publishedAt"].as_str().and_then(parse_time);
            let mut o = json!({"id": id, "title": it["snippet"]["title"].as_str().unwrap_or("").chars().take(300).collect::<String>(), "yt": privacy});
            // 0.2.34: thời lượng clip, để quy tắc "dài bằng buổi live, lệch tối đa 2 giây" dùng được
            if let Some(d) = it["contentDetails"]["duration"].as_str().and_then(iso_dur).filter(|d| *d > 0) {
                o["dur"] = json!(d);
            }
            if let (Some(t), true) = (publish_at, privacy == "private") {
                o["pub"] = json!(vn_date(t)); // đã hẹn giờ
                o["pubTs"] = json!(t);
            } else if privacy == "public" || privacy == "unlisted" {
                if let Some(t) = published {
                    o["ts"] = json!(t);
                }
            }
            vids.push(o);
        }
    }
    let n = vids.len();
    let sched = vids.iter().filter(|o| o["pub"].is_string()).count();
    store::with(|d| {
        if !d["myVideos"].is_array() {
            d["myVideos"] = json!([]);
        }
        let mut drop_marks = Vec::new();
        let arr = d["myVideos"].as_array_mut().unwrap();
        for o in vids {
            let id = o["id"].as_str().unwrap_or("").to_string();
            drop_marks.push(format!("pub:{id}"));
            if let Some(cur) = arr.iter_mut().find(|x| x["id"].as_str() == Some(&id)) {
                for k in ["title", "yt", "pub", "pubTs", "ts", "dur"] {
                    if o[k].is_null() {
                        if k != "title" && k != "dur" {
                            cur.as_object_mut().map(|m| m.remove(k));
                        }
                    } else {
                        cur[k] = o[k].clone();
                    }
                }
                cur.as_object_mut().map(|m| m.remove("kept"));
            } else {
                arr.push(o);
            }
        }
        // ngày trên YouTube là đúng nhất: bỏ ngày dời ghi tay của các video này
        if let Some(m) = d["marks"].as_object_mut() {
            for k in drop_marks {
                m.remove(&k);
            }
        }
        d["ytSync"] = json!(now_secs());
    });
    store::flush();
    // 0.2.32: ngày giờ phát thật của các stream chỉ có ngày ước tính. Lỗi ở bước này không làm hỏng lần đọc lịch.
    match fill_dates(&tok) {
        Ok(n) => v["dates"] = json!(n),
        Err(e) => log(&format!("youtube dates: {e}")),
    }
    v["lastSync"] = json!(now_secs());
    v["count"] = json!(n);
    v["scheduled"] = json!(sched);
    Ok(())
}

/// "PT2H42M15S" → giây.
pub fn iso_dur(s: &str) -> Option<i64> {
    let s = s.strip_prefix('P')?;
    let (days, time) = s.split_once('T').unwrap_or((s, ""));
    let mut total = 0i64;
    let mut num = String::new();
    for (part, is_time) in [(days, false), (time, true)] {
        for c in part.chars() {
            if c.is_ascii_digit() {
                num.push(c);
                continue;
            }
            let n: i64 = num.parse().ok()?;
            num.clear();
            total += n * match (c, is_time) {
                ('D', false) => 86400,
                ('W', false) => 7 * 86400,
                ('H', true) => 3600,
                ('M', true) => 60,
                ('S', true) => 1,
                _ => return None,
            };
        }
    }
    Some(total)
}

/// Lấy giờ phát thật cho các stream chưa có ngày chính xác bằng YouTube Data API (videos.list, mỗi lần 50 video,
/// tốn 1 đơn vị hạn mức). Cách này đọc được cả video giới hạn độ tuổi mà yt-dlp không đọc được khi chưa đăng nhập,
/// ví dụ các buổi live trên kênh PewPew Game (kênh để chế độ 18+). Chỉ đọc. Trả về số stream đã có ngày.
fn fill_dates(tok: &str) -> Result<usize, String> {
    const MISS_AGAIN: u64 = 7 * 86400;
    let now = now_secs();
    let ids: Vec<String> = {
        let d = store::get();
        let mut ids: Vec<String> = d["streams"]
            .as_object()
            .map(|m| {
                m.iter()
                    .filter(|(id, s)| {
                        crate::ytdl::valid_id(id)
                            && s["rts"].is_null()
                            && s["ts"].is_null()
                            && !s["ud"].as_str().map(|u| u.len() == 8).unwrap_or(false)
                            && s["apiMiss"].as_u64().map(|t| now.saturating_sub(t) > MISS_AGAIN).unwrap_or(true)
                    })
                    .map(|(id, _)| id.clone())
                    .collect()
            })
            .unwrap_or_default();
        ids.sort();
        ids.truncate(1000);
        ids
    };
    if ids.is_empty() {
        return Ok(0);
    }
    let api = base("api");
    let mut got: Vec<Value> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    for chunk in ids.chunks(50) {
        let p = http("GET", &format!("{api}/videos?part=snippet,contentDetails,liveStreamingDetails,status&maxResults=50&id={}", chunk.join(",")), None, Some(tok))?;
        for it in p["items"].as_array().into_iter().flatten() {
            let id = it["id"].as_str().unwrap_or("").to_string();
            if !crate::ytdl::valid_id(&id) {
                continue;
            }
            seen.insert(id.clone());
            let live = &it["liveStreamingDetails"];
            let start = live["actualStartTime"].as_str().and_then(parse_time);
            let published = it["snippet"]["publishedAt"].as_str().and_then(parse_time);
            // buổi live chưa diễn ra (chỉ có giờ hẹn) thì chưa có ngày phát
            let upcoming = start.is_none() && live["scheduledStartTime"].is_string();
            got.push(json!({
                "id": id, "rts": if upcoming { None } else { start }, "ts": if upcoming || start.is_some() { None } else { published },
                "dur": it["contentDetails"]["duration"].as_str().and_then(iso_dur),
                "title": it["snippet"]["title"].as_str().unwrap_or("").chars().take(300).collect::<String>(),
            }));
        }
    }
    let mut n = 0usize;
    store::with(|d| {
        for g in &got {
            let id = g["id"].as_str().unwrap_or("");
            let s = &mut d["streams"][id];
            if !s.is_object() {
                continue;
            }
            if !g["rts"].is_null() {
                s["rts"] = g["rts"].clone();
            } else if !g["ts"].is_null() {
                s["ts"] = g["ts"].clone();
            } else {
                continue;
            }
            n += 1;
            if s["d"].is_null() && g["dur"].as_i64().map(|x| x > 0).unwrap_or(false) {
                s["d"] = g["dur"].clone();
            }
            if s["t"].as_str().map(|t| t.is_empty()).unwrap_or(true) && g["title"].as_str().map(|t| !t.is_empty()).unwrap_or(false) {
                s["t"] = g["title"].clone();
            }
            s["dateSrc"] = json!("api");
            // video vẫn còn trên YouTube: lần yt-dlp báo lỗi trước (thường là giới hạn độ tuổi) không phải video bị xoá
            if let Some(o) = s.as_object_mut() {
                o.remove("err");
                o.remove("apiMiss");
            }
        }
        for id in &ids {
            if !seen.contains(id) && d["streams"][id].is_object() {
                d["streams"][id]["apiMiss"] = json!(now);
            }
        }
    });
    store::flush();
    log(&format!("youtube dates: {n} of {} streams got a date", ids.len()));
    Ok(n)
}

/// Lúc mở app: đã kết nối thì đọc lịch một lần.
pub fn sync_on_start() {
    if load()["refresh"].as_str().map(|s| !s.is_empty()).unwrap_or(false) {
        *SYNCING.lock().unwrap() = true;
        std::thread::spawn(|| {
            let _ = sync_locked();
        });
    }
}
