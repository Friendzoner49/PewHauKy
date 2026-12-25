use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

static LOG: Mutex<Option<std::fs::File>> = Mutex::new(None);

pub fn init_log() {
    let p = std::env::temp_dir().join("PewPewTracker.log");
    if let Ok(f) = std::fs::File::create(p) {
        *LOG.lock().unwrap() = Some(f);
    }
}

pub fn log(msg: &str) {
    if let Ok(mut g) = LOG.lock() {
        if let Some(f) = g.as_mut() {
            let _ = writeln!(f, "{msg}");
        }
    }
    #[cfg(not(windows))]
    eprintln!("{msg}");
}

pub fn random_token() -> String {
    let mut s = String::new();
    for i in 0..2u64 {
        let mut h = RandomState::new().build_hasher();
        h.write_u64(i);
        h.write_u128(now_nanos());
        s.push_str(&format!("{:016x}", h.finish()));
    }
    s
}

fn now_nanos() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
}

pub fn now_secs() -> u64 {
    (now_nanos() / 1_000_000_000) as u64
}

/// Thư mục lưu dữ liệu: %LOCALAPPDATA%\PewPewTracker
pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .filter(|p| !p.is_empty())
        .map(|p| PathBuf::from(p).join("PewPewTracker"))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config").join("pewpew-tracker")))
        .unwrap_or_else(|| std::env::temp_dir().join("PewPewTracker"));
    let _ = std::fs::create_dir_all(&base);
    base
}

/// Ghi qua tệp tạm rồi đổi tên, để mất điện giữa chừng không hỏng tệp cũ.
pub fn write_atomic(p: &Path, data: &[u8]) -> std::io::Result<()> {
    let tmp = p.with_extension("json.tmp");
    std::fs::write(&tmp, data)?;
    std::fs::rename(&tmp, p)
}

/// Mã hoá bằng DPAPI của Windows (chỉ tài khoản Windows này trên máy này mở được). Ngoài Windows trả None.
#[cfg(windows)]
fn dpapi(data: &[u8], seal: bool) -> Option<Vec<u8>> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB};
    let i = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
    let mut o = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
    unsafe {
        let ok = if seal {
            CryptProtectData(&i, std::ptr::null(), std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut o)
        } else {
            CryptUnprotectData(&i, std::ptr::null_mut(), std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut o)
        };
        if ok == 0 || o.pbData.is_null() {
            return None;
        }
        let v = std::slice::from_raw_parts(o.pbData, o.cbData as usize).to_vec();
        LocalFree(o.pbData as _);
        Some(v)
    }
}
#[cfg(not(windows))]
fn dpapi(_: &[u8], _: bool) -> Option<Vec<u8>> {
    None
}
pub fn protect(s: &str) -> Option<String> {
    Some(dpapi(s.as_bytes(), true)?.iter().map(|b| format!("{b:02x}")).collect())
}
pub fn unprotect(s: &str) -> Option<String> {
    let b: Option<Vec<u8>> = (0..s.len() / 2).map(|i| s.get(i * 2..i * 2 + 2).and_then(|x| u8::from_str_radix(x, 16).ok())).collect();
    String::from_utf8(dpapi(&b?, false)?).ok()
}

/// Tìm yt-dlp: đường dẫn người dùng chọn, cạnh exe, thư mục yt-dlp cạnh exe, rồi PATH.
pub fn find_ytdlp(user_path: Option<&str>) -> Option<PathBuf> {
    if let Some(p) = user_path.filter(|s| !s.is_empty()).map(PathBuf::from) {
        if p.is_file() {
            return Some(p);
        }
    }
    let file = if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" };
    let dir: &Path = &crate::config().exe_dir;
    for c in [dir.join(file), dir.join("yt-dlp").join(file)] {
        if c.is_file() {
            return Some(c);
        }
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).map(|d| d.join(file)).find(|c| c.is_file())
}

/// Tạo lệnh không bật cửa sổ console trên Windows.
pub fn command(program: &Path) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c
}

#[cfg(test)]
mod tests {
    /// mã đăng nhập mã hoá rồi mở lại đúng (DPAPI chỉ có trên Windows)
    #[test]
    fn ma_hoa() {
        let s = "1//0g-Thử_mã.đăng nhập";
        match super::protect(s) {
            Some(x) => {
                assert!(cfg!(windows) && !x.contains("0g"));
                assert_eq!(super::unprotect(&x).as_deref(), Some(s));
            }
            None => assert!(!cfg!(windows)),
        }
        assert_eq!(super::unprotect("zz"), None);
        assert_eq!(super::unprotect("0102"), None);
    }
}
