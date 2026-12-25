//! Sóng âm: đọc dần theo từng phút, ưu tiên quanh chỗ đang xem, lưu lại để lần sau mở là có ngay.
use crate::audio::AudioReader;
use crate::project::MediaInfo;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};

/// số mốc mỗi giây
pub const RES: i64 = 200;
const CHUNK: i64 = 60; // giây
#[derive(Default)]
struct St { path: Option<String>, dur: i64, near: i64, gen: u64, peaks: Vec<u8>, sec: Vec<(u8, u8)>, have: Vec<bool>, left: usize, quit: bool, cache: Option<PathBuf>, pause: bool }
struct Sh { m: Mutex<St>, cv: Condvar, wake: Arc<dyn Fn() + Send + Sync> }
pub struct Wave { s: Arc<Sh> }

impl Wave {
    pub fn new(wake: Arc<dyn Fn() + Send + Sync>) -> Wave {
        let s = Arc::new(Sh { m: Default::default(), cv: Condvar::new(), wake });
        let a = s.clone();
        std::thread::Builder::new().name("song am".into()).spawn(move || run(a)).unwrap();
        Wave { s }
    }
    pub fn load(&self, path: Option<&str>, info: Option<&MediaInfo>, dir: Option<PathBuf>) {
        let mut g = self.s.m.lock().unwrap();
        g.gen += 1;
        g.path = None;
        g.peaks.clear();
        g.sec.clear();
        g.have.clear();
        g.left = 0;
        if let (Some(p), Some(i)) = (path, info) {
            if i.ach > 0 {
                g.dur = i.dur;
                let n = (i.dur as i128 * RES as i128 / 1_000_000) as usize + 1;
                let nc = n.div_ceil((CHUNK * RES) as usize);
                g.cache = dir.map(|d| d.join(format!("{:016x}.song", hash(&format!("{p}|{}|{}", i.size, i.mtime)))));
                g.path = Some(p.into());
                if let Some(b) = g.cache.as_ref().and_then(|c| std::fs::read(c).ok()).filter(|b| b.len() == n) {
                    g.sec = b.chunks(RES as usize).map(top_mid).collect();
                    g.peaks = b;
                    g.have = vec![true; nc];
                } else {
                    g.peaks = vec![0; n];
                    g.sec = vec![(0, 0); n.div_ceil(RES as usize)];
                    g.have = vec![false; nc];
                    g.left = nc;
                }
            }
        }
        self.s.cv.notify_all();
    }
    pub fn near(&self, us: i64) { self.s.m.lock().unwrap().near = us; }
    /// tạm nghỉ (khi đang phát hoặc đang xuất) để nhường ổ đĩa
    pub fn pause(&self, p: bool) { let mut g = self.s.m.lock().unwrap(); if g.pause != p { g.pause = p; self.s.cv.notify_all(); } }
    /// n cột liền nhau trong [a,b): (đỉnh, mức trung bình); None nếu chưa đọc tới.
    /// Mỗi cột dài từ 2 giây thì dùng số đã gộp theo giây, để video 12 tiếng vẫn vẽ nhanh.
    pub fn columns(&self, a: f64, b: f64, n: usize) -> Vec<Option<(u8, u8)>> {
        let g = self.s.m.lock().unwrap();
        let (w, big) = ((b - a) / n.max(1) as f64, (b - a) / n.max(1) as f64 >= 2e6);
        let per = if big { 1e6 } else { 1e6 / RES as f64 };
        (0..n).map(|k| {
            let t = a + w * k as f64;
            let len = if big { g.sec.len() } else { g.peaks.len() };
            if t < 0.0 || t >= g.dur as f64 || len == 0 { return None; }
            let i = ((t / per) as usize).min(len - 1);
            let j = (((t + w) / per).ceil() as usize).clamp(i + 1, len);
            if !g.have[((t / 1e6) as usize / CHUNK as usize).min(g.have.len() - 1)] { return None; }
            if big { let v = &g.sec[i..j]; Some((v.iter().map(|x| x.0).max().unwrap_or(0), (v.iter().map(|x| x.1 as u32).sum::<u32>() / v.len() as u32) as u8)) } else { Some(top_mid(&g.peaks[i..j])) }
        }).collect()
    }
    pub fn progress(&self) -> Option<f32> {
        let g = self.s.m.lock().unwrap();
        if g.left == 0 { None } else { Some(1.0 - g.left as f32 / g.have.len().max(1) as f32) }
    }
}
impl Drop for Wave {
    fn drop(&mut self) { self.s.m.lock().unwrap().quit = true; self.s.cv.notify_all(); }
}
pub fn hash(s: &str) -> u64 { s.bytes().fold(0xcbf29ce484222325, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3)) }

fn run(s: Arc<Sh>) {
    let mut rd: Option<(String, AudioReader)> = None;
    loop {
        let (path, k, gen, dur);
        {
            let mut g = s.m.lock().unwrap();
            loop {
                if g.quit { return; }
                if g.path.is_none() { rd = None; }
                if g.path.is_some() && g.left > 0 && !g.pause { break; }
                g = s.cv.wait(g).unwrap();
            }
            path = g.path.clone().unwrap();
            gen = g.gen;
            dur = g.dur;
            let c = (g.near / 1_000_000 / CHUNK).clamp(0, g.have.len() as i64 - 1) as usize;
            // gần chỗ đang xem trước, rồi lan ra hai bên
            k = (0..g.have.len()).filter(|&i| !g.have[i]).min_by_key(|&i| if i >= c { (i - c) * 2 } else { (c - i) * 2 + 1 }).unwrap();
        }
        if rd.as_ref().map(|r| r.0 != path).unwrap_or(true) { rd = AudioReader::open(&path, 8000, 1).ok().map(|r| (path.clone(), r)); }
        let mut out = vec![];
        if let Some((_, r)) = rd.as_mut() {
            let a = k as i64 * CHUNK * 1_000_000;
            r.start(vec![(a, (a + CHUNK * 1_000_000).min(dur))]);
            let per = (8000 / RES) as usize;
            let mut acc: Vec<f32> = vec![];
            while let Ok(Some(v)) = r.next() {
                acc.extend(v);
                let n = acc.len() / per * per;
                out.extend(acc[..n].chunks(per).map(level));
                acc.drain(..n);
                if s.m.lock().unwrap().gen != gen { break; }
            }
            if !acc.is_empty() { out.push(level(&acc)); }
        }
        let mut g = s.m.lock().unwrap();
        if g.gen != gen { continue; }
        let at = k * (CHUNK * RES) as usize;
        let n = out.len().min((CHUNK * RES) as usize).min(g.peaks.len().saturating_sub(at));
        g.peaks[at..at + n].copy_from_slice(&out[..n]);
        let (b0, b1) = (at / RES as usize, (at + n).div_ceil(RES as usize));
        let v: Vec<_> = g.peaks[b0 * RES as usize..at + n].chunks(RES as usize).map(top_mid).collect();
        g.sec[b0..b1].copy_from_slice(&v);
        g.have[k] = true;
        g.left -= 1;
        if g.left == 0 {
            if let Some(c) = g.cache.clone() {
                let b = g.peaks.clone();
                if let Some(d) = c.parent() { let _ = std::fs::create_dir_all(d); }
                let _ = std::fs::write(c, b);
            }
        }
        drop(g);
        (s.wake)();
    }
}
fn top_mid(v: &[u8]) -> (u8, u8) { (v.iter().copied().max().unwrap_or(0), (v.iter().map(|x| *x as u32).sum::<u32>() / v.len().max(1) as u32) as u8) }
/// thang đêxiben: -48 dB..0 dB -> 0..255
fn level(v: &[f32]) -> u8 {
    let p = v.iter().fold(0f32, |m, x| m.max(x.abs())).min(1.0);
    if p < 0.004 { 0 } else { ((20.0 * p.log10() + 48.0) / 48.0 * 255.0).clamp(0.0, 255.0) as u8 }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cot() {
        let w = Wave::new(Arc::new(|| {}));
        assert_eq!(w.columns(0.0, 1e6, 3), vec![None; 3]);
        {
            let mut g = w.s.m.lock().unwrap();
            g.dur = 120_000_000;
            g.peaks = (0..24_001).map(|i| if i / 200 == 30 { 200 } else { 10 }).collect();
            g.sec = g.peaks.clone().chunks(200).map(top_mid).collect();
            g.have = vec![true, false, false];
        }
        // nhìn cả video: cột chứa giây 30 cao hẳn lên, phút chưa đọc để trống
        let v = w.columns(0.0, 120e6, 24);
        assert_eq!((v[5], v[6], v[12]), (Some((10, 10)), Some((200, 48)), None));
        // phóng to: từng 5 ms
        let v = w.columns(29.99e6, 30.01e6, 4);
        assert_eq!(v, vec![Some((10, 10)), Some((10, 10)), Some((200, 200)), Some((200, 200))]);
    }
}
