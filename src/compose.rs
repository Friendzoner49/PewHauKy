//! Đè khung chat trong suốt lên khung hình: đổi cỡ (nhân sẵn độ trong suốt), rồi trộn trên NV12 / RGBA.
use crate::ff::*;
use rayon::prelude::*;

/// ảnh RGBA 8 bit, chưa nhân độ trong suốt
#[derive(Clone)]
pub struct Rgba { pub w: usize, pub h: usize, pub px: Vec<u8> }

/// hệ số YUV -> RGB; mặc định của ChatOverlay là BT.601 khi file không ghi ma trận
fn yuv_coef(m601: bool) -> (f32, f32, f32, f32) {
    if m601 { (1.402, 0.344136, 0.714136, 1.772) } else { (1.5748, 0.187324, 0.468124, 1.8556) }
}

pub fn frame_to_rgba(f: &Frame, sc: &mut Scaler, par: bool) -> R<Rgba> {
    use AVPixelFormat as P;
    let (w, h) = (f.w(), f.h());
    let mut px = vec![0u8; w * h * 4];
    let cs = unsafe { (*f.0).colorspace };
    let m601 = cs != AVColorSpace::AVCOL_SPC_BT709;
    let bits = match f.fmt() {
        x if x == P::AV_PIX_FMT_YUVA444P10LE => 10,
        x if x == P::AV_PIX_FMT_YUVA444P12LE => 12,
        x if x == P::AV_PIX_FMT_YUVA444P16LE => 16,
        _ => 0,
    };
    let each = |job: &(dyn Fn(usize, &mut [u8]) + Sync), px: &mut Vec<u8>| {
        if par { px.par_chunks_mut(w * 4 * 16).enumerate().for_each(|(k, c)| for (i, r) in c.chunks_mut(w * 4).enumerate() { job(k * 16 + i, r) }) }
        else { px.chunks_mut(w * 4).enumerate().for_each(|(y, r)| job(y, r)) }
    };
    if bits > 0 {
        let full = unsafe { (*f.0).color_range } == AVColorRange::AVCOL_RANGE_JPEG;
        let max = ((1u32 << bits) - 1) as f32;
        let unit = (1u32 << (bits - 8)) as f32;
        let (y0, ys, cscale) = if full { (0.0, 255.0 / max, 255.0 / max) } else { (16.0 * unit, 255.0 / (219.0 * unit), 255.0 / (224.0 * unit)) };
        let c0 = 128.0 * unit;
        let ascale = 255.0 / max;
        let (rv, gu, gv, bu) = yuv_coef(m601);
        let pl: Vec<(&[u8], usize)> = (0..4).map(|p| (f.plane(p, h), f.stride(p))).collect();
        let row16 = |p: usize, y: usize| -> &[u16] { unsafe { std::slice::from_raw_parts(pl[p].0.as_ptr().add(y * pl[p].1) as *const u16, w) } };
        each(&|y, out| {
            let (ya, ua, va, aa) = (row16(0, y), row16(1, y), row16(2, y), row16(3, y));
            if aa.iter().all(|&a| a == 0) { return; }
            for x in 0..w {
                let a = aa[x] as f32 * ascale;
                let l = (ya[x] as f32 - y0) * ys;
                let u = (ua[x] as f32 - c0) * cscale;
                let v = (va[x] as f32 - c0) * cscale;
                let o = &mut out[x * 4..x * 4 + 4];
                o[0] = (l + rv * v + 0.5).clamp(0.0, 255.0) as u8;
                o[1] = (l - gu * u - gv * v + 0.5).clamp(0.0, 255.0) as u8;
                o[2] = (l + bu * u + 0.5).clamp(0.0, 255.0) as u8;
                o[3] = (a + 0.5) as u8;
            }
        }, &mut px);
    } else if let Some(map) = match f.fmt() {
        x if x == P::AV_PIX_FMT_BGRA => Some([2usize, 1, 0, 3]),
        x if x == P::AV_PIX_FMT_RGBA => Some([0, 1, 2, 3]),
        x if x == P::AV_PIX_FMT_ARGB => Some([1, 2, 3, 0]),
        x if x == P::AV_PIX_FMT_ABGR => Some([3, 2, 1, 0]),
        _ => None,
    } {
        let (d, st) = (f.plane(0, h), f.stride(0));
        each(&|y, out| for (o, s) in out.chunks_exact_mut(4).zip(d[y * st..y * st + w * 4].chunks_exact(4)) {
            for k in 0..4 { o[k] = s[map[k]]; }
        }, &mut px);
    } else {
        let mut o = Frame::video(P::AV_PIX_FMT_RGBA, w as i32, h as i32)?;
        sc.run(f, &mut o, SWS_BILINEAR | SWS_ACCURATE_RND | SWS_FULL_CHR_H_INT, if m601 { 5 } else { 1 }, 5)?;
        let (d, st) = (o.plane(0, h), o.stride(0));
        for y in 0..h { px[y * w * 4..(y + 1) * w * 4].copy_from_slice(&d[y * st..y * st + w * 4]); }
    }
    Ok(Rgba { w, h, px })
}

impl Rgba {
    pub fn turned(self, t: crate::mau::Turn) -> Rgba {
        if t == 0 { return self; }
        use crate::mau::*;
        let (w, h) = swap(t, self.w, self.h);
        let mut o = vec![0u8; self.px.len()];
        turn_plane(px::<4>(&self.px), self.w, px_mut::<4>(&mut o), w, w, h, t);
        Rgba { w, h, px: o }
    }
    /// vùng có nội dung [x0,y0,x1,y1)
    pub fn bbox(&self) -> Option<[usize; 4]> {
        let (mut x0, mut y0, mut x1, mut y1) = (self.w, self.h, 0, 0);
        for y in 0..self.h {
            let r = &self.px[y * self.w * 4..(y + 1) * self.w * 4];
            let Some(a) = r.chunks_exact(4).position(|p| p[3] != 0) else { continue };
            let b = self.w - r.chunks_exact(4).rev().position(|p| p[3] != 0).unwrap();
            x0 = x0.min(a);
            x1 = x1.max(b);
            y0 = y0.min(y);
            y1 = y + 1;
        }
        if x1 > x0 { Some([x0, y0, x1, y1]) } else { None }
    }
}

/// Ảnh đã nhân độ trong suốt, đặt tại (x,y) trên khung hình đích
pub struct Placed { pub x: i32, pub y: i32, pub w: usize, pub h: usize, pub px: Vec<[f32; 4]> }

fn weights(n_src: usize, scale: f64, s0: usize, s1: usize, d0: i32, d1: i32) -> Vec<(usize, Vec<f32>)> {
    // Bicubic (Catmull-Rom); khi thu nhỏ thì nới rộng bộ lọc để không bị răng cưa
    let inv = 1.0 / scale;
    let fs = inv.max(1.0);
    let sup = 2.0 * fs;
    let k = |x: f64| { let x = x.abs(); if x < 1.0 { 1.5 * x * x * x - 2.5 * x * x + 1.0 } else if x < 2.0 { -0.5 * x * x * x + 2.5 * x * x - 4.0 * x + 2.0 } else { 0.0 } };
    let _ = n_src;
    (d0..d1).map(|d| {
        let c = (d as f64 + 0.5) * inv - 0.5;
        let a = ((c - sup).ceil().max(s0 as f64) as usize).min(s1); // điểm nằm hẳn ngoài mép thì không lấy ô nào
        let b = ((c + sup).floor() as i64 + 1).clamp(a as i64, s1 as i64) as usize;
        // tổng trọng số tính cả phần ngoài vùng (coi là trong suốt)
        let mut tot = 0.0;
        let (fa, fb) = ((c - sup).ceil() as i64, (c + sup).floor() as i64);
        for i in fa..=fb { tot += k((i as f64 - c) / fs); }
        (a, (a..b).map(|i| (k((i as f64 - c) / fs) / tot) as f32).collect())
    }).collect()
}

/// src đặt sao cho góc trên trái của cả khung chat nằm ở (ox,oy), cỡ khung chat dw x dh, chỉ giữ phần trong [0,cw)x[0,ch)
pub fn place(src: &Rgba, ox: i32, oy: i32, dw: usize, dh: usize, cw: usize, ch: usize, opacity: f32, par: bool) -> Option<Placed> {
    let bb = src.bbox()?;
    let (sx, sy) = (dw as f64 / src.w as f64, dh as f64 / src.h as f64);
    let pad = 2;
    let dx0 = ((bb[0] as f64 * sx).floor() as i32 - pad).max(-ox);
    let dx1 = ((bb[2] as f64 * sx).ceil() as i32 + pad).min(cw as i32 - ox);
    let dy0 = ((bb[1] as f64 * sy).floor() as i32 - pad).max(-oy);
    let dy1 = ((bb[3] as f64 * sy).ceil() as i32 + pad).min(ch as i32 - oy);
    if dx1 <= dx0 || dy1 <= dy0 { return None; }
    let (w, h) = ((dx1 - dx0) as usize, (dy1 - dy0) as usize);
    let op = opacity.clamp(0.0, 1.0);
    let pre = |p: &[u8]| -> [f32; 4] { let a = p[3] as f32 / 255.0 * op; [p[0] as f32 * a, p[1] as f32 * a, p[2] as f32 * a, a * 255.0] };
    let mut px = vec![[0f32; 4]; w * h];
    let run = |rows: &mut Vec<[f32; 4]>, f: &(dyn Fn(usize, &mut [[f32; 4]]) + Sync)| {
        if par { rows.par_chunks_mut(w).enumerate().for_each(|(y, r)| f(y, r)) } else { rows.chunks_mut(w).enumerate().for_each(|(y, r)| f(y, r)) }
    };
    if dw == src.w && dh == src.h {
        run(&mut px, &|y, r| {
            let sy = dy0 + y as i32;
            if sy < 0 || sy as usize >= src.h { return; }
            for (x, o) in r.iter_mut().enumerate() {
                let sx = dx0 + x as i32;
                if sx < 0 || sx as usize >= src.w { continue; }
                let i = (sy as usize * src.w + sx as usize) * 4;
                *o = pre(&src.px[i..i + 4]);
            }
        });
    } else {
        let wx = weights(src.w, sx, bb[0], bb[2], dx0, dx1);
        let wy = weights(src.h, sy, bb[1], bb[3], dy0, dy1);
        let sh = bb[3] - bb[1];
        let mut mid = vec![[0f32; 4]; w * sh];
        run(&mut mid, &|y, r| {
            let row = &src.px[(bb[1] + y) * src.w * 4..(bb[1] + y + 1) * src.w * 4];
            let line: Vec<[f32; 4]> = row[bb[0] * 4..bb[2] * 4].chunks_exact(4).map(|p| if p[3] == 0 { [0.0; 4] } else { pre(p) }).collect();
            for (o, (a, ws)) in r.iter_mut().zip(&wx) {
                let mut s = [0f32; 4];
                for (q, k) in line[(a - bb[0]).min(line.len())..].iter().zip(ws) { for c in 0..4 { s[c] += q[c] * k; } }
                *o = s;
            }
        });
        run(&mut px, &|y, r| {
            let (a, ws) = &wy[y];
            for (i, k) in ws.iter().enumerate() {
                let m = &mid[(a - bb[1] + i) * w..(a - bb[1] + i + 1) * w];
                for (o, q) in r.iter_mut().zip(m) { for c in 0..4 { o[c] += q[c] * k; } }
            }
            for o in r.iter_mut() {
                o[3] = o[3].clamp(0.0, 255.0);
                for c in 0..3 { o[c] = o[c].clamp(0.0, o[3]); }
            }
        });
    }
    Some(Placed { x: ox + dx0, y: oy + dy0, w, h, px })
}

/// Khung chat đã đổi sang YUV, sẵn sàng trộn vào NV12
pub struct Sprite { pub x: usize, pub y: usize, pub w: usize, pub h: usize, y_: Vec<u8>, ia: Vec<u8>, uv: Vec<u8>, iac: Vec<u8> }

impl Sprite {
    /// toạ độ được nới về số chẵn cho khớp lưới màu 4:2:0
    pub fn new(p: &Placed, cw: usize, ch: usize, m709: bool) -> Sprite {
        let (x0, y0) = ((p.x.max(0) as usize) & !1, (p.y.max(0) as usize) & !1);
        let x1 = ((p.x + p.w as i32) as usize + 1 & !1).min(cw & !1);
        let y1 = ((p.y + p.h as i32) as usize + 1 & !1).min(ch & !1);
        let (w, h) = (x1.saturating_sub(x0), y1.saturating_sub(y0));
        let (kr, kb) = if m709 { (0.2126f32, 0.0722f32) } else { (0.299, 0.114) };
        let kg = 1.0 - kr - kb;
        let (mut y_, mut ia) = (vec![0u8; w * h], vec![255u8; w * h]);
        let (mut uv, mut iac) = (vec![0u8; w * h / 2], vec![255u8; w * h / 2]);
        let mut cr = vec![[0f32; 3]; w / 2]; // u, v, a (đã nhân)
        for y in 0..h {
            if y % 2 == 0 { cr.iter_mut().for_each(|c| *c = [0.0; 3]); }
            let sy = (y0 + y) as i32 - p.y;
            if sy >= 0 && (sy as usize) < p.h {
                let row = &p.px[sy as usize * p.w..(sy as usize + 1) * p.w];
                for (i, q) in row.iter().enumerate() {
                    let x = (p.x + i as i32) as i64 - x0 as i64;
                    if x < 0 || x as usize >= w || q[3] <= 0.0 { continue; }
                    let x = x as usize;
                    let a = q[3] / 255.0;
                    let l = kr * q[0] + kg * q[1] + kb * q[2];
                    y_[y * w + x] = (l * (219.0 / 255.0) + 16.0 * a + 0.5) as u8;
                    ia[y * w + x] = (255.0 - q[3] + 0.5) as u8;
                    let c = &mut cr[x / 2];
                    c[0] += (q[2] - l) / (2.0 * (1.0 - kb)) * (224.0 / 255.0) + 128.0 * a;
                    c[1] += (q[0] - l) / (2.0 * (1.0 - kr)) * (224.0 / 255.0) + 128.0 * a;
                    c[2] += q[3];
                }
            }
            if y % 2 == 1 {
                let r = (y / 2) * w;
                for (i, c) in cr.iter().enumerate() {
                    uv[r + i * 2] = (c[0] / 4.0 + 0.5).clamp(0.0, 255.0) as u8;
                    uv[r + i * 2 + 1] = (c[1] / 4.0 + 0.5).clamp(0.0, 255.0) as u8;
                    let v = (255.0 - c[2] / 4.0 + 0.5).clamp(0.0, 255.0) as u8;
                    iac[r + i * 2] = v;
                    iac[r + i * 2 + 1] = v;
                }
            }
        }
        Sprite { x: x0, y: y0, w, h, y_, ia, uv, iac }
    }
    /// trộn vào khung NV12
    pub fn blend(&self, f: &mut Frame) {
        let (s0, s1, h) = (f.stride(0), f.stride(1), f.h());
        let p0 = f.plane_mut(0, h);
        for y in 0..self.h {
            let o = (self.y + y) * s0 + self.x;
            mix(&mut p0[o..o + self.w], &self.y_[y * self.w..][..self.w], &self.ia[y * self.w..][..self.w]);
        }
        let p1 = f.plane_mut(1, h.div_ceil(2));
        for y in 0..self.h / 2 {
            let o = (self.y / 2 + y) * s1 + self.x;
            mix(&mut p1[o..o + self.w], &self.uv[y * self.w..][..self.w], &self.iac[y * self.w..][..self.w]);
        }
    }
}
#[inline]
fn mix(d: &mut [u8], s: &[u8], ia: &[u8]) {
    for ((d, s), a) in d.iter_mut().zip(s).zip(ia) {
        let t = *d as u16 * *a as u16 + 128;
        *d = s.saturating_add(((t + (t >> 8)) >> 8) as u8);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dat_dung_cho() {
        let mut r = Rgba { w: 40, h: 40, px: vec![0; 6400] };
        for y in 10..30 { for x in 10..30 { r.px[(y * 40 + x) * 4..][..4].copy_from_slice(&[255, 255, 255, 255]); } }
        for (dw, dh) in [(40, 40), (80, 80), (20, 20), (30, 30)] {
            let p = place(&r, 5, 7, dw, dh, 200, 200, 1.0, false).unwrap();
            let s = Sprite::new(&p, 200, 200, true);
            let mut f = Frame::video(AVPixelFormat::AV_PIX_FMT_NV12, 200, 200).unwrap();
            f.plane_mut(0, 200).fill(16);
            f.plane_mut(1, 100).fill(128);
            s.blend(&mut f);
            let st = f.stride(0);
            let k = dw as f64 / 40.0;
            let at = |x: f64, y: f64| f.plane(0, 200)[(y as usize) * st + x as usize];
            assert_eq!(at(5.0 + 20.0 * k, 7.0 + 20.0 * k), 235);
            assert_eq!(at(5.0 + 4.0 * k, 7.0 + 20.0 * k), 16);
            assert_eq!(at(5.0 + 36.0 * k, 7.0 + 20.0 * k), 16);
            // mép: nửa sáng đúng chỗ
            assert!(at(5.0 + 11.6 * k, 7.0 + 20.0 * k) > 200);
        }
    }
    /// chat phủ sát mép file, thu phóng về mọi cỡ và đặt lệch ra ngoài khung đều không được sập
    #[test]
    fn sat_mep() {
        for (w, h) in [(420usize, 560usize), (64, 36), (33, 71)] {
            let r = Rgba { w, h, px: vec![255; w * h * 4] };
            for k in 1..160 {
                let (dw, dh) = ((w * k / 40).max(1), (h * k / 40).max(1));
                for (dw, dh) in [(dw, dh), (dw + 1, dh), (dw, dh + 1)] {
                    for (x, y) in [(0, 0), (-7, 5), (190, 190)] { if let Some(p) = place(&r, x, y, dw, dh, 200, 200, 1.0, false) { assert_eq!(p.px.len(), p.w * p.h); } }
                }
            }
        }
    }
}
