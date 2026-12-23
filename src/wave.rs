//! Sóng âm: đọc dần theo từng phút, ưu tiên quanh chỗ đang xem, lưu lại để lần sau mở là có ngay.
use crate::audio::AudioReader;
use crate::project::MediaInfo;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};

/// số mốc mỗi giây
pub const RES: i64 = 200;
const CHUNK: i64 = 60; // giây
#[derive(Default)]
struct St { path: Option<String>, dur: i64, near: i64, gen: u64, peaks: Vec<u8>, have: Vec<bool>, left: usize, quit: bool, cache: Option<PathBuf>, pause: bool }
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
                    g.peaks = b;
                    g.have = vec![true; nc];
                } else {
                    g.peaks = vec![0; n];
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
    /// đỉnh sóng lớn nhất trong [a,b); None nếu chưa đọc tới
    pub fn peak(&self, spans: &[(i64, i64)]) -> Vec<Option<u8>> {
        let g = self.s.m.lock().unwrap();
        spans.iter().map(|&(a, b)| {
            if g.peaks.is_empty() || a < 0 || a >= g.dur { return None; }
            let i = (a * RES / 1_000_000) as usize;
            let j = (((b * RES + 999_999) / 1_000_000) as usize).max(i + 1).min(g.peaks.len());
            if i >= j || !g.have[(i / (CHUNK * RES) as usize).min(g.have.len() - 1)] { return None; }
            g.peaks[i..j].iter().max().copied()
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
/// thang đêxiben: -48 dB..0 dB -> 0..255
fn level(v: &[f32]) -> u8 {
    let p = v.iter().fold(0f32, |m, x| m.max(x.abs())).min(1.0);
    if p < 0.004 { 0 } else { ((20.0 * p.log10() + 48.0) / 48.0 * 255.0).clamp(0.0, 255.0) as u8 }
}
