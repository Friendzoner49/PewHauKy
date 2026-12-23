//! Ngôn ngữ giao diện: tiếng Việt (chữ gốc nằm ngay trong mã), tiếng Anh và tiếng Nga (bảng trong lang_table.rs).
//! Interface languages. Vietnamese text is the key; English and Russian live in lang_table.rs.
use crate::lang_table::T;
use eframe::egui::Response;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

static CUR: AtomicU8 = AtomicU8::new(0);
pub const NAMES: [(&str, &str); 3] = [("vi", "Tiếng Việt"), ("en", "English"), ("ru", "Русский")];

pub fn set(code: &str) { CUR.store(NAMES.iter().position(|n| n.0 == code).unwrap_or(1) as u8, Ordering::Relaxed); }
pub fn code() -> &'static str { NAMES[CUR.load(Ordering::Relaxed) as usize].0 }

/// chữ gốc tiếng Việt -> chữ của ngôn ngữ đang chọn; thiếu bản dịch thì giữ tiếng Việt
pub fn tr(s: &'static str) -> &'static str {
    let l = CUR.load(Ordering::Relaxed);
    if l == 0 { return s; }
    static M: OnceLock<HashMap<&'static str, (&'static str, &'static str)>> = OnceLock::new();
    M.get_or_init(|| T.iter().map(|t| (t.0, (t.1, t.2))).collect()).get(s).map(|t| if l == 1 { t.0 } else { t.1 }).unwrap_or(s)
}
/// thay lần lượt các {} (hoặc {0}, {1} khi bản dịch đổi thứ tự)
pub fn fill(s: &str, a: &[String]) -> String {
    let (mut o, mut n, mut r) = (String::new(), 0, s);
    while let Some(i) = r.find('{') {
        o.push_str(&r[..i]);
        let Some(j) = r[i..].find('}') else { break };
        let k = r[i + 1..i + j].parse().unwrap_or_else(|_| { n += 1; n - 1 });
        o.push_str(a.get(k).map(|x| x.as_str()).unwrap_or(""));
        r = &r[i + j + 1..];
    }
    o.push_str(r);
    o
}
#[macro_export]
macro_rules! t {
    ($s:literal) => { $crate::lang::tr($s) };
    ($s:literal, $($a:expr),+ $(,)?) => { $crate::lang::fill($crate::lang::tr($s), &[$(($a).to_string()),+]) };
}
/// lời báo e có phải là câu này không (so phần chữ đứng trước chỗ điền)
pub fn is(e: &str, key: &'static str) -> bool { e.contains(tr(key).split('{').next().unwrap_or("").trim_end()) }

/// dấu thập phân: tiếng Anh dùng dấu chấm, tiếng Việt và tiếng Nga dùng dấu phẩy
pub trait Dec { fn dec(&self) -> String; }
impl Dec for str { fn dec(&self) -> String { if CUR.load(Ordering::Relaxed) == 1 { self.into() } else { self.replace('.', ",") } } }

/// lời nhắc khi để chuột vào nút, hiện cả lúc nút đang mờ
pub trait Tip { fn tip(self, s: impl Into<String>) -> Response; }
impl Tip for Response { fn tip(self, s: impl Into<String>) -> Response { let s = s.into(); self.on_hover_text(s.clone()).on_disabled_hover_text(s) } }

/// Lần đầu mở app: đoán theo ngôn ngữ và vùng của Windows.
#[cfg(windows)]
pub fn guess() -> &'static str {
    use windows_sys::Win32::Globalization::*;
    let mut b = [0u16; 85];
    let n = unsafe { GetUserDefaultLocaleName(b.as_mut_ptr(), 85) }.max(1) as usize;
    let loc = String::from_utf16_lossy(&b[..n - 1]).to_lowercase();
    let ui = unsafe { GetUserDefaultUILanguage() } & 0x3ff;
    let geo = unsafe { GetUserGeoID(16) }; // 251 là Việt Nam
    if ui == 0x2a || geo == 251 || loc.starts_with("vi") || loc.ends_with("-vn") { "vi" } else if ui == 0x19 || loc.starts_with("ru") { "ru" } else { "en" }
}
#[cfg(not(windows))]
pub fn guess() -> &'static str { let l = std::env::var("LANG").unwrap_or_default(); if l.starts_with("vi") { "vi" } else if l.starts_with("ru") { "ru" } else { "en" } }

#[cfg(test)]
mod tests {
    use super::*;
    fn holes(s: &str) -> usize { s.matches('{').count() }
    /// mọi chữ dùng trong mã nguồn đều có bản dịch, đủ chỗ điền, không thừa không trùng
    #[test]
    fn du_ban_dich() {
        let mut used = std::collections::BTreeSet::new();
        for f in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src")).unwrap().flatten() {
            if f.file_name() == "lang.rs" || f.file_name() == "lang_table.rs" { continue; }
            let s = std::fs::read_to_string(f.path()).unwrap();
            for p in ["t!(\"", "is(e, \""] {
                let mut r = s.as_str();
                while let Some(i) = r.find(p) {
                    let b = &r[i + p.len()..];
                    let mut j = 0;
                    let c = b.as_bytes();
                    while c[j] != b'"' { j += if c[j] == b'\\' { 2 } else { 1 }; }
                    if !r[..i].ends_with("forma") && !r[..i].ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_') { used.insert(b[..j].replace("\\n", "\n").replace("\\\"", "\"").replace("\\\\", "\\")); }
                    r = &b[j..];
                }
            }
        }
        for s in crate::app::STEPS { used.insert(s.1.to_string()); }
        for g in crate::keys::GROUPS { used.insert(g.0.to_string()); for x in g.1 { used.insert(x.2.to_string()); } }
        let have: std::collections::BTreeSet<String> = T.iter().map(|t| t.0.to_string()).collect();
        assert_eq!(have.len(), T.len(), "trùng chữ gốc");
        let miss: Vec<_> = used.difference(&have).collect();
        assert!(miss.is_empty(), "thiếu bản dịch: {miss:#?}");
        let extra: Vec<_> = have.difference(&used).collect();
        assert!(extra.is_empty(), "bản dịch thừa: {extra:#?}");
        for t in T { assert!(!t.1.is_empty() && !t.2.is_empty(), "{}", t.0); assert_eq!((holes(t.1), holes(t.2)), (holes(t.0), holes(t.0)), "{}", t.0); }
    }
    #[test]
    fn dien() {
        assert_eq!(fill("a {} b {}", &["1".into(), "2".into()]), "a 1 b 2");
        assert_eq!(fill("{1} rồi {0}", &["1".into(), "2".into()]), "2 rồi 1");
    }
}
