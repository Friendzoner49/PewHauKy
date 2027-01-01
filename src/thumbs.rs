//! Ảnh nhỏ cho dải phim. Chỉ đọc quanh chỗ đang nhìn, không đọc cả file.
use crate::ff::*;
use crate::mau::*;
use std::collections::BTreeMap;
use std::sync::{Arc, Condvar, Mutex};

/// chiều cao ảnh của dải phim, và của ảnh hiện khi rê chuột trên thanh thời gian
pub const TH: usize = 90;
pub const TH_BIG: usize = 216;
#[derive(Clone)]
pub struct Thumb { pub w: usize, pub h: usize, pub px: Arc<Vec<u8>>, pub exact: bool, pub ver: u64 }

fn make(f: &Frame, sc: &mut Scaler, th: usize, turn: Turn) -> R<(usize, usize, Vec<u8>)> {
    let (fw, fh) = swap(turn, f.w(), f.h());
    let w = (((th * fw) as f64 / fh as f64 / 2.0).round() as usize * 2).max(2);
    // thu nhỏ trước rồi mới xoay, nên xoay gần như không tốn gì
    let (sw, sh) = swap(turn, w, th);
    let mut o = Frame::video(AVPixelFormat::AV_PIX_FMT_RGBA, sw as i32, sh as i32)?;
    match wide_of(f) {
        Some(k) => { let t = scaled_sdr(f, k, sw, sh, true, true, sc)?; Scaler::new().run(&t, &mut o, SWS_FAST_BILINEAR, 1, 1)?; }
        None => sc.run(f, &mut o, SWS_FAST_BILINEAR, matrix_of(f), 1)?,
    }
    let mut px_ = vec![255u8; w * th * 4];
    turn_plane(px::<4>(o.plane(0, sh)), o.stride(0) / 4, px_mut::<4>(&mut px_), w, w, th, turn);
    Ok((w, th, px_))
}

#[derive(Default)]
struct St { path: Option<String>, gen: u64, want: Vec<i64>, step: i64, map: BTreeMap<i64, (Thumb, u64)>, clock: u64, quit: bool, idle: bool }
struct Sh { m: Mutex<St>, cv: Condvar, wake: Arc<dyn Fn() + Send + Sync>, th: usize, cap: usize }
pub struct Thumbs { s: Arc<Sh> }
const TOL: i64 = 1500;

impl Thumbs {
    /// th: chiều cao ảnh, cap: số ảnh giữ trong bộ nhớ
    pub fn new(wake: Arc<dyn Fn() + Send + Sync>, th: usize, cap: usize) -> Thumbs {
        let s = Arc::new(Sh { m: Default::default(), cv: Condvar::new(), wake, th, cap });
        let a = s.clone();
        std::thread::Builder::new().name("anh nho".into()).spawn(move || run(a)).unwrap();
        Thumbs { s }
    }
    pub fn load(&self, path: Option<String>) {
        let mut g = self.s.m.lock().unwrap();
        g.path = path;
        g.gen += 1;
        g.want.clear();
        g.map.clear();
        self.s.cv.notify_all();
    }
    /// các thời điểm cần ảnh, theo thứ tự ưu tiên; step = khoảng cách giữa hai ảnh
    pub fn want(&self, v: Vec<i64>, step: i64) {
        let mut g = self.s.m.lock().unwrap();
        if g.want == v { return; }
        g.want = v;
        g.step = step;
        g.gen += 1;
        self.s.cv.notify_all();
    }
    /// ảnh ở đúng thời điểm (cho lệch 1,5 ms vì làm tròn), kèm khóa của nó
    pub fn get(&self, us: i64) -> Option<(i64, Thumb)> {
        let mut g = self.s.m.lock().unwrap();
        g.clock += 1;
        let c = g.clock;
        g.map.range_mut(us - TOL..=us + TOL).next().map(|(k, t)| { t.1 = c; (*k, t.0.clone()) })
    }
    /// ảnh gần nhất, lệch không quá tol; dùng tạm khi ảnh đúng chỗ chưa kịp đọc
    pub fn near(&self, us: i64, tol: i64) -> Option<(i64, Thumb)> {
        let g = self.s.m.lock().unwrap();
        g.map.range(us - tol..=us + tol).min_by_key(|(k, _)| (**k - us).abs()).map(|(k, t)| (*k, t.0.clone()))
    }
    pub fn idle(&self) -> bool { self.s.m.lock().unwrap().idle }
}
impl Drop for Thumbs {
    fn drop(&mut self) { self.s.m.lock().unwrap().quit = true; self.s.cv.notify_all(); }
}

fn put(s: &Sh, gen: u64, us: i64, f: Frame, sc: &mut Scaler, exact: bool, turn: Turn) -> R<bool> {
    let ram = f.to_ram()?;
    let (w, h, px) = make(&ram, sc, s.th, turn)?;
    let mut g = s.m.lock().unwrap();
    g.clock += 1;
    let c = g.clock;
    if g.path.is_none() { return Ok(false); }
    let same = g.gen == gen;
    if let Some(k) = g.map.range(us - TOL..=us + TOL).next().map(|x| *x.0) { g.map.remove(&k); }
    g.map.insert(us, (Thumb { w, h, px: Arc::new(px), exact, ver: c }, c));
    if g.map.len() > s.cap {
        let mut a: Vec<u64> = g.map.values().map(|v| v.1).collect();
        a.sort_unstable();
        let cut = a[a.len() - s.cap * 3 / 4];
        g.map.retain(|_, v| v.1 >= cut);
    }
    drop(g);
    (s.wake)();
    Ok(same)
}

fn run(s: Arc<Sh>) {
    let mut rd: Option<(String, VideoReader)> = None;
    let mut sc = Scaler::new();
    let mut done = 0u64;
    loop {
        let (gen, path, want, step);
        {
            let mut g = s.m.lock().unwrap();
            g.idle = true;
            loop {
                if g.quit { return; }
                if g.path.is_none() { rd = None; }
                if g.path.is_some() && g.gen != done && !g.want.is_empty() { break; }
                g = s.cv.wait(g).unwrap();
            }
            g.idle = false;
            gen = g.gen;
            path = g.path.clone().unwrap();
            step = g.step;
            want = g.want.clone();
        }
        done = gen;
        if rd.as_ref().map(|r| r.0 != path).unwrap_or(true) {
            rd = VideoReader::open(&path, best_hw(), 2).ok().map(|r| (path.clone(), r));
        }
        let Some((_, r)) = rd.as_mut() else { continue };
        let _ = work(&s, r, gen, want, step, &mut sc);
    }
}
fn stale(s: &Sh, gen: u64) -> bool { let g = s.m.lock().unwrap(); g.gen != gen || g.quit }
fn has(s: &Sh, us: i64, exact: bool) -> bool { s.m.lock().unwrap().map.range(us - TOL..=us + TOL).next().map(|(_, t)| t.0.exact || !exact).unwrap_or(false) }

fn work(s: &Sh, r: &mut VideoReader, gen: u64, want: Vec<i64>, step: i64, sc: &mut Scaler) -> R<()> {
    // lượt 1: khi ảnh cách xa nhau, lấy khung khóa gần nhất cho hiện ngay
    if step > 700_000 {
        for &t in &want {
            if stale(s, gen) { return Ok(()); }
            if has(s, t, false) { continue; }
            r.seek(t)?;
            if let Some((us, f)) = r.next()? { if !put(s, gen, t, f, sc, (us - t).abs() < 40_000, r.turn)? { return Ok(()); } }
        }
        if step > 20_000_000 { return Ok(()); }
    }
    // lượt 2: đúng khung
    let mut v = want;
    if step <= 700_000 { v.sort_unstable(); }
    let mut i = 0;
    while i < v.len() {
        let t = v[i];
        i += 1;
        if stale(s, gen) { return Ok(()); }
        if has(s, t, true) { continue; }
        let mut dead = false;
        let got = r.seek_exact(t, |_, _, _| { if stale(s, gen) { dead = true; } !dead })?;
        if dead { return Ok(()); }
        if let Some((_, f)) = got { if !put(s, gen, t, f, sc, true, r.turn)? { return Ok(()); } }
    }
    Ok(())
}
