//! Màu của giao diện, gom về một chỗ. Cách chia lớp nền, viền mảnh và một màu nhấn học theo các file DESIGN.md
//! trong bộ VoltAgent/awesome-design-md (giấy phép MIT); màu nhấn lấy từ logo của app.
//! Interface colours in one place: a ladder of surfaces, hairline borders and a single accent.
use eframe::egui::Color32;
use std::sync::atomic::{AtomicBool, Ordering};

pub struct Theme {
    pub dark: bool,
    /// nền cửa sổ, nền thẻ, nền nút, nền khi để chuột vào
    pub bg: Color32, pub card: Color32, pub btn: Color32, pub hover: Color32,
    /// viền mảnh, viền rõ hơn
    pub line: Color32, pub line2: Color32,
    /// chữ chính, chữ phụ, chữ mờ (nút tắt)
    pub ink: Color32, pub dim: Color32, pub off: Color32,
    /// màu nhấn, khi để chuột vào, nền nhạt cho mục đang chọn
    pub acc: Color32, pub acc2: Color32, pub soft: Color32,
    pub keep: Color32, pub cut: Color32,
    /// chữ báo tốt, cảnh báo, lỗi
    pub good: Color32, pub warn: Color32, pub bad: Color32,
    /// phủ lên màn hình sau hộp thoại
    pub veil: Color32,
}
const fn c(v: u32) -> Color32 { Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8) }
static DARK: Theme = Theme {
    dark: true, bg: c(0x0d0e11), card: c(0x15171b), btn: c(0x1f2227), hover: c(0x2a2e36), line: c(0x282b31), line2: c(0x3b404a),
    ink: c(0xf2f4f7), dim: c(0x9aa1ad), off: c(0x5c626d), acc: c(0x3470ec), acc2: c(0x5a8ff8), soft: c(0x1c2c4f), keep: c(0x2ea552), cut: c(0xd4504f),
    good: c(0x5ccb7b), warn: c(0xeab055), bad: c(0xff7f78), veil: Color32::from_rgba_premultiplied(0, 0, 0, 150),
};
static LIGHT: Theme = Theme {
    dark: false, bg: c(0xf3f4f7), card: c(0xffffff), btn: c(0xf7f8fa), hover: c(0xe8eefb), line: c(0xe0e3e9), line2: c(0xc6ccd6),
    ink: c(0x1a1d23), dim: c(0x5f6775), off: c(0xa5abb6), acc: c(0x2464dc), acc2: c(0x3f7cf0), soft: c(0xdfe9fd), keep: c(0x1f9d46), cut: c(0xd9534f),
    good: c(0x15803d), warn: c(0x9a5b00), bad: c(0xc02a2a), veil: Color32::from_rgba_premultiplied(0, 0, 0, 90),
};
static IS_LIGHT: AtomicBool = AtomicBool::new(false);
pub fn set(light: bool) { IS_LIGHT.store(light, Ordering::Relaxed); }
pub fn th() -> &'static Theme { if IS_LIGHT.load(Ordering::Relaxed) { &LIGHT } else { &DARK } }

#[cfg(test)]
mod tests {
    use super::*;
    /// độ tương phản chữ trên nền theo WCAG
    fn ratio(a: Color32, b: Color32) -> f64 {
        let l = |c: Color32| { let f = |v: u8| { let v = v as f64 / 255.0; if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } }; 0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b()) };
        let (x, y) = (l(a).max(l(b)), l(a).min(l(b)));
        (x + 0.05) / (y + 0.05)
    }
    #[test]
    fn de_doc() {
        for t in [&DARK, &LIGHT] {
            for bg in [t.bg, t.card, t.btn, t.hover] {
                assert!(ratio(t.ink, bg) > 7.0);
                for c in [t.dim, t.good, t.warn, t.bad] { assert!(ratio(c, bg) > 4.3, "{c:?} trên {bg:?}: {:.2}", ratio(c, bg)); }
            }
            assert!(ratio(Color32::WHITE, t.acc) > 4.2, "{:.2}", ratio(Color32::WHITE, t.acc));
            assert!(ratio(t.ink, t.soft) > 7.0);
        }
    }
}
