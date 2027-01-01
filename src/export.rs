//! Xuất video. Chạy trong một tiến trình riêng (cùng file exe, tham số --export) để app không bị treo theo.
//!
//! Luồng 1 đọc và giải mã hình -> luồng 2 đổi NV12 + đè chat (song song) -> luồng 3 mã hóa và ghi file;
//! luồng 4 làm tiếng. Đoạn không có chat, cùng định dạng với file xuất thì chép nguyên gói hình gốc,
//! chỉ mã hóa lại vài khung sát chỗ cắt.
use crate::audio::AudioReader;
use crate::chat::*;
use crate::compose::*;
use crate::encoder::*;
use crate::ff::*;
use crate::mau::*;
use crate::project::*;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::os::raw::{c_int, c_void};
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct JobClip { pub path: String, pub info: MediaInfo, pub keeps: Vec<(i64, i64)>, pub chats: Vec<Chat> }
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Job {
    pub clips: Vec<JobClip>,
    pub out: String,
    pub container: String,
    pub enc: EncCfg,
    pub smart: bool,
    pub audio_kbps: u32,
    /// đường dự phòng nếu bộ mã hóa chính không mở được
    pub fallback: Vec<String>,
}

#[derive(Clone, Copy)]
struct Seg { clip: usize, a: i64, f0: i64, n: i64 }
#[derive(Clone, Copy, Debug)]
enum Unit { Enc { seg: usize, k0: i64, k1: i64 }, Copy { seg: usize, k0: i64, k1: i64, ts0: i64, ts1: i64, pts0: i64 } }

struct Slot { m: Mutex<Option<Result<Option<Arc<Sprite>>, String>>>, cv: Condvar }
impl Slot {
    fn wait(&self) -> R<Option<Arc<Sprite>>> {
        let mut g = self.m.lock().unwrap();
        while g.is_none() { g = self.cv.wait(g).unwrap(); }
        g.clone().unwrap()
    }
}
/// Dựng sẵn khung chat trên nhiều luồng; khung trùng nội dung chỉ dựng một lần.
struct ChatFeed { ix: ChatIndex, offset: i64, recent: VecDeque<(Key, Arc<Slot>)>, tx: Option<SyncSender<(Key, Arc<Slot>)>>, th: Vec<std::thread::JoinHandle<()>>, cap: usize }
#[derive(Clone, Copy)]
struct Geo { ox: i32, oy: i32, dw: usize, dh: usize, cw: usize, ch: usize, op: f32, m709: bool }
impl ChatFeed {
    fn new(c: &Chat, g: Geo) -> R<ChatFeed> {
        let ix = ChatIndex::open(&c.path)?;
        let cpus = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
        let n = if ix.direct { (cpus / 2).clamp(2, 8) } else { 1 };
        let (tx, rx) = sync_channel::<(Key, Arc<Slot>)>(64);
        let rx = Arc::new(Mutex::new(rx));
        let mut th = vec![];
        for _ in 0..n {
            let mut d = ix.decoder(&c.path, if ix.direct { 1 } else { 0 })?;
            let (rx, turn) = (rx.clone(), ix.turn);
            th.push(std::thread::spawn(move || {
                let mut sc = Scaler::new();
                loop {
                    let Ok((k, s)) = ({ let g = rx.lock().unwrap(); g.recv() }) else { return };
                    let r = d.get(k).and_then(|f| frame_to_rgba(&f, &mut sc, false)).map(|r| {
                        let r = r.turned(turn);
                        place(&r, g.ox, g.oy, g.dw, g.dh, g.cw, g.ch, g.op, false).map(|p| Arc::new(Sprite::new(&p, g.cw, g.ch, g.m709)))
                    });
                    *s.m.lock().unwrap() = Some(r);
                    s.cv.notify_all();
                }
            }));
        }
        Ok(ChatFeed { ix, offset: c.offset, recent: VecDeque::new(), tx: Some(tx), th, cap: 48 })
    }
    fn at(&mut self, src_us: i64) -> Option<Arc<Slot>> {
        let k = self.ix.at(src_us - self.offset)?;
        if let Some(i) = self.recent.iter().rposition(|r| r.0 == k) { return Some(self.recent[i].1.clone()); }
        let s = Arc::new(Slot { m: Mutex::new(None), cv: Condvar::new() });
        self.recent.push_back((k, s.clone()));
        while self.recent.len() > self.cap { self.recent.pop_front(); }
        self.tx.as_ref().unwrap().send((k, s.clone())).ok()?;
        Some(s)
    }
}
impl Drop for ChatFeed {
    fn drop(&mut self) { self.tx = None; for t in self.th.drain(..) { let _ = t.join(); } }
}

enum Msg {
    Frame { idx: i64, f: Frame, turn: Turn, rect: [i32; 4], slots: Vec<Arc<Slot>> },
    Ready { idx: i64, f: Frame },
    EndEnc,
    Copy { clip: usize, idx: i64, key: bool, p: Packet },
}

struct Shared { stop: AtomicBool, err: Mutex<Option<String>>, v: AtomicI64, a: AtomicI64, m: Mutex<()>, cv: Condvar, copied: AtomicI64 }
impl Shared {
    fn fail(&self, e: String) {
        let mut g = self.err.lock().unwrap();
        if g.is_none() { *g = Some(e); }
        self.stop.store(true, Ordering::SeqCst);
        self.cv.notify_all();
    }
    fn dead(&self) -> bool { self.stop.load(Ordering::Relaxed) }
    /// chờ tới khi `who` đạt mốc us
    fn wait_for(&self, who: &AtomicI64, us: i64) {
        while who.load(Ordering::Relaxed) < us && !self.dead() {
            let g = self.m.lock().unwrap();
            let _ = self.cv.wait_timeout(g, Duration::from_millis(20));
        }
    }
}

// ---------------------------------------------------------------- NAL
fn split_annexb(d: &[u8]) -> Vec<&[u8]> {
    let mut o = vec![];
    let mut i = 0;
    let mut st = None;
    while i + 3 <= d.len() {
        if d[i] == 0 && d[i + 1] == 0 && d[i + 2] == 1 {
            if let Some(s) = st { let mut e = i; while e > s && d[e - 1] == 0 { e -= 1; } o.push(&d[s..e]); }
            i += 3;
            st = Some(i);
        } else { i += 1; }
    }
    if let Some(s) = st { let mut e = d.len(); while e > s && d[e - 1] == 0 { e -= 1; } if e > s { o.push(&d[s..e]); } }
    o
}
fn push_nal(o: &mut Vec<u8>, n: &[u8]) { o.extend_from_slice(&(n.len() as u32).to_be_bytes()); o.extend_from_slice(n); }
/// SPS/PPS(/VPS) trong avcC / hvcC; None nếu không phải dạng độ dài 4 byte
fn param_sets(x: &[u8], hevc: bool) -> Option<Vec<Vec<u8>>> {
    let mut o = vec![];
    if x.first() != Some(&1) { return None; }
    let mut rd = |p: &mut usize, n: usize| -> Option<()> {
        for _ in 0..n {
            let l = u16::from_be_bytes([*x.get(*p)?, *x.get(*p + 1)?]) as usize;
            o.push(x.get(*p + 2..*p + 2 + l)?.to_vec());
            *p += 2 + l;
        }
        Some(())
    };
    if !hevc {
        if x.len() < 7 || x[4] & 3 != 3 { return None; }
        let mut p = 6;
        rd(&mut p, (x[5] & 31) as usize)?;
        let n = *x.get(p)? as usize;
        p += 1;
        rd(&mut p, n)?;
    } else {
        if x.len() < 23 || x[21] & 3 != 3 { return None; }
        let mut p = 23;
        for _ in 0..x[22] {
            let n = u16::from_be_bytes([*x.get(p + 1)?, *x.get(p + 2)?]) as usize;
            p += 3;
            rd(&mut p, n)?;
        }
    }
    Some(o)
}
fn extradata(i: &Input, s: usize) -> Vec<u8> {
    unsafe { let p = i.par(s); if (*p).extradata.is_null() { vec![] } else { std::slice::from_raw_parts((*p).extradata, (*p).extradata_size as usize).to_vec() } }
}

// ---------------------------------------------------------------- kế hoạch
fn fdur(c: &EncCfg) -> f64 { 1e6 * c.fps.1 as f64 / c.fps.0 as f64 }

fn segments(job: &Job) -> Vec<Seg> {
    let fd = fdur(&job.enc);
    let mut v = vec![];
    let mut f0 = 0;
    for (ci, c) in job.clips.iter().enumerate() {
        for &(a, b) in &c.keeps {
            let n = ((b - a) as f64 / fd).round() as i64;
            if n > 0 { v.push(Seg { clip: ci, a, f0, n }); f0 += n; }
        }
    }
    v
}
/// Khung khóa "sạch" (khung sau nó không chiếu trước nó) gần us nhất; trả (dts, pts tính bằng us)
fn clean_key(i: &mut Input, s: usize, us: i64, forward: bool) -> Option<(i64, i64)> {
    let tb = i.tb(s);
    let st = i.start_us();
    let n = i.index_len(s);
    if n == 0 { return None; }
    let ts = rescale(us + st, US, tb);
    let mut k = i.index_at(s, ts).unwrap_or(0) as i64;
    if forward { k -= 8; } else { k += 8; }
    k = k.clamp(0, n as i64 - 1);
    let mut p = Packet::new();
    let mut tries = 0;
    while k >= 0 && k < n as i64 && tries < 6 {
        let e = i.index(s, k as usize)?;
        if e.key {
            i.seek_ts(s, e.ts).ok()?;
            let mut pts = NOPTS;
            let mut dts = NOPTS;
            let mut clean = true;
            for j in 0..10 {
                loop { if !i.read(&mut p).ok()? { break; } if unsafe { (*p.0).stream_index } as usize == s { break; } }
                if p.data().is_empty() { break; }
                let q = unsafe { (*p.0).pts };
                if j == 0 { if !p.key() { clean = false; break; } pts = q; dts = unsafe { (*p.0).dts }; } else if q < pts { clean = false; break; } else if p.key() { break; }
            }
            if clean && pts != NOPTS {
                let u = rescale(pts, tb, US) - st;
                if (forward && u >= us - 600) || (!forward && u <= us + 600) { return Some((dts, u)); }
            }
            tries += (forward && pts != NOPTS && clean == false) as i32;
        }
        k += if forward { 1 } else { -1 };
    }
    None
}
/// Các quãng trong [a, b) mà khung hình cách đều nhau, dựa vào mục lục của file. File IRL hay rớt mạng
/// nên có chỗ hụt khung: quanh chỗ hụt thì mã hóa lại, còn lại vẫn chép nguyên được.
fn even_runs(i: &Input, s: usize, a: i64, b: i64, fd: f64) -> Vec<(i64, i64)> {
    let (tb, st, n) = (i.tb(s), i.start_us(), i.index_len(s));
    let at = |k: usize| i.index(s, k).map(|e| rescale(e.ts, tb, US) - st);
    let find = |us: i64| i.index_at(s, rescale(us + st, US, tb)).unwrap_or(0);
    let (x, y) = (find(a), (find(b) + 1).min(n));
    let pad = (fd * 16.0) as i64;
    let mut v = vec![];
    let Some(mut t0) = at(x) else { return v };
    let (mut k0, mut from, mut last) = (x, a, t0);
    for k in x + 1..y {
        let Some(t) = at(k) else { break };
        if ((t - t0) as f64 / fd - (k - k0) as f64).abs() > 0.24 {
            v.push((from, last - pad));
            t0 = t; k0 = k; from = t + pad;
        }
        last = t;
    }
    v.push((from, b));
    v.retain(|r| r.1 - r.0 > 2_000_000);
    v
}
fn plan(job: &Job, segs: &[Seg], log: &mut Vec<String>) -> Vec<Unit> {
    let fd = fdur(&job.enc);
    let hevc = job.enc.name.contains("hevc");
    let want = if hevc { "hevc" } else { "h264" };
    let mut ins: HashMap<usize, Option<(Input, usize)>> = HashMap::new();
    let mut u = vec![];
    for (si, s) in segs.iter().enumerate() {
        let c = &job.clips[s.clip];
        let i = &c.info;
        let ok = job.smart && i.vcodec == want && (i.pix == "yuv420p") && i.cfr && i.turn == 0 && i.w as i32 == job.enc.w && i.h as i32 == job.enc.h && (i.fps() - 1e6 / fd).abs() < 0.002;
        let e = ins.entry(s.clip).or_insert_with(|| {
            if !ok { return None; }
            let inp = Input::open(&c.path).ok()?;
            let v = inp.best(AVMediaType::AVMEDIA_TYPE_VIDEO)?;
            param_sets(&extradata(&inp, v), hevc)?;
            inp.only(v);
            Some((inp, v))
        });
        let mut free: Vec<(i64, i64)> = vec![];
        if ok && e.is_some() {
            free.push((s.a, s.a + (s.n as f64 * fd).round() as i64));
            for ch in c.chats.iter().filter(|c| c.on && c.opacity > 0.0) {
                let (x, y) = (ch.offset - fd as i64, ch.offset + ch.info.dur + fd as i64);
                free = free.into_iter().flat_map(|(a, b)| [(a, b.min(x)), (a.max(y), b)]).filter(|r| r.1 - r.0 > 0).collect();
            }
        }
        let mut k = 0i64;
        if let Some((inp, v)) = e.as_mut() {
            for (a, b) in free {
                if b - a < 3_000_000 { continue; }
                for (a, b) in even_runs(inp, *v, a, b, fd) {
                let Some((d1, p1)) = clean_key(inp, *v, a, true) else { continue };
                let Some((ts1, p2)) = clean_key(inp, *v, b, false) else { continue };
                if p2 - p1 < 1_500_000 { continue; }
                let k0 = ((p1 - s.a) as f64 / fd).round() as i64;
                let k1 = k0 + ((p2 - p1) as f64 / fd).round() as i64;
                if k0 < k || k1 > s.n { continue; }
                if k0 > k { u.push(Unit::Enc { seg: si, k0: k, k1: k0 }); }
                u.push(Unit::Copy { seg: si, k0, k1, ts0: d1, ts1, pts0: p1 });
                k = k1;
                }
            }
        }
        if k < s.n { u.push(Unit::Enc { seg: si, k0: k, k1: s.n }); }
    }
    let cp: i64 = u.iter().map(|x| if let Unit::Copy { k0, k1, .. } = x { k1 - k0 } else { 0 }).sum();
    let tot: i64 = segs.iter().map(|s| s.n).sum();
    log.push(format!("copied without re-encoding {:.1}% ({} parts)", cp as f64 * 100.0 / tot.max(1) as f64, u.iter().filter(|x| matches!(x, Unit::Copy { .. })).count()));
    u
}

// ---------------------------------------------------------------- hình
fn fit(w: u32, h: u32, cw: i32, ch: i32) -> [i32; 4] {
    let s = (cw as f64 / w as f64).min(ch as f64 / h as f64);
    let (dw, dh) = (((w as f64 * s / 2.0).round() * 2.0) as i32, ((h as f64 * s / 2.0).round() * 2.0) as i32);
    let (dw, dh) = (dw.min(cw), dh.min(ch));
    [((cw - dw) / 4) * 2, ((ch - dh) / 4) * 2, dw, dh]
}
fn produce(job: &Job, segs: &[Seg], units: &[Unit], tx: &SyncSender<Msg>, sh: &Shared) -> R<()> {
    let fd = fdur(&job.enc);
    let (cw, ch) = (job.enc.w, job.enc.h);
    let mut cur: Option<(usize, VideoReader, Vec<ChatFeed>)> = None;
    let mut cp: Option<(usize, Input, usize)> = None;
    let send = |m: Msg| tx.send(m).map_err(|_| "STOP".to_string());
    for u in units {
        match *u {
            Unit::Enc { seg, k0, k1 } => {
                let s = segs[seg];
                let c = &job.clips[s.clip];
                let rect = fit(c.info.w, c.info.h, cw, ch);
                if cur.as_ref().map(|x| x.0 != s.clip).unwrap_or(true) {
                    cur = None;
                    let mut feeds = vec![];
                    for x in c.chats.iter().filter(|x| x.on && x.opacity > 0.0) {
                        let dw = (x.w * rect[2] as f64).round().max(2.0);
                        let dh = (dw * x.info.h as f64 / x.info.w as f64).round().max(2.0);
                        feeds.push(ChatFeed::new(x, Geo {
                            ox: rect[0] + (x.x * rect[2] as f64).round() as i32, oy: rect[1] + (x.y * rect[3] as f64).round() as i32,
                            dw: dw as usize, dh: dh as usize, cw: cw as usize, ch: ch as usize, op: x.opacity, m709: job.enc.m709,
                        })?);
                    }
                    cur = Some((s.clip, VideoReader::open(&c.path, best_hw(), 0)?, feeds));
                }
                let (_, r, feeds) = cur.as_mut().unwrap();
                let at = |k: i64| s.a + ((k as f64 + 0.5) * fd) as i64;
                let mut now = r.seek_exact(at(k0), |_, _, _| !sh.dead())?.ok_or_else(|| t!("Không đọc được hình tại {}s của {}", format!("{:.1}", at(k0) as f64 / 1e6), file_name(&c.path)))?;
                let mut next = r.next()?;
                let mut ram: Option<Frame> = None;
                for k in k0..k1 {
                    if sh.dead() { return Ok(()); }
                    let t = at(k);
                    while let Some((nt, _)) = &next {
                        if *nt > t { break; }
                        now = next.take().unwrap();
                        ram = None;
                        next = r.next()?;
                    }
                    let f = match &ram { Some(f) => f.clone_ref(), None => { let f = now.1.clone_ref().to_ram()?; ram = Some(f.clone_ref()); f } };
                    let slots = feeds.iter_mut().filter_map(|x| x.at(t)).collect();
                    send(Msg::Frame { idx: s.f0 + k, f, turn: r.turn, rect, slots })?;
                }
                if let Some((nt, f)) = next { r.unread(nt, f); }
                send(Msg::EndEnc)?;
            }
            Unit::Copy { seg, k0, k1, ts0, ts1, pts0 } => {
                let s = segs[seg];
                if cp.as_ref().map(|x| x.0 != s.clip).unwrap_or(true) {
                    let i = Input::open(&job.clips[s.clip].path)?;
                    let v = i.best(AVMediaType::AVMEDIA_TYPE_VIDEO).ok_or(t!("mất luồng hình"))?;
                    i.only(v);
                    cp = Some((s.clip, i, v));
                }
                let (_, i, v) = cp.as_mut().unwrap();
                i.seek_ts(*v, ts0)?;
                let mut p = Packet::new();
                let mut n = 0;
                let mut on = false;
                while i.read(&mut p)? {
                    if sh.dead() { return Ok(()); }
                    if unsafe { (*p.0).stream_index } as usize != *v { continue; }
                    let dts = unsafe { (*p.0).dts };
                    if !on { if dts != ts0 { continue; } on = true; }
                    if dts >= ts1 { break; }
                    let us = rescale(unsafe { (*p.0).pts }, i.tb(*v), US) - i.start_us();
                    let k = k0 + ((us - pts0) as f64 / fd).round() as i64;
                    if k < k0 || k >= k1 { return Err(format!("Uneven frame table in {}, KHONGDEU", file_name(&i.path))); }
                    n += 1;
                    let key = p.key();
                    send(Msg::Copy { clip: s.clip, idx: s.f0 + k, key, p: p.take() })?;
                }
                if n != k1 - k0 { return Err(format!("Copied {n} frames instead of {}; KHONGDEU", k1 - k0)); }
                sh.copied.fetch_add(n, Ordering::Relaxed);
            }
        }
    }
    Ok(())
}

/// Đổi khung gốc về NV12 đúng chiều và đúng màu, đặt vào `rect` của khung xuất, phần thừa là viền đen.
fn to_nv12(src: &Frame, turn: Turn, rect: [i32; 4], cw: i32, ch: i32, m709: bool, sc: &mut Scaler) -> R<Frame> {
    use AVPixelFormat as P;
    let mut o = Frame::video(P::AV_PIX_FMT_NV12, cw, ch)?;
    let (w, h) = (cw as usize, ch as usize);
    let cs = matrix_of(src);
    let full = unsafe { (*src.0).color_range } == AVColorRange::AVCOL_RANGE_JPEG;
    let wide = wide_of(src);
    let same = turn == 0 && wide.is_none() && rect == [0, 0, cw, ch] && src.w() == w && src.h() == h && (cs == 1) == m709 && !full;
    if same && src.fmt() == P::AV_PIX_FMT_NV12 {
        for (p, n) in [(0, h), (1, h / 2)] {
            let (a, sa, sb) = (src.plane(p, n), src.stride(p), o.stride(p));
            let b = o.plane_mut(p, n);
            for y in 0..n { b[y * sb..y * sb + w].copy_from_slice(&a[y * sa..y * sa + w]); }
        }
    } else if same && src.fmt() == P::AV_PIX_FMT_YUV420P {
        let (a, sa, sb) = (src.plane(0, h), src.stride(0), o.stride(0));
        let b = o.plane_mut(0, h);
        for y in 0..h { b[y * sb..y * sb + w].copy_from_slice(&a[y * sa..y * sa + w]); }
        let (u, su, v, sv, sb) = (src.plane(1, h / 2), src.stride(1), src.plane(2, h / 2), src.stride(2), o.stride(1));
        let b = o.plane_mut(1, h / 2);
        for y in 0..h / 2 {
            for ((d, u), v) in b[y * sb..y * sb + w].chunks_exact_mut(2).zip(&u[y * su..y * su + w / 2]).zip(&v[y * sv..y * sv + w / 2]) { d[0] = *u; d[1] = *v; }
        }
    } else {
        let (rw, rh) = (rect[2] as usize, rect[3] as usize);
        let (tw, th) = swap(turn, rw, rh);
        let t = match wide {
            Some(k) => scaled_sdr(src, k, tw, th, m709, false, sc)?,
            None => {
                let mut t = Frame::video(P::AV_PIX_FMT_NV12, tw as i32, th as i32)?;
                let scale = src.w() != tw || src.h() != th;
                sc.run(src, &mut t, if scale { SWS_BICUBIC } else { SWS_POINT }, cs, if m709 { 1 } else { 5 })?;
                t
            }
        };
        o.plane_mut(0, h).fill(16);
        o.plane_mut(1, h / 2).fill(128);
        let (x0, y0) = (rect[0] as usize, rect[1] as usize);
        let (s0, s1) = (o.stride(0), o.stride(1));
        turn_plane(t.plane(0, th), t.stride(0), &mut o.plane_mut(0, h)[y0 * s0 + x0..], s0, rw, rh, turn);
        turn_plane(px::<2>(t.plane(1, th / 2)), t.stride(1) / 2, px_mut::<2>(&mut o.plane_mut(1, h / 2)[y0 / 2 * s1 + x0..]), s1 / 2, rw / 2, rh / 2, turn);
    }
    Ok(o)
}
fn composite(job: &Job, rx: Receiver<Msg>, tx: SyncSender<Msg>, sh: &Shared) -> R<()> {
    let n = rayon::current_num_threads().clamp(2, 12);
    let mut pool: Vec<Mutex<Scaler>> = vec![];
    for _ in 0..n { pool.push(Mutex::new(Scaler::new())); }
    let mut end = false;
    while !end && !sh.dead() {
        let mut batch = vec![];
        match rx.recv() { Ok(m) => batch.push(m), Err(_) => break }
        while batch.len() < n { match rx.try_recv() { Ok(m) => batch.push(m), Err(std::sync::mpsc::TryRecvError::Empty) => break, Err(_) => { end = true; break; } } }
        let out: Vec<R<Msg>> = batch.into_par_iter().enumerate().map(|(i, m)| match m {
            Msg::Frame { idx, f, turn, rect, slots } => {
                let mut o = to_nv12(&f, turn, rect, job.enc.w, job.enc.h, job.enc.m709, &mut pool[i].lock().unwrap())?;
                for s in slots { if let Some(sp) = s.wait()? { sp.blend(&mut o); } }
                unsafe { (*o.0).pts = idx };
                Ok(Msg::Ready { idx, f: o })
            }
            m => Ok(m),
        }).collect();
        for m in out { if tx.send(m?).is_err() { return Ok(()); } }
    }
    Ok(())
}

// ---------------------------------------------------------------- ghi file
struct Mux { ctx: *mut AVFormatContext }
unsafe impl Send for Mux {}
const ARATE: i32 = 48000;
struct VideoHead { codec: AVCodecID::Type, extra: Vec<u8>, hev1: bool }
fn open_mux(job: &Job, part: &str, vh: &VideoHead, actx: *const AVCodecContext, frames: i64) -> R<Mux> {
    unsafe {
        let mut ctx = ptr::null_mut();
        let (f, p) = (cs(if job.container == "mov" { "mov" } else { "mp4" }), cs(part));
        chk(avformat_alloc_output_context2(&mut ctx, ptr::null(), f.as_ptr(), p.as_ptr()), t!("tạo file xuất"))?;
        let m = Mux { ctx };
        let v = avformat_new_stream(ctx, ptr::null());
        let q = (*v).codecpar;
        (*q).codec_type = AVMediaType::AVMEDIA_TYPE_VIDEO;
        (*q).codec_id = vh.codec;
        (*q).width = job.enc.w;
        (*q).height = job.enc.h;
        (*q).format = AVPixelFormat::AV_PIX_FMT_YUV420P;
        (*q).color_range = AVColorRange::AVCOL_RANGE_MPEG;
        (*q).color_space = if job.enc.m709 { AVColorSpace::AVCOL_SPC_BT709 } else { AVColorSpace::AVCOL_SPC_SMPTE170M };
        (*q).color_primaries = if job.enc.m709 { AVColorPrimaries::AVCOL_PRI_BT709 } else { AVColorPrimaries::AVCOL_PRI_SMPTE170M };
        (*q).color_trc = if job.enc.m709 { AVColorTransferCharacteristic::AVCOL_TRC_BT709 } else { AVColorTransferCharacteristic::AVCOL_TRC_SMPTE170M };
        (*q).extradata = av_mallocz(vh.extra.len() + 64) as *mut u8;
        ptr::copy_nonoverlapping(vh.extra.as_ptr(), (*q).extradata, vh.extra.len());
        (*q).extradata_size = vh.extra.len() as c_int;
        if vh.codec == AVCodecID::AV_CODEC_ID_HEVC { (*q).codec_tag = u32::from_le_bytes(if vh.hev1 { *b"hev1" } else { *b"hvc1" }); }
        (*v).time_base = AVRational { num: job.enc.fps.1, den: job.enc.fps.0 };
        (*v).avg_frame_rate = AVRational { num: job.enc.fps.0, den: job.enc.fps.1 };
        (*v).sample_aspect_ratio = AVRational { num: 1, den: 1 };
        let a = avformat_new_stream(ctx, ptr::null());
        chk(avcodec_parameters_from_context((*a).codecpar, actx), t!("luồng tiếng"))?;
        (*a).time_base = AVRational { num: 1, den: ARATE };
        chk(avio_open(&mut (*ctx).pb, p.as_ptr(), AVIO_FLAG_WRITE as c_int), t!("tạo file xuất"))?;
        // YouTube khuyên: không dùng edit list, mục lục (moov) nằm đầu file. Chừa sẵn chỗ để khỏi ghi lại cả file.
        let secs = frames as f64 * job.enc.fps.1 as f64 / job.enc.fps.0 as f64;
        let room = 96_000 + frames * 36 + (secs * ARATE as f64 / 1024.0 * 28.0) as i64;
        set_opt((*ctx).priv_data, "moov_size", &room.min(1_900_000_000).to_string());
        set_opt((*ctx).priv_data, "use_editlist", "0");
        chk(avformat_write_header(ctx, ptr::null_mut()), t!("ghi đầu file"))?;
        Ok(m)
    }
}
impl Mux {
    fn write(&self, p: &mut Packet, stream: usize, tb: AVRational) -> R<()> {
        unsafe {
            let s = *(*self.ctx).streams.add(stream);
            (*p.0).stream_index = stream as c_int;
            av_packet_rescale_ts(p.0, tb, (*s).time_base);
            (*p.0).pos = -1;
            chk(av_interleaved_write_frame(self.ctx, p.0), t!("ghi file (ổ đĩa đầy?)")).map(|_| ())
        }
    }
    fn finish(self) -> R<()> {
        unsafe {
            chk(av_write_trailer(self.ctx), t!("ghi cuối file"))?;
            chk(avio_closep(&mut (*self.ctx).pb), t!("đóng file")).map(|_| ())
        }
    }
}
impl Drop for Mux {
    fn drop(&mut self) { unsafe { if !(*self.ctx).pb.is_null() { avio_closep(&mut (*self.ctx).pb); } avformat_free_context(self.ctx) } }
}

struct AudioEnc { ctx: *mut AVCodecContext }
unsafe impl Send for AudioEnc {}
unsafe impl Sync for AudioEnc {}
impl Drop for AudioEnc { fn drop(&mut self) { unsafe { avcodec_free_context(&mut self.ctx) } } }
fn open_audio(kbps: u32) -> R<AudioEnc> {
    unsafe {
        let c = avcodec_find_encoder(AVCodecID::AV_CODEC_ID_AAC);
        let ctx = avcodec_alloc_context3(c);
        let a = AudioEnc { ctx };
        (*ctx).sample_fmt = AVSampleFormat::AV_SAMPLE_FMT_FLTP;
        (*ctx).sample_rate = ARATE;
        av_channel_layout_default(&mut (*ctx).ch_layout, 2);
        (*ctx).bit_rate = kbps as i64 * 1000;
        (*ctx).time_base = AVRational { num: 1, den: ARATE };
        (*ctx).flags |= AV_CODEC_FLAG_GLOBAL_HEADER as c_int;
        set_opt((*ctx).priv_data as *mut c_void, "aac_coder", "fast");
        chk(avcodec_open2(ctx, c, ptr::null_mut()), t!("mở bộ mã hóa tiếng"))?;
        Ok(a)
    }
}

type MuxCell = Mutex<Option<Mux>>;
type Coded = Vec<(i64, Packet)>;
struct AJob { pcm: Vec<f32>, pts: i64, keep: (i64, i64), last: bool, tx: std::sync::mpsc::Sender<R<Coded>> }
/// Mã hóa AAC chỉ chạy trên một nhân, buổi 12 tiếng sẽ phải chờ tiếng. Nên chia thành khúc 40 giây cho nhiều nhân;
/// mỗi khúc làm dư vài khung ở hai đầu rồi bỏ phần dư, để chỗ nối giữa các khúc liền như mã hóa một mạch.
const ACHUNK: usize = 1875 * 1024;
const APRE: usize = 12 * 1024;
const APOST: usize = 4 * 1024;
fn encode_chunk(kbps: u32, j: &AJob) -> R<Coded> {
    let enc = open_audio(kbps)?;
    let mut out = vec![];
    let mut pull = |end: bool| -> R<()> {
        loop {
            let p = Packet::new();
            let r = unsafe { avcodec_receive_packet(enc.ctx, p.0) };
            if r == EAGAIN || r == EOF { return Ok(()); }
            chk(r, t!("mã hóa tiếng"))?;
            let t = unsafe { (*p.0).pts };
            if t >= j.keep.0 && (t < j.keep.1 || j.last) { out.push((t, p)); }
            let _ = end;
        }
    };
    for (i, b) in j.pcm.chunks(2048).enumerate() {
        let n = b.len() / 2;
        let f = Frame::new();
        unsafe {
            (*f.0).format = AVSampleFormat::AV_SAMPLE_FMT_FLTP;
            (*f.0).nb_samples = n as c_int;
            (*f.0).sample_rate = ARATE;
            av_channel_layout_default(&mut (*f.0).ch_layout, 2);
            chk(av_frame_get_buffer(f.0, 0), t!("bộ nhớ tiếng"))?;
            let (l, r) = ((*f.0).data[0] as *mut f32, (*f.0).data[1] as *mut f32);
            for k in 0..n { *l.add(k) = b[k * 2]; *r.add(k) = b[k * 2 + 1]; }
            (*f.0).pts = j.pts + i as i64 * 1024;
            chk(avcodec_send_frame(enc.ctx, f.0), t!("mã hóa tiếng"))?;
        }
        pull(false)?;
    }
    unsafe { avcodec_send_frame(enc.ctx, ptr::null()) };
    pull(true)?;
    Ok(out)
}
fn audio_thread(job: &Job, segs: &[Seg], mux: &MuxCell, sh: &Shared, delay: i64) -> R<()> {
    let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(2, 8);
    let (jt, jr) = sync_channel::<AJob>(1);
    let jr = Mutex::new(jr);
    let (ot, or) = sync_channel::<std::sync::mpsc::Receiver<R<Coded>>>(n + 1);
    std::thread::scope(|sc| {
        for _ in 0..n {
            let jr = &jr;
            sc.spawn(move || loop {
                let Ok(j) = ({ let g = jr.lock().unwrap(); g.recv() }) else { return };
                let _ = j.tx.send(if sh.dead() { Ok(vec![]) } else { encode_chunk(job.audio_kbps, &j) });
            });
        }
        let w = sc.spawn(move || -> R<()> {
            while let Ok(r) = or.recv() {
                for (pts, mut p) in r.recv().map_err(|_| "STOP".to_string())?? {
                    let us = pts * 1_000_000 / ARATE as i64;
                    // đừng chạy quá xa hình, kẻo phải giữ nhiều dữ liệu trong RAM
                    sh.wait_for(&sh.v, us - 5_000_000);
                    loop {
                        if sh.dead() { return Ok(()); }
                        let g = mux.lock().unwrap();
                        if let Some(m) = g.as_ref() { m.write(&mut p, 1, AVRational { num: 1, den: ARATE })?; break; }
                        drop(g);
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    sh.a.store(us, Ordering::Relaxed);
                    sh.cv.notify_all();
                }
            }
            sh.a.store(i64::MAX, Ordering::Relaxed);
            sh.cv.notify_all();
            Ok(())
        });
        let made = audio_source(job, segs, sh, delay, jt, ot);
        let wrote = w.join().unwrap_or_else(|_| Err(t!("lỗi khi ghi tiếng").into()));
        if let Err(e) = &wrote { sh.fail(e.clone()); }
        made.and(wrote)
    })
}
/// đọc tiếng theo danh sách đoạn, cắt thành khúc và giao cho các nhân
fn audio_source(job: &Job, segs: &[Seg], sh: &Shared, delay: i64, jt: SyncSender<AJob>, ot: SyncSender<std::sync::mpsc::Receiver<R<Coded>>>) -> R<()> {
    let fd = fdur(&job.enc);
    let mut cum = 0i64; // khung hình đã qua -> mốc mẫu tuyệt đối, để tiếng không trôi so với hình
    let sample = |f: i64| (f as f64 * fd * ARATE as f64 / 1e6).round() as i64;
    // Không dùng edit list thì mọi luồng phải bắt đầu ở 0. Hình bắt đầu trễ `delay` khung (vì có B-frame),
    // nên chèn đúng bấy nhiêu im lặng vào đầu tiếng (trừ 1024 mẫu mồi của AAC) để hình và tiếng khớp nhau.
    let lead = (sample(delay) - 1024).max(0);
    let mut buf: Vec<f32> = vec![0.0; lead as usize * 2];
    let mut b0 = -lead; // vị trí mẫu của buf[0]
    let mut start = -lead; // đầu khúc sắp giao
    let mut push = |v: &[f32], end: bool| -> R<()> {
        buf.extend_from_slice(v);
        loop {
            let have = (buf.len() / 2) as i64 + b0;
            let stop = start + ACHUNK as i64;
            let last = end && have <= stop + APOST as i64;
            if !last && have < stop + APOST as i64 { return Ok(()); }
            let to = if last { have } else { stop + APOST as i64 };
            let (tx, rx) = std::sync::mpsc::channel();
            // gói của AAC mang nhãn sớm hơn 1024 mẫu so với đầu vào
            let first = b0 == start;
            let j = AJob { pcm: buf[..(to - b0) as usize * 2].to_vec(), pts: b0, keep: (if first { i64::MIN } else { start - 1024 }, stop - 1024), last, tx };
            ot.send(rx).map_err(|_| "STOP".to_string())?;
            jt.send(j).map_err(|_| "STOP".to_string())?;
            if last { return Ok(()); }
            start = stop;
            let nb = start - APRE as i64;
            buf.drain(..(nb - b0) as usize * 2);
            b0 = nb;
        }
    };
    for (ci, c) in job.clips.iter().enumerate() {
        let mine: Vec<&Seg> = segs.iter().filter(|s| s.clip == ci).collect();
        if mine.is_empty() { continue; }
        let frames: i64 = mine.iter().map(|s| s.n).sum();
        let (s0, s1) = (sample(cum), sample(cum + frames));
        cum += frames;
        let mut left = s1 - s0;
        if c.info.ach > 0 {
            let mut r = AudioReader::open(&c.path, ARATE, 2)?;
            r.start(mine.iter().map(|s| (s.a, s.a + (s.n as f64 * fd).round() as i64)).collect());
            while let Some(mut v) = r.next()? {
                if sh.dead() { return Ok(()); }
                v.truncate(left.max(0) as usize * 2);
                left -= v.len() as i64 / 2;
                push(&v, false)?;
            }
        }
        while left > 0 {
            if sh.dead() { return Ok(()); }
            let n = left.min(48000);
            push(&vec![0.0; n as usize * 2], false)?;
            left -= n;
        }
    }
    push(&[], true)
}

struct VideoOut<'a> { job: &'a Job, mux: &'a MuxCell, sh: &'a Shared, part: &'a str, aenc: &'a AudioEnc, mixed: bool, delay: i64, count: i64, frames: i64, sets: Vec<Option<Vec<Vec<u8>>>>, src_extra: Option<Vec<u8>>, hevc: bool }
impl VideoOut<'_> {
    fn head(&mut self, enc_extra: Option<&[u8]>) -> R<()> {
        if self.mux.lock().unwrap().is_some() { return Ok(()); }
        let codec = if self.hevc { AVCodecID::AV_CODEC_ID_HEVC } else { AVCodecID::AV_CODEC_ID_H264 };
        let extra = if self.mixed { self.src_extra.clone().ok_or(t!("thiếu thông tin luồng gốc"))? } else { enc_extra.unwrap_or_default().to_vec() };
        let m = open_mux(self.job, self.part, &VideoHead { codec, extra, hev1: self.mixed && self.hevc }, self.aenc.ctx, self.frames)?;
        *self.mux.lock().unwrap() = Some(m);
        Ok(())
    }
    fn write(&mut self, mut p: Packet, pts: i64, key: bool) -> R<()> {
        let fd = fdur(&self.job.enc);
        unsafe {
            (*p.0).pts = pts;
            (*p.0).dts = (self.count - self.delay).min(pts);
            (*p.0).duration = 1;
            (*p.0).flags = if key { AV_PKT_FLAG_KEY as c_int } else { 0 };
        }
        self.count += 1;
        let us = (self.count as f64 * fd) as i64;
        self.sh.wait_for(&self.sh.a, us - 4_000_000);
        if self.sh.dead() { return Ok(()); }
        let tb = AVRational { num: self.job.enc.fps.1, den: self.job.enc.fps.0 };
        self.mux.lock().unwrap().as_ref().unwrap().write(&mut p, 0, tb)?;
        self.sh.v.store(us, Ordering::Relaxed);
        self.sh.cv.notify_all();
        Ok(())
    }
    fn encoded(&mut self, v: Vec<EncPkt>, extra: &[u8]) -> R<()> {
        for e in v {
            self.head(Some(extra))?;
            let p = if self.mixed {
                let mut o = Vec::with_capacity(e.data.data().len() + 128);
                if e.key { for n in split_annexb(extra) { push_nal(&mut o, n); } }
                for n in split_annexb(e.data.data()) { push_nal(&mut o, n); }
                Packet::from_bytes(&o)?
            } else { e.data };
            self.write(p, e.pts, e.key)?;
        }
        Ok(())
    }
}
fn video_thread(o: &mut VideoOut, rx: Receiver<Msg>, names: &[String], used: &Mutex<String>) -> R<()> {
    let mut enc: Option<Encoder> = None;
    let mut extra = vec![];
    while let Ok(m) = rx.recv() {
        if o.sh.dead() { return Ok(()); }
        match m {
            Msg::Ready { idx: _, f } => {
                if enc.is_none() {
                    let mut last = String::new();
                    for n in names {
                        let mut c = o.job.enc.clone();
                        c.name = n.clone();
                        match Encoder::open(&c) { Ok(e) => { *used.lock().unwrap() = n.clone(); enc = Some(e); break; } Err(e) => { crate::nhatky::log(&format!("Cannot open {n}: {e}\n{}", crate::nhatky::ff_lines())); last = e } }
                    }
                    let Some(e) = enc.as_ref() else { return Err(t!("Không mở được bộ mã hóa nào: {}", last)) };
                    extra = e.extradata();
                }
                let e = enc.as_mut().unwrap();
                let mut v = vec![];
                e.send(Some(&f), &mut v)?;
                if extra.is_empty() { extra = e.extradata(); }
                o.encoded(v, &extra)?;
            }
            Msg::EndEnc => {
                // chế độ chỉ mã hóa: dùng một bộ mã hóa liền mạch cho cả video
                if o.mixed { finish(o, &mut enc, &mut extra)?; }
            }
            Msg::Copy { clip, idx, key, p } => {
                o.head(None)?;
                let p = if key {
                    let mut b = Vec::with_capacity(p.data().len() + 256);
                    for n in o.sets[clip].as_ref().ok_or(t!("thiếu SPS/PPS"))? { push_nal(&mut b, n); }
                    b.extend_from_slice(p.data());
                    Packet::from_bytes(&b)?
                } else { p };
                o.write(p, idx, key)?;
            }
            Msg::Frame { .. } => unreachable!(),
        }
    }
    if o.sh.dead() { return Ok(()); }
    finish(o, &mut enc, &mut extra)?;
    o.sh.v.store(i64::MAX, Ordering::Relaxed);
    o.sh.cv.notify_all();
    Ok(())
}
fn finish(o: &mut VideoOut, enc: &mut Option<Encoder>, extra: &mut Vec<u8>) -> R<()> {
    let Some(mut e) = enc.take() else { return Ok(()) };
    let mut v = vec![];
    e.send(None, &mut v)?;
    if extra.is_empty() { *extra = e.extradata(); }
    o.encoded(v, extra)?;
    extra.clear();
    Ok(())
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Progress { pub p: f64, pub fps: f64, pub speed: f64, pub eta: f64, pub encoder: String, pub decode: String, pub copied: f64, pub done: bool, pub err: Option<String>, pub note: String, pub mb: f64, pub secs: f64 }

pub fn run(job: &Job, report: impl Fn(&Progress) + Sync) -> R<Progress> {
    let t0 = Instant::now();
    let segs = segments(job);
    let frames: i64 = segs.iter().map(|s| s.n).sum();
    if frames == 0 { return Err(t!("Không còn đoạn nào để xuất").into()); }
    let mut log = vec![];
    let units = plan(job, &segs, &mut log);
    let mixed = units.iter().any(|u| matches!(u, Unit::Copy { .. }));
    let hevc = job.enc.name.contains("hevc");
    let mut delay = 2i64;
    let mut sets = vec![];
    let mut src_extra = None;
    for (ci, c) in job.clips.iter().enumerate() {
        let used = units.iter().any(|u| matches!(u, Unit::Copy { seg, .. } if segs[*seg].clip == ci));
        if !used { sets.push(None); continue; }
        let i = Input::open(&c.path)?;
        let v = i.best(AVMediaType::AVMEDIA_TYPE_VIDEO).ok_or(t!("mất luồng hình"))?;
        let x = extradata(&i, v);
        delay = delay.max(unsafe { (*i.par(v)).video_delay } as i64);
        sets.push(param_sets(&x, hevc));
        if src_extra.is_none() { src_extra = Some(x); }
    }
    // tối thiểu dài hơn đoạn mồi 1024 mẫu của AAC
    delay = delay.max((1024.0 * 1e6 / ARATE as f64 / fdur(&job.enc)).ceil() as i64);
    let part = format!("{}.dang-xuat", job.out);
    let sh = Shared { stop: false.into(), err: Mutex::new(None), v: 0.into(), a: 0.into(), m: Mutex::new(()), cv: Condvar::new(), copied: 0.into() };
    let mux: MuxCell = Mutex::new(None);
    let aenc = open_audio(job.audio_kbps)?;
    let mut names = vec![job.enc.name.clone()];
    names.extend(job.fallback.iter().filter(|n| **n != job.enc.name && n.contains("hevc") == hevc).cloned());
    let used = Mutex::new(String::new());
    let fd = fdur(&job.enc);
    let total_us = (frames as f64 * fd) as i64;
    let fin = AtomicBool::new(false);
    let state = |done: bool| {
        let v = sh.v.load(Ordering::Relaxed).min(total_us);
        let s = t0.elapsed().as_secs_f64();
        let p = v as f64 / total_us as f64;
        let mb = std::fs::metadata(if done { &job.out } else { &part }).map(|m| m.len() as f64 / 1e6).unwrap_or(0.0);
        Progress { p: if done { 1.0 } else { p.min(0.999) }, fps: v as f64 / fd / s, speed: v as f64 / 1e6 / s, eta: if p > 0.001 { s / p - s } else { -1.0 }, encoder: used.lock().unwrap().clone(), decode: best_hw().name().into(), copied: sh.copied.load(Ordering::Relaxed) as f64 / frames as f64, done, err: None, note: log.join("; "), mb, secs: s }
    };
    std::thread::scope(|sc| {
        let (t1, r1) = sync_channel::<Msg>(12);
        let (t2, r2) = sync_channel::<Msg>(12);
        let (sh, segs, units, mux, aenc, fin, state, report) = (&sh, &segs, &units, &mux, &aenc, &fin, &state, &report);
        sc.spawn(move || { while !fin.load(Ordering::Relaxed) { std::thread::sleep(Duration::from_millis(400)); if !fin.load(Ordering::Relaxed) { report(&state(false)); } } });
        let g = |r: R<()>| if let Err(e) = r { if e != "STOP" { sh.fail(e) } };
        let mut hs = vec![];
        hs.push(sc.spawn(move || g(produce(job, segs, units, &t1, sh))));
        hs.push(sc.spawn(move || g(composite(job, r1, t2, sh))));
        hs.push(sc.spawn(move || g(audio_thread(job, segs, mux, sh, delay))));
        let mut vo = VideoOut { job, mux, sh, part: &part, aenc, mixed, delay, count: 0, frames, sets, src_extra, hevc };
        let (names, used) = (&names, &used);
        hs.push(sc.spawn(move || g(video_thread(&mut vo, r2, names, used))));
        for h in hs { if h.join().is_err() { sh.fail(t!("lỗi trong lúc xuất").into()); } }
        fin.store(true, Ordering::Relaxed);
    });
    let m = mux.lock().unwrap().take();
    if let Some(e) = sh.err.lock().unwrap().take() { drop(m); let _ = std::fs::remove_file(&part); return Err(e); }
    m.ok_or(t!("không ghi được khung nào"))?.finish()?;
    if std::path::Path::new(&job.out).exists() { std::fs::remove_file(&job.out).map_err(|_| t!("File cũ đang được mở ở app khác, không thay được").to_string())?; }
    std::fs::rename(&part, &job.out).map_err(|e| t!("Không đổi tên được file xuất: {}", e))?;
    Ok(state(true))
}

/// chạy từ dòng lệnh: --export việc.json, in tiến độ từng dòng JSON
pub fn cli(path: &str) -> i32 {
    let r = std::fs::read_to_string(path).map_err(|e| e.to_string()).and_then(|t| serde_json::from_str::<Job>(&t).map_err(|e| e.to_string()));
    let line = |p: &Progress| { use std::io::Write; let mut o = std::io::stdout().lock(); let _ = writeln!(o, "{}", serde_json::to_string(p).unwrap()); let _ = o.flush(); };
    let go = |mut j: Job| match run(&j, line) {
        // bảng khung của file gốc lộn xộn: bỏ cách chép nguyên, mã hóa lại hết
        Err(e) if j.smart && e.contains("KHONGDEU") => { crate::nhatky::log(&format!("{e}. Re-encoding everything.")); j.smart = false; run(&j, line) }
        r => r,
    };
    match r.and_then(go) {
        Ok(p) => { line(&p); 0 }
        Err(e) => {
            crate::nhatky::log(&format!("Export error: {e}\n{}", crate::nhatky::ff_lines()));
            let e = if e.contains("No space left") { t!("Ổ đĩa đầy giữa chừng, không ghi tiếp được.").into() } else { e };
            line(&Progress { err: Some(e), ..Default::default() });
            1
        }
    }
}
