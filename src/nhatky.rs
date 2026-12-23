//! File log duy nhất của app: PewHauKy-log.txt. Cả cửa sổ chính lẫn tiến trình xuất cùng ghi vào đây.
use crate::util::data_dir;
use std::collections::VecDeque;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

const KEEP: u64 = 1_000_000;
static WHO: OnceLock<String> = OnceLock::new();
static FF: Mutex<VecDeque<(String, u32)>> = Mutex::new(VecDeque::new());

pub fn path() -> PathBuf { data_dir().join("PewHauKy-log.txt") }

#[cfg(windows)]
fn now() -> String {
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    let mut t = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut t) };
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}
#[cfg(not(windows))]
fn now() -> String {
    let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let (z, r) = (s / 86400 + 719468, s % 86400);
    let (era, doe) = (z / 146097, z % 146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", yoe + era * 400 + (m <= 2) as i64, m, doy - (153 * mp + 2) / 5 + 1, r / 3600, r / 60 % 60, r % 60)
}
/// Ghi một mục; các dòng sau dòng đầu được thụt vào cho dễ đọc.
pub fn log(s: &str) {
    let who = WHO.get().map(|s| s.as_str()).unwrap_or("app");
    let t = format!("{} [{who}] {}\r\n", now(), s.trim_end().replace("\r\n", "\n").replace('\n', "\r\n    "));
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path()) { let _ = f.write_all(t.as_bytes()); }
}
/// File quá 2 MB thì chỉ giữ 1 MB cuối, vẫn trong một file.
fn trim() {
    let p = path();
    if std::fs::metadata(&p).map(|m| m.len() <= KEEP * 2).unwrap_or(true) { return; }
    let r = || -> std::io::Result<Vec<u8>> { let mut f = std::fs::File::open(&p)?; f.seek(SeekFrom::End(-(KEEP as i64)))?; let mut b = vec![]; f.read_to_end(&mut b)?; Ok(b) };
    if let Ok(b) = r() {
        let from = b.iter().position(|c| *c == b'\n').map(|i| i + 1).unwrap_or(0);
        let mut o = "(older entries were trimmed)\r\n".as_bytes().to_vec();
        o.extend_from_slice(&b[from..]);
        let t = p.with_extension("tmp-ghi");
        if std::fs::write(&t, o).is_ok() { let _ = std::fs::rename(&t, &p); }
    }
}
/// Gọi ngay khi chương trình chạy: bắt lỗi app tự phát hiện (panic) và lỗi sập từ driver.
pub fn catch(who: &str) {
    let _ = WHO.set(who.into());
    std::panic::set_hook(Box::new(|i| {
        let th = std::thread::current().name().unwrap_or("worker").to_string();
        log(&format!("APP ERROR (thread {th}): {i}\n{}", ff_lines()));
    }));
    #[cfg(windows)]
    unsafe { windows_sys::Win32::System::Diagnostics::Debug::SetUnhandledExceptionFilter(Some(seh)); }
}
#[cfg(windows)]
unsafe extern "system" fn seh(p: *const windows_sys::Win32::System::Diagnostics::Debug::EXCEPTION_POINTERS) -> i32 {
    use windows_sys::Win32::System::LibraryLoader::*;
    if !p.is_null() && !(*p).ExceptionRecord.is_null() {
        let r = &*(*p).ExceptionRecord;
        let at = r.ExceptionAddress as usize;
        let mut m = std::ptr::null_mut();
        let mut n = [0u16; 260];
        GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, at as *const u16, &mut m);
        let k = GetModuleFileNameW(m, n.as_mut_ptr(), 260) as usize;
        let ff = FF.try_lock().map(|g| g.iter().map(|x| x.0.clone()).collect::<Vec<_>>().join("\n")).unwrap_or_default();
        log(&format!("CRASH: code 0x{:08X} at {} + 0x{:X}\n{ff}", r.ExceptionCode as u32, String::from_utf16_lossy(&n[..k]), at.wrapping_sub(m as usize)));
    }
    1 // kết thúc tiến trình, không hiện hộp thoại của Windows
}

// ---------------------------------------------------------------- lời báo của FFmpeg và driver
pub fn ff_push(s: &str) {
    let s = s.trim();
    if s.is_empty() { return; }
    if let Ok(mut g) = FF.lock() {
        if let Some(x) = g.iter_mut().rev().take(4).find(|x| x.0 == s) { x.1 += 1; return; }
        if g.len() >= 40 { g.pop_front(); }
        g.push_back((s.into(), 1));
    }
}
/// các dòng gần nhất, rồi xóa để lần sau không lặp lại
pub fn ff_lines() -> String {
    let v: Vec<_> = FF.lock().map(|mut g| g.drain(..).collect()).unwrap_or_default();
    v.into_iter().map(|(s, n)| if n > 1 { format!("ffmpeg: {s} (x{n})") } else { format!("ffmpeg: {s}") }).collect::<Vec<_>>().join("\n")
}

// ---------------------------------------------------------------- thông tin máy
#[cfg(windows)]
fn reg(key: &str, name: &str) -> Option<String> {
    use windows_sys::Win32::System::Registry::*;
    let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (k, n) = (w(key), w(name));
    let mut b = [0u16; 512];
    let mut len = 1024u32;
    let r = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, k.as_ptr(), n.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), b.as_mut_ptr() as *mut _, &mut len) };
    if r != 0 { return None; }
    Some(String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]).trim().to_string()).filter(|s| !s.is_empty())
}
#[cfg(windows)]
fn machine() -> Vec<String> {
    let cv = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion";
    let mut v = vec![format!("Windows: {} {} (build {})", reg(cv, "ProductName").unwrap_or_default(), reg(cv, "DisplayVersion").unwrap_or_default(), reg(cv, "CurrentBuild").unwrap_or_default())];
    v.push(format!("CPU: {}", reg("HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0", "ProcessorNameString").unwrap_or_default()));
    unsafe {
        use windows_sys::Win32::System::SystemInformation::*;
        let mut m: MEMORYSTATUSEX = std::mem::zeroed();
        m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut m) != 0 { v.push(format!("RAM: {:.1} GB, free {:.1} GB", m.ullTotalPhys as f64 / 1e9, m.ullAvailPhys as f64 / 1e9)); }
    }
    for i in 0..10 {
        let k = format!("SYSTEM\\CurrentControlSet\\Control\\Class\\{{4d36e968-e325-11ce-bfc1-08002be10318}}\\{i:04}");
        if let Some(n) = reg(&k, "DriverDesc") {
            let d = reg(&k, "DriverVersion").unwrap_or_default();
            v.push(format!("GPU: {n}, driver {d}{}", if n.contains("NVIDIA") { nvidia(&d).map(|x| format!(" (NVIDIA {x})")).unwrap_or_default() } else { String::new() }));
        }
    }
    v
}
#[cfg(not(windows))]
fn machine() -> Vec<String> { vec!["Machine: not Windows".into()] }
/// 32.0.15.6094 -> 560.94
#[cfg_attr(not(windows), allow(dead_code))]
fn nvidia(d: &str) -> Option<String> {
    let n: String = d.chars().filter(|c| c.is_ascii_digit()).collect();
    if n.len() < 5 { return None; }
    let n = &n[n.len() - 5..];
    Some(format!("{}.{}", &n[..3], &n[3..]))
}
/// Mở đầu mỗi lần chạy app.
pub fn begin() {
    trim();
    let cpus = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(0);
    log(&format!("===== START PewHauKy {} =====\n{}\nCPU threads: {cpus}, language {}", env!("CARGO_PKG_VERSION"), machine().join("\n"), crate::lang::code()));
}
/// Đánh dấu app đang chạy; dấu còn lại từ lần trước nghĩa là lần đó app không được đóng bình thường.
pub fn mark() {
    let m = data_dir().join("dang-chay");
    if m.exists() { log("The previous run did not close normally (app crash, power loss or ended in Task Manager)."); }
    let _ = std::fs::write(&m, "");
}
pub fn end() { log("App closed."); let _ = std::fs::remove_file(data_dir().join("dang-chay")); }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn driver() { assert_eq!(nvidia("32.0.15.6094").as_deref(), Some("560.94")); assert_eq!(nvidia("1.2"), None); }
    #[test]
    fn dong_lap() {
        for _ in 0..3 { ff_push("loi a\n"); }
        ff_push("loi b");
        assert_eq!(ff_lines(), "ffmpeg: loi a (x3)\nffmpeg: loi b");
        assert_eq!(ff_lines(), "");
    }
}
