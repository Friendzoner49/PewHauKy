use crate::lang::Dec;
use std::path::PathBuf;
pub fn data_dir() -> PathBuf {
    let d = std::env::var_os("PEW_DATA").map(PathBuf::from).or_else(|| std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("PewHauKy"))).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share/PewHauKy"));
    let _ = std::fs::create_dir_all(&d);
    d
}
pub fn log(s: &str) { crate::nhatky::log(s) }
/// ghi qua file tạm rồi đổi tên, để mất điện giữa chừng không hỏng file cũ
pub fn save_atomic(p: &std::path::Path, text: &str) -> Result<(), String> {
    let t = p.with_extension("tmp-ghi");
    std::fs::write(&t, text).and_then(|_| std::fs::rename(&t, p)).map_err(|e| t!("Không ghi được {}: {}", p.display(), e))
}
/// 00:12:17.05 : giờ:phút:giây.khung
pub fn tc(us: i64, fps: f64) -> String {
    let us = us.max(0);
    let f = ((us % 1_000_000) as f64 * fps / 1e6 + 0.02).floor() as i64;
    let s = us / 1_000_000;
    format!("{:02}:{:02}:{:02}.{:02}", s / 3600, s / 60 % 60, s % 60, f)
}
pub fn hms(us: i64) -> String {
    let s = (us.max(0) + 500_000) / 1_000_000;
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}
/// đọc "1:02:03.15", "62:03", "95" -> micro giây
pub fn parse_tc(t: &str, fps: f64) -> Option<i64> {
    let t = t.trim().replace(',', ".");
    let (neg, t) = match t.strip_prefix('-') { Some(x) => (true, x.to_string()), None => (false, t) };
    let (main, fr) = match t.split_once('.') { Some((a, b)) => (a.to_string(), Some(b.to_string())), None => (t, None) };
    let mut s = 0i64;
    for p in main.split(':') { s = s * 60 + p.trim().parse::<i64>().ok()?; }
    let mut us = s * 1_000_000;
    if let Some(f) = fr { us += (f.parse::<i64>().ok()? as f64 * 1e6 / fps).round() as i64; }
    Some(if neg { -us } else { us })
}
pub fn gb(b: f64) -> String { if b >= 1e9 { format!("{:.1} GB", b / 1e9).dec() } else { format!("{:.0} MB", b / 1e6) } }
#[cfg(windows)]
pub fn free_space(dir: &std::path::Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    let w: Vec<u16> = dir.as_os_str().encode_wide().chain([0]).collect();
    let mut f = 0u64;
    let r = unsafe { windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(w.as_ptr(), &mut f, std::ptr::null_mut(), std::ptr::null_mut()) };
    if r != 0 { Some(f) } else { None }
}
#[cfg(not(windows))]
pub fn free_space(d: &std::path::Path) -> Option<u64> { let d = d.to_string_lossy().into_owned(); drives().into_iter().find(|x| d.starts_with(&x.0)).map(|x| x.2) }
/// (ổ, tên ổ, còn trống, tổng) của các ổ gắn trong máy
#[cfg(windows)]
pub fn drives() -> Vec<(String, String, u64)> {
    use windows_sys::Win32::Storage::FileSystem::*;
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8).filter(|i| mask >> i & 1 == 1).filter_map(|i| {
        let d = format!("{}:\\", (b'A' + i) as char);
        let w: Vec<u16> = d.encode_utf16().chain([0]).collect();
        // 2 = ổ rời, 3 = ổ cứng; bỏ ổ mạng và ổ đĩa quang
        if !matches!(unsafe { GetDriveTypeW(w.as_ptr()) }, 2 | 3) { return None; }
        let mut n = [0u16; 128];
        unsafe { GetVolumeInformationW(w.as_ptr(), n.as_mut_ptr(), 128, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), 0) };
        let l = String::from_utf16_lossy(&n[..n.iter().position(|c| *c == 0).unwrap_or(0)]);
        free_space(std::path::Path::new(&d)).map(|f| (d, l, f))
    }).collect()
}
#[cfg(not(windows))]
pub fn drives() -> Vec<(String, String, u64)> { std::env::var("PEW_DRIVES").ok().map(|s| s.split(',').filter_map(|x| { let (a, b) = x.split_once('=')?; Some((a.to_string(), String::new(), (b.parse::<f64>().ok()? * 1e9) as u64)) }).collect()).unwrap_or_default() }
/// giữ máy không ngủ trong lúc xuất
pub fn keep_awake() {
    #[cfg(windows)]
    unsafe { windows_sys::Win32::System::Power::SetThreadExecutionState(windows_sys::Win32::System::Power::ES_CONTINUOUS | windows_sys::Win32::System::Power::ES_SYSTEM_REQUIRED); }
}
/// mở thư mục và chọn sẵn file
pub fn reveal(p: &str) {
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; let _ = std::process::Command::new("explorer").raw_arg(format!("/select,\"{p}\"")).spawn(); }
    #[cfg(not(windows))]
    { let _ = p; }
}
pub fn open_file(p: &str) {
    #[cfg(windows)]
    { let _ = std::process::Command::new("explorer").arg(p).spawn(); }
    #[cfg(not(windows))]
    { let _ = p; }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gio() {
        assert_eq!(tc(737_000_000 + 800_000, 30.0), "00:12:17.24");
        assert_eq!(tc(33_333, 30.0), "00:00:00.01");
        assert_eq!(tc(966_667, 30.0), "00:00:00.29");
        assert_eq!(parse_tc("00:12:17.24", 30.0), Some(737_800_000));
        assert_eq!(parse_tc("62:03", 30.0), Some(3723_000_000));
    }
}
