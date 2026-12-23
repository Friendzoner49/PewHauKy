//! Cập nhật bản mới từ GitHub. Hỏi trước khi tải; tải xong thì đối chiếu mã SHA-256 mà GitHub ghi cho gói,
//! giải nén, rồi thay file khi app đã đóng (file cũ đổi tên thành .old để trả lại nếu có lỗi).
//! Chỉ đọc danh sách bản phát hành công khai, không gửi gì về máy hay video của bạn.
use crate::encoder::no_window;
use crate::util::{data_dir, log, save_atomic};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;

/// repo chứa bản phát hành: đổi chỗ khác thì chỉ sửa dòng này
pub const REPO: &str = "Friendzoner49/PewHauKy";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// gói phải có tên bắt đầu và kết thúc như sau, ví dụ PewHauKy-0.4.0-windows.zip
const ASSET: (&str, &str) = ("PewHauKy", "windows.zip");
const EXE: &str = "PewHauKy.exe";
const EVERY: u64 = 20 * 3600;

#[derive(Clone, Default, Debug, PartialEq)]
pub struct New { pub ver: String, pub notes: String, pub url: String, pub sha: String, pub size: u64 }
#[derive(Clone, Default, Debug, PartialEq)]
pub enum St { #[default] Idle, Checking, Latest, Found(New), Down(New, u64), Ready(New), Error(String) }
static ST: Mutex<St> = Mutex::new(St::Idle);
/// mở lại app sau khi thay file
static AGAIN: AtomicBool = AtomicBool::new(false);

pub fn state() -> St { ST.lock().unwrap().clone() }
fn put(s: St) { *ST.lock().unwrap() = s; }
pub fn page() -> String { format!("https://github.com/{REPO}/releases") }
fn base() -> Option<String> { std::env::var("PEW_UPDATE_TEST").ok().filter(|s| s.starts_with("http://127.0.0.1:")) }
fn api() -> String { format!("{}/repos/{REPO}/releases?per_page=20", base().unwrap_or("https://api.github.com".into())) }
fn files_at() -> String { format!("{}/{REPO}/releases/download/", base().unwrap_or("https://github.com".into())) }
fn dir() -> PathBuf { data_dir().join("cap-nhat") }
fn stamp() -> PathBuf { data_dir().join("cap-nhat.txt") }
fn now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }

/// "v0.4.0" -> (0, 4, 0); bản thử như 0.4.0-beta không tính
fn ver(s: &str) -> Option<(u32, u32, u32)> {
    let mut i = s.trim().trim_start_matches(['v', 'V']).split('.').map(|x| x.parse().ok());
    let v = (i.next()??, i.next()??, i.next().unwrap_or(Some(0))?);
    if i.next().is_some() { None } else { Some(v) }
}
fn newer(s: &str) -> bool { matches!((ver(s), ver(VERSION)), (Some(a), Some(b)) if a > b) }

/// chọn bản mới nhất có gói cho Windows trong danh sách của GitHub
fn choose(list: &serde_json::Value) -> Option<New> {
    list.as_array()?.iter().filter(|r| r["draft"] != true && r["prerelease"] != true).filter_map(|r| {
        let tag = r["tag_name"].as_str()?;
        let v = ver(tag)?;
        let a = r["assets"].as_array()?.iter().find(|a| a["name"].as_str().map(|n| n.starts_with(ASSET.0) && n.ends_with(ASSET.1)).unwrap_or(false))?;
        Some((v, New { ver: tag.trim_start_matches(['v', 'V']).into(), notes: r["body"].as_str().unwrap_or("").chars().take(4000).collect(), url: a["browser_download_url"].as_str()?.into(), sha: a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).unwrap_or("").to_lowercase(), size: a["size"].as_u64().unwrap_or(0) }))
    }).max_by_key(|x| x.0).map(|x| x.1)
}

fn curl() -> Command {
    let p = if cfg!(windows) { std::env::var_os("SystemRoot").map(|r| PathBuf::from(r).join("System32").join("curl.exe")).filter(|p| p.is_file()).unwrap_or("curl.exe".into()) } else { "curl".into() };
    let mut c = Command::new(p);
    no_window(&mut c);
    c.stdin(Stdio::null()).stderr(Stdio::piped()).args(["-sSL", "--fail", "-A"]).arg(format!("PewHauKy/{VERSION}"));
    c
}
fn fetch_list() -> Result<serde_json::Value, String> {
    let o = curl().args(["--max-time", "30", "-H", "Accept: application/vnd.github+json"]).arg(api()).output().map_err(|e| t!("Không chạy được curl của Windows: {}", e))?;
    if !o.status.success() { return Err(t!("Không đọc được danh sách bản mới trên GitHub: {}", String::from_utf8_lossy(&o.stderr).trim())); }
    serde_json::from_slice(&o.stdout).map_err(|_| t!("GitHub trả về dữ liệu lạ.").into())
}

/// quiet: tự kiểm tra lúc mở app, tối đa mỗi 20 giờ một lần, lỗi thì chỉ ghi log
pub fn check(quiet: bool, done: impl Fn() + Send + 'static) {
    if matches!(state(), St::Checking | St::Down(..) | St::Ready(_)) { return; }
    if quiet {
        let last = std::fs::read_to_string(stamp()).ok().and_then(|t| { let (a, b) = t.split_once(' ')?; Some((a.parse::<u64>().ok()?, b.trim() == VERSION)) });
        // lần trước đã thấy bản mới (ghi giờ 0) thì mở app là kiểm tra lại ngay
        if let Some((t, true)) = last { if now().saturating_sub(t) < EVERY { return; } }
    }
    put(St::Checking);
    std::thread::spawn(move || {
        let r = fetch_list();
        let s = match r {
            Ok(l) => match choose(&l) { Some(n) if newer(&n.ver) => St::Found(n), _ => St::Latest },
            Err(e) => { log(&format!("Update check failed: {e}")); if quiet { St::Idle } else { St::Error(e) } }
        };
        if s != St::Idle { let _ = save_atomic(&stamp(), &format!("{} {VERSION}", if matches!(s, St::Found(_)) { 0 } else { now() })); }
        if let St::Found(n) = &s { log(&format!("New version available: {}", n.ver)); }
        put(s);
        done();
    });
}

/// Tải gói mới và chuẩn bị sẵn. Thay file khi app đóng.
pub fn download(n: New, done: impl Fn() + Send + 'static) {
    if matches!(state(), St::Down(..)) { return; }
    if !n.url.starts_with(&files_at()) || n.url.contains("..") { put(St::Error(t!("Link tải bản mới không đúng chỗ nên app không tải.").into())); return; }
    if n.sha.len() != 64 { put(St::Error(t!("Gói trên GitHub không có mã kiểm tra nên app không cài. Hãy tải ở trang GitHub.").into())); return; }
    put(St::Down(n.clone(), 0));
    std::thread::spawn(move || {
        let r = get(&n, &done);
        match r { Ok(()) => { log(&format!("Version {} downloaded, installs when the app closes.", n.ver)); put(St::Ready(n)); } Err(e) => { log(&format!("Update failed: {e}")); let _ = std::fs::remove_dir_all(dir()); put(St::Error(e)); } }
        done();
    });
}
fn get(n: &New, tick: &dyn Fn()) -> Result<(), String> {
    let d = dir();
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).map_err(|e| t!("Không ghi được {}: {}", d.display(), e))?;
    let zip = d.join("goi.zip");
    let mut c = curl().args(["--retry", "3", "--max-time", "1800", "-o"]).arg(&zip).arg(&n.url).stdout(Stdio::null()).spawn().map_err(|e| t!("Không chạy được curl của Windows: {}", e))?;
    let st = loop {
        if let Some(s) = c.try_wait().map_err(|e| e.to_string())? { break s; }
        put(St::Down(n.clone(), std::fs::metadata(&zip).map(|m| m.len()).unwrap_or(0)));
        tick();
        std::thread::sleep(std::time::Duration::from_millis(250));
    };
    if !st.success() { let mut e = String::new(); if let Some(mut s) = c.stderr.take() { let _ = s.read_to_string(&mut e); } return Err(t!("Tải bản mới bị lỗi: {}", e.trim())); }
    let b = std::fs::read(&zip).map_err(|e| e.to_string())?;
    if Sha256::digest(&b).iter().map(|x| format!("{x:02x}")).collect::<String>() != n.sha { return Err(t!("Gói tải về không khớp mã kiểm tra của GitHub. App giữ nguyên bản cũ.").into()); }
    let new = d.join("moi");
    for (name, data) in unzip(&b)? {
        // chỉ lấy tên file, bỏ thư mục trong gói, nên không thể ghi ra ngoài
        let Some(f) = Path::new(&name.replace('\\', "/")).file_name().map(|f| f.to_owned()) else { continue };
        std::fs::create_dir_all(&new).map_err(|e| e.to_string())?;
        std::fs::File::create(new.join(f)).and_then(|mut o| o.write_all(&data)).map_err(|e| t!("Không ghi được {}: {}", name, e))?;
    }
    let _ = std::fs::remove_file(&zip);
    if !new.join(EXE).is_file() { return Err(t!("Gói tải về không có file chạy của app.").into()); }
    Ok(())
}

/// đọc file .zip thường (chép thẳng hoặc nén deflate)
fn unzip(b: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let bad = || t!("Gói tải về bị hỏng.").to_string();
    let u16_ = |i: usize| b.get(i..i + 2).map(|x| u16::from_le_bytes([x[0], x[1]]) as usize);
    let u32_ = |i: usize| b.get(i..i + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]) as usize);
    let end = (0..=b.len().saturating_sub(22)).rev().take(66_000).find(|&i| u32_(i) == Some(0x0605_4b50)).ok_or_else(bad)?;
    let (n, mut p) = (u16_(end + 10).ok_or_else(bad)?, u32_(end + 16).ok_or_else(bad)?);
    let mut out = vec![];
    for _ in 0..n {
        if u32_(p) != Some(0x0201_4b50) { return Err(bad()); }
        let g = |i| u16_(p + i).ok_or_else(bad);
        let h = |i| u32_(p + i).ok_or_else(bad);
        let (how, packed, size, ln, lx, lc, at) = (g(10)?, h(20)?, h(24)?, g(28)?, g(30)?, g(32)?, h(42)?);
        let name = String::from_utf8_lossy(b.get(p + 46..p + 46 + ln).ok_or_else(bad)?).into_owned();
        p += 46 + ln + lx + lc;
        if name.ends_with('/') { continue; }
        let s = at + 30 + u16_(at + 26).ok_or_else(bad)? + u16_(at + 28).ok_or_else(bad)?;
        let raw = b.get(s..s + packed).ok_or_else(bad)?;
        if size > 300_000_000 { return Err(bad()); }
        let data = match how { 0 => raw.to_vec(), 8 => miniz_oxide::inflate::decompress_to_vec_with_limit(raw, size).map_err(|_| bad())?, _ => return Err(bad()) };
        if data.len() != size { return Err(bad()); }
        out.push((name, data));
    }
    Ok(out)
}

pub fn restart_after() { AGAIN.store(true, Relaxed); }
/// Gọi khi cửa sổ đã đóng hẳn. Trả về true nếu cần mở lại app.
pub fn on_exit() -> bool {
    if !matches!(state(), St::Ready(_)) { return false; }
    let Ok(exe) = std::env::current_exe() else { return false };
    match replace(&dir().join("moi"), &exe) {
        Ok(()) => { log("Update installed."); let _ = std::fs::remove_dir_all(dir()); }
        Err(e) => log(&format!("Update not installed, the old version stays: {e}")),
    }
    AGAIN.load(Relaxed)
}
pub fn reopen() { if let Ok(e) = std::env::current_exe().map(real) { let _ = Command::new(e).spawn(); } }
/// sau khi đổi tên file đang chạy, hệ điều hành có thể trả về tên .old
fn real(p: PathBuf) -> PathBuf { let s = p.to_string_lossy().into_owned(); s.strip_suffix(".old").map(PathBuf::from).unwrap_or(p) }
fn old_of(p: &Path) -> PathBuf { let mut s = p.as_os_str().to_os_string(); s.push(".old"); s.into() }

/// Thay file chạy, cùng các file hướng dẫn đang có sẵn cạnh nó. Windows cho đổi tên cả file đang chạy.
fn replace(new: &Path, exe: &Path) -> Result<(), String> {
    let home = exe.parent().ok_or("exe")?;
    let mut todo = vec![];
    for f in std::fs::read_dir(new).map_err(|e| e.to_string())?.flatten() {
        if f.file_name() == EXE { todo.push((f.path(), exe.to_path_buf())); } else { let t = home.join(f.file_name()); if t.is_file() { todo.push((f.path(), t)); } }
    }
    let mut done: Vec<PathBuf> = vec![];
    for (s, t) in &todo {
        let _ = std::fs::remove_file(old_of(t));
        let r = std::fs::rename(t, old_of(t)).and_then(|_| std::fs::copy(s, t).inspect_err(|_| { let _ = std::fs::remove_file(t); let _ = std::fs::rename(old_of(t), t); }));
        if let Err(e) = r {
            for t in done.iter().rev() { let _ = std::fs::remove_file(t); let _ = std::fs::rename(old_of(t), t); }
            return Err(format!("{}: {e}", t.display()));
        }
        #[cfg(unix)]
        if let Ok(m) = std::fs::metadata(old_of(t)) { let _ = std::fs::set_permissions(t, m.permissions()); }
        done.push(t.clone());
    }
    for t in done.iter().filter(|t| *t != exe) { let _ = std::fs::remove_file(old_of(t)); }
    Ok(())
}
/// Lúc mở app: dọn file .old của lần cập nhật trước và gói tải dở.
pub fn cleanup() {
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_secs(3));
        if let Ok(e) = std::env::current_exe() { let _ = std::fs::remove_file(old_of(&e)); }
        if matches!(state(), St::Idle | St::Latest | St::Checking) { let _ = std::fs::remove_dir_all(dir()); }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn so_ban() {
        assert_eq!(ver("v0.4.1"), Some((0, 4, 1)));
        assert_eq!(ver("1.2"), Some((1, 2, 0)));
        assert_eq!(ver("v0.5.0-beta"), None);
        assert!(newer("99.0.0") && !newer(VERSION) && !newer("0.0.9") && !newer("abc"));
        let a = |n: &str| serde_json::json!([{"name": n, "browser_download_url": "u", "digest": "sha256:AB", "size": 5}]);
        let l = serde_json::json!([{"tag_name": "v0.4.2", "assets": a("PewHauKy-0.4.2-windows.zip")}, {"tag_name": "v0.10.0", "assets": a("PewHauKy-0.10.0-windows.zip"), "body": "x"}, {"tag_name": "v0.11.0", "draft": true, "assets": a("PewHauKy-0.11.0-windows.zip")}, {"tag_name": "v0.12.0", "assets": a("PewHauKy-0.12.0-ma-nguon.zip")}]);
        let n = choose(&l).unwrap();
        assert_eq!((n.ver.as_str(), n.sha.as_str(), n.size), ("0.10.0", "ab", 5));
        assert!(choose(&serde_json::json!({"message": "x"})).is_none());
    }
    #[test]
    fn thay_file() {
        let d = std::env::temp_dir().join(format!("pew-cap-nhat-{}", std::process::id()));
        let (new, home) = (d.join("moi"), d.join("app"));
        for x in [&new, &home] { std::fs::create_dir_all(x).unwrap(); }
        for (f, t) in [(new.join(EXE), "moi"), (new.join("GUIDE.txt"), "moi"), (new.join("LICENSE.txt"), "moi"), (home.join("ten khac.exe"), "cu"), (home.join("GUIDE.txt"), "cu"), (home.join("video.mp4"), "video")] { std::fs::write(f, t).unwrap(); }
        replace(&new, &home.join("ten khac.exe")).unwrap();
        let r = |f: &str| std::fs::read_to_string(home.join(f)).ok();
        assert_eq!((r("ten khac.exe"), r("GUIDE.txt"), r("LICENSE.txt"), r("video.mp4"), r("ten khac.exe.old")), (Some("moi".into()), Some("moi".into()), None, Some("video".into()), Some("cu".into())));
        std::fs::remove_dir_all(d).unwrap();
        assert!(unzip(b"khong phai zip").is_err());
    }
}
