//! Xoay khung hình theo cờ trong file, và đổi màu HDR (HLG, PQ) cùng BT.2020 về SDR BT.709.
//! Video iPhone mặc định là HDR HLG: không đổi thì hình ra nhợt màu, vì file xuất là SDR.
use crate::ff::*;
use std::sync::OnceLock;

/// Cách đưa khung giải mã về đúng chiều hiện: 1 = đổi trục, 2 = lật trục x của khung gốc, 4 = lật trục y.
pub type Turn = u8;
pub const SWAP: Turn = 1;
/// đọc ma trận hiển thị trong file; góc lẻ thì lấy góc vuông gần nhất
pub fn turn_of(i: &Input, s: usize) -> Turn {
    unsafe {
        let p = i.par(s);
        let d = av_packet_side_data_get((*p).coded_side_data, (*p).nb_coded_side_data, AVPacketSideDataType::AV_PKT_DATA_DISPLAYMATRIX);
        if d.is_null() || (*d).size < 36 { return 0; }
        let m = std::slice::from_raw_parts((*d).data as *const i32, 9);
        from_matrix([m[0], m[1], m[3], m[4]])
    }
}
/// x' = a·x + c·y, y' = b·x + d·y
fn from_matrix([a, b, c, d]: [i32; 4]) -> Turn {
    let n = |v: i32| (v as i64).abs();
    if n(a) + n(b) == 0 || n(c) + n(d) == 0 { return 0; }
    let t = n(b) + n(c) > n(a) + n(d);
    let (x, y) = if t { (b, c) } else { (a, d) };
    t as u8 | ((x < 0) as u8) << 1 | ((y < 0) as u8) << 2
}
pub fn swap(t: Turn, w: usize, h: usize) -> (usize, usize) { if t & SWAP != 0 { (h, w) } else { (w, h) } }

/// Xoay một mặt phẳng; (w, h) là cỡ sau khi xoay, bước dòng tính theo số điểm. Đi từng ô nhỏ cho hợp bộ nhớ đệm.
pub fn turn_plane<T: Copy>(src: &[T], ss: usize, dst: &mut [T], ds: usize, w: usize, h: usize, t: Turn) {
    let (sw, sh) = swap(t, w, h);
    let (fx, fy) = (t & 2 != 0, t & 4 != 0);
    const B: usize = 32;
    for y0 in (0..h).step_by(B) {
        for x0 in (0..w).step_by(B) {
            for y in y0..(y0 + B).min(h) {
                let row = &mut dst[y * ds..y * ds + w];
                for x in x0..(x0 + B).min(w) {
                    let (sx, sy) = if t & SWAP != 0 { (y, x) } else { (x, y) };
                    let (sx, sy) = (if fx { sw - 1 - sx } else { sx }, if fy { sh - 1 - sy } else { sy });
                    row[x] = src[sy * ss + sx];
                }
            }
        }
    }
}
/// nhìn dãy byte như dãy điểm màu 2 hoặc 4 byte
pub fn px<const N: usize>(b: &[u8]) -> &[[u8; N]] { unsafe { std::slice::from_raw_parts(b.as_ptr() as *const _, b.len() / N) } }
pub fn px_mut<const N: usize>(b: &mut [u8]) -> &mut [[u8; N]] { unsafe { std::slice::from_raw_parts_mut(b.as_mut_ptr() as *mut _, b.len() / N) } }

// ---------------------------------------------------------------- màu
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wide { Hlg, Pq, Bt2020 }
fn wide(trc: AVColorTransferCharacteristic::Type, spc: AVColorSpace::Type) -> Option<Wide> {
    if trc == AVColorTransferCharacteristic::AVCOL_TRC_ARIB_STD_B67 { Some(Wide::Hlg) } else if trc == AVColorTransferCharacteristic::AVCOL_TRC_SMPTE2084 { Some(Wide::Pq) } else if spc == AVColorSpace::AVCOL_SPC_BT2020_NCL { Some(Wide::Bt2020) } else { None }
}
pub fn wide_of(f: &Frame) -> Option<Wide> { unsafe { wide((*f.0).color_trc, (*f.0).colorspace) } }
pub fn is_hdr(p: *const AVCodecParameters) -> bool { matches!(unsafe { wide((*p).color_trc, (*p).color_space) }, Some(Wide::Hlg | Wide::Pq)) }

/// độ sáng so với trắng thường (203 nit); phần sáng hơn được nén dần để còn chi tiết
fn shoulder(x: f32) -> f32 {
    const K: f32 = 0.6;
    const P: f32 = 1000.0 / 203.0;
    if x <= K { return x; }
    let a = (P - K) / (1.0 - K) - 1.0;
    let t = ((x - K) / (P - K)).min(1.0);
    K + (1.0 - K) * (1.0 + a) * t / (1.0 + a * t)
}
/// YUV BT.2020 (dải hẹp, 0..1 ứng với mã 0..1024 của 10 bit) -> RGB BT.709 để hiện trên màn hình thường
fn sdr(k: Wide, y: f32, u: f32, v: f32) -> [f32; 3] {
    let (y, u, v) = ((y * 1024.0 - 64.0) / 876.0, (u * 1024.0 - 512.0) / 896.0, (v * 1024.0 - 512.0) / 896.0);
    let e = [y + 1.4746 * v, y - 0.164553 * u - 0.571353 * v, y + 1.8814 * u].map(|x| x.clamp(0.0, 1.0));
    let l = match k {
        Wide::Hlg => {
            let s = e.map(|x| if x <= 0.5 { x * x / 3.0 } else { (((x - 0.559_910_7) / 0.178_832_77).exp() + 0.284_668_92) / 12.0 });
            let g = (0.2627 * s[0] + 0.678 * s[1] + 0.0593 * s[2]).max(1e-6).powf(0.2) * 1000.0 / 203.0;
            s.map(|x| x * g)
        }
        Wide::Pq => e.map(|x| {
            let p = x.powf(1.0 / 78.84375);
            ((p - 0.8359375).max(0.0) / (18.8515625 - 18.6875 * p)).powf(1.0 / 0.1593017578125) * 10000.0 / 203.0
        }),
        Wide::Bt2020 => e.map(|x| x.powf(2.4)),
    };
    let c = [1.6605 * l[0] - 0.5876 * l[1] - 0.0728 * l[2], -0.1246 * l[0] + 1.1329 * l[1] - 0.0083 * l[2], -0.0182 * l[0] - 0.1006 * l[1] + 1.1187 * l[2]].map(|x| x.max(0.0));
    let m = c[0].max(c[1]).max(c[2]);
    let s = if k == Wide::Bt2020 || m <= 0.0 { 1.0 } else { shoulder(m) / m };
    c.map(|x| (x * s).clamp(0.0, 1.0).powf(1.0 / 2.4))
}

pub const NY: usize = 65;
pub const NC: usize = 33;
/// bảng tra dùng chung cho ô xem trước (OpenGL) và lúc xuất, nên hai nơi cùng một màu
pub struct Lut { pub rgb: Vec<[u16; 4]>, yuv: [Vec<[i32; 3]>; 2] }
pub fn lut(k: Wide) -> &'static Lut {
    static L: [OnceLock<Lut>; 3] = [const { OnceLock::new() }; 3];
    L[k as usize].get_or_init(|| {
        let mut rgb = Vec::with_capacity(NY * NC * NC);
        let mut yuv = [Vec::with_capacity(NY * NC * NC), Vec::with_capacity(NY * NC * NC)];
        for v in 0..NC { for u in 0..NC { for y in 0..NY {
            let c = sdr(k, y as f32 / (NY - 1) as f32, u as f32 / (NC - 1) as f32, v as f32 / (NC - 1) as f32);
            rgb.push([(c[0] * 65535.0) as u16, (c[1] * 65535.0) as u16, (c[2] * 65535.0) as u16, 65535]);
            for (o, (kr, kb)) in yuv.iter_mut().zip([(0.299f32, 0.114f32), (0.2126, 0.0722)]) {
                let l = kr * c[0] + (1.0 - kr - kb) * c[1] + kb * c[2];
                o.push([16.0 + 219.0 * l, 128.0 + 224.0 * (c[2] - l) / (2.0 * (1.0 - kb)), 128.0 + 224.0 * (c[0] - l) / (2.0 * (1.0 - kr))].map(|x| (x * 64.0).round() as i32));
            }
        } } }
        Lut { rgb, yuv }
    })
}
/// Khung 10 bit 4:2:0 dải hẹp (P010 hoặc YUV420P10) -> NV12 SDR, cỡ giữ nguyên.
pub fn to_sdr(f: &Frame, k: Wide, m709: bool) -> R<Frame> {
    let (w, h) = (f.w() & !1, f.h() & !1);
    let semi = f.fmt() == AVPixelFormat::AV_PIX_FMT_P010LE;
    let sh = if semi { 6 } else { 0 };
    let tab = &lut(k).yuv[m709 as usize];
    let o = Frame::video(AVPixelFormat::AV_PIX_FMT_NV12, w as i32, h as i32)?;
    let row = |p: usize, y: usize, n: usize| -> &[u16] { unsafe { std::slice::from_raw_parts((*f.0).data[p].add(y * f.stride(p)) as *const u16, n) } };
    const D: [[i32; 4]; 4] = [[0, 32, 8, 40], [48, 16, 56, 24], [12, 44, 4, 36], [60, 28, 52, 20]];
    let (st0, st1) = (o.stride(0), o.stride(1));
    for by in 0..h / 2 {
        let ys = [row(0, by * 2, w), row(0, by * 2 + 1, w)];
        let (cu, cv) = if semi { (row(1, by, w), &[][..]) } else { (row(1, by, w / 2), row(2, by, w / 2)) };
        for bx in 0..w / 2 {
            let (u, v) = if semi { (cu[bx * 2] >> 6, cu[bx * 2 + 1] >> 6) } else { (cu[bx], cv[bx]) };
            let (u, v) = (u.min(1023) as usize, v.min(1023) as usize);
            let (iu, fu, iv, fv) = (u >> 5, (u & 31) as i32, v >> 5, (v & 31) as i32);
            let b = (iv * NC + iu) * NY;
            let cw = [(b, (32 - fu) * (32 - fv)), (b + NY, fu * (32 - fv)), (b + NC * NY, (32 - fu) * fv), (b + NC * NY + NY, fu * fv)];
            let at = |y: i32, c: usize| -> i32 {
                let (i, q) = ((y >> 4) as usize, y & 15);
                cw.iter().map(|(b, k)| (tab[b + i][c] * (16 - q) + tab[b + i + 1][c] * q) * k).sum::<i32>() >> 14
            };
            let mut sum = 0;
            for (dy, line) in ys.iter().enumerate() { for dx in 0..2 {
                let y = ((line[bx * 2 + dx] >> sh).min(1023)) as i32;
                sum += y;
                let d = D[(by * 2 + dy) & 3][(bx * 2 + dx) & 3];
                unsafe { *(*o.0).data[0].add((by * 2 + dy) * st0 + bx * 2 + dx) = ((at(y, 0) + d) >> 6).clamp(0, 255) as u8; }
            } }
            let m = sum / 4;
            for c in 0..2 { unsafe { *(*o.0).data[1].add(by * st1 + bx * 2 + c) = ((at(m, c + 1) + 32) >> 6).clamp(0, 255) as u8; } }
        }
    }
    unsafe {
        (*o.0).color_range = AVColorRange::AVCOL_RANGE_MPEG;
        (*o.0).colorspace = if m709 { AVColorSpace::AVCOL_SPC_BT709 } else { AVColorSpace::AVCOL_SPC_SMPTE170M };
    }
    Ok(o)
}
/// Đổi cỡ về (w, h) rồi đổi màu về SDR.
pub fn scaled_sdr(f: &Frame, k: Wide, w: usize, h: usize, m709: bool, fast: bool, sc: &mut Scaler) -> R<Frame> {
    use AVPixelFormat as P;
    let full = unsafe { (*f.0).color_range } == AVColorRange::AVCOL_RANGE_JPEG;
    if f.w() == w && f.h() == h && !full && [P::AV_PIX_FMT_P010LE, P::AV_PIX_FMT_YUV420P10LE].contains(&f.fmt()) { return to_sdr(f, k, m709); }
    let mut t = Frame::video(P::AV_PIX_FMT_YUV420P10LE, w as i32, h as i32)?;
    sc.run(f, &mut t, if fast { SWS_FAST_BILINEAR } else { SWS_BICUBIC }, 9, 9)?;
    to_sdr(&t, k, m709)
}

#[cfg(test)]
mod tests {
    use super::*;
    const ONE: i32 = 1 << 16;
    #[test]
    fn co_xoay() {
        // khung gốc 3x2:  0 1 2 / 3 4 5
        let s: Vec<u8> = (0..6).collect();
        let go = |m: [i32; 4]| { let t = from_matrix(m); let (w, h) = swap(t, 3, 2); let mut d = vec![9; w * h]; turn_plane(&s, 3, &mut d, w, w, h, t); (w, d) };
        assert_eq!(go([ONE, 0, 0, ONE]), (3, vec![0, 1, 2, 3, 4, 5]));
        assert_eq!(go([0, ONE, -ONE, 0]), (2, vec![3, 0, 4, 1, 5, 2])); // 90 độ theo kim đồng hồ, iPhone cầm dọc
        assert_eq!(go([-ONE, 0, 0, -ONE]), (3, vec![5, 4, 3, 2, 1, 0]));
        assert_eq!(go([0, -ONE, ONE, 0]), (2, vec![2, 5, 1, 4, 0, 3])); // 270 độ
        assert_eq!(go([-ONE, 0, 0, ONE]), (3, vec![2, 1, 0, 5, 4, 3])); // soi gương
        assert_eq!(go([ONE / 50, ONE, -ONE, ONE / 50]), (2, vec![3, 0, 4, 1, 5, 2])); // lệch một chút vẫn là 90 độ
        assert_eq!(from_matrix([0; 4]), 0);
    }
    #[test]
    fn mau_sdr() {
        let g = |k, y10: f32| sdr(k, y10 / 1024.0, 0.5, 0.5);
        for k in [Wide::Hlg, Wide::Pq, Wide::Bt2020] {
            // xám vẫn là xám, đen là đen, sáng dần đều
            let mut last = -1.0;
            for y in (64..=940).step_by(4) { let c = g(k, y as f32); assert!((c[0] - c[1]).abs() < 0.01 && (c[2] - c[1]).abs() < 0.01, "{k:?} {y} {c:?}"); assert!(c[1] >= last - 1e-4); last = c[1]; }
            assert!(g(k, 64.0)[1] < 0.01 && g(k, 940.0)[1] > 0.97, "{k:?}");
        }
        // trắng thường của HLG (75%) phải ra gần trắng, xám 38% ra xám giữa
        let (w, m) = (g(Wide::Hlg, 64.0 + 876.0 * 0.75)[1], g(Wide::Hlg, 64.0 + 876.0 * 0.38)[1]);
        assert!((0.85..0.97).contains(&w) && (0.38..0.48).contains(&m), "{w} {m}");
        // bảng tra và công thức lệch nhau không quá vài mức xám
        let mut f = Frame::video(AVPixelFormat::AV_PIX_FMT_YUV420P10LE, 2, 2).unwrap();
        for (y, u, v) in [(200u16, 512u16, 512u16), (500, 440, 600), (713, 530, 500), (333, 600, 470)] {
            for (p, x) in [(0, y), (1, u), (2, v)] { let n = if p == 0 { 2 } else { 1 }; for r in 0..n { let s = f.stride(p); let d = f.plane_mut(p, n); for c in 0..n { d[r * s + c * 2..][..2].copy_from_slice(&x.to_le_bytes()); } } }
            let o = to_sdr(&f, Wide::Hlg, true).unwrap();
            let c = sdr(Wide::Hlg, y as f32 / 1024.0, u as f32 / 1024.0, v as f32 / 1024.0);
            let l = 16.0 + 219.0 * (0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]);
            assert!((o.plane(0, 2)[0] as f32 - l).abs() <= 2.5, "{} {l}", o.plane(0, 2)[0]);
        }
    }
}
