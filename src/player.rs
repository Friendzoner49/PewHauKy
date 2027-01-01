//! Xem trước: tua chính xác từng khung, phát có tiếng, tự nhảy qua vùng cắt.
use crate::audio::*;
use crate::ff::*;
use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

pub struct Pic { pub us: i64, pub dur: i64, pub frame: Frame, pub turn: crate::mau::Turn }
type Wake = Arc<dyn Fn() + Send + Sync>;

#[derive(Default)]
struct St {
    path: Option<String>,
    gen: u64,               // tăng mỗi lần đổi file / tua / phát / dừng
    target: Option<i64>,
    scrub: bool,
    playing: bool,
    plan: Vec<(i64, i64)>,
    speed: f64,
    has_audio: bool,
    queue: VecDeque<(i64, Arc<Pic>)>, // (thời điểm theo đồng hồ phát, khung)
    eof: bool,
    cache: BTreeMap<i64, Arc<Pic>>,
    cur: Option<Arc<Pic>>,
    clock0: Option<Instant>,
    err: Option<String>,
    hw: &'static str,
    quit: bool,
    busy: bool,
    late: u32,
    /// đã hiện khung đầu tiên kể từ lúc bấm phát
    shown: bool,
}
struct Sh { m: Mutex<St>, cv: Condvar, wake: Wake, out: Arc<AudioOut> }
pub struct Player { s: Arc<Sh> }

const TOL: i64 = 600;

impl Player {
    pub fn new(wake: Wake, out: Arc<AudioOut>) -> Player {
        let s = Arc::new(Sh { m: Mutex::new(St { speed: 1.0, hw: "", ..Default::default() }), cv: Condvar::new(), wake, out });
        let a = s.clone();
        std::thread::Builder::new().name("hinh".into()).spawn(move || video_loop(a)).unwrap();
        let a = s.clone();
        std::thread::Builder::new().name("tieng".into()).spawn(move || audio_loop(a)).unwrap();
        Player { s }
    }
    pub fn load(&self, path: Option<String>, has_audio: bool, at: i64) {
        let mut g = self.s.m.lock().unwrap();
        g.path = path;
        g.has_audio = has_audio;
        g.gen += 1;
        g.playing = false;
        g.queue.clear();
        g.cache.clear();
        g.cur = None;
        g.err = None;
        g.target = Some(at);
        self.s.out.reset();
        self.s.cv.notify_all();
    }
    /// tua tới us; scrub = đang kéo chuột, hiện tạm khung khóa gần nhất
    pub fn seek(&self, us: i64, scrub: bool) {
        let mut g = self.s.m.lock().unwrap();
        g.gen += 1;
        g.playing = false;
        g.queue.clear();
        g.scrub = scrub;
        self.s.out.reset();
        if let Some(p) = lookup(&g.cache, us) {
            g.cur = Some(p);
        }
        g.target = Some(us);
        self.s.cv.notify_all();
    }
    pub fn play(&self, plan: Vec<(i64, i64)>, speed: f64) {
        let mut g = self.s.m.lock().unwrap();
        if plan.is_empty() { return; }
        g.gen += 1;
        g.queue.clear();
        g.plan = plan;
        g.speed = speed;
        g.playing = true;
        g.eof = false;
        g.clock0 = None;
        g.target = None;
        g.late = 0;
        g.shown = false;
        self.s.out.reset();
        self.s.cv.notify_all();
    }
    pub fn pause(&self) {
        let mut g = self.s.m.lock().unwrap();
        if !g.playing { return; }
        g.gen += 1;
        g.playing = false;
        g.queue.clear();
        self.s.out.reset();
        // dừng trước khi hình kịp lên thì đứng ở chỗ vừa bấm phát, không về khung cũ
        g.target = if g.shown { g.cur.as_ref().map(|c| c.us) } else { g.plan.first().map(|p| p.0) };
        self.s.cv.notify_all();
    }
    pub fn playing(&self) -> bool { self.s.m.lock().unwrap().playing }
    /// khung đang hiện là của lần phát này, không phải khung cũ còn sót lại sau khi nhảy chỗ
    pub fn started(&self) -> bool { self.s.m.lock().unwrap().shown }
    pub fn busy(&self) -> bool { let g = self.s.m.lock().unwrap(); g.busy || g.target.is_some() }
    pub fn error(&self) -> Option<String> { self.s.m.lock().unwrap().err.clone() }
    pub fn hw(&self) -> &'static str { self.s.m.lock().unwrap().hw }
    /// Lấy khung cần hiện lúc này. Trả thêm true nếu vừa phát hết.
    pub fn tick(&self) -> (Option<Arc<Pic>>, bool) {
        let mut g = self.s.m.lock().unwrap();
        let mut ended = false;
        if g.playing {
            let now = self.clock(&mut g);
            let mut pop = false;
            while let Some((t, _)) = g.queue.front() {
                if *t > now + 2_000 { break; }
                let (_, p) = g.queue.pop_front().unwrap();
                g.cur = Some(p);
                pop = true;
                g.shown = true;
            }
            if pop { self.s.cv.notify_all(); }
            let total: i64 = g.plan.iter().map(|p| p.1 - p.0).sum();
            if g.eof && g.queue.is_empty() && now >= total - 60_000 {
                g.playing = false;
                g.gen += 1;
                self.s.out.reset();
                g.target = g.cur.as_ref().map(|c| c.us);
                ended = true;
                self.s.cv.notify_all();
            }
        }
        (g.cur.clone(), ended)
    }
    fn clock(&self, g: &mut St) -> i64 {
        if g.has_audio {
            (self.s.out.played_s() * g.speed * 1e6) as i64
        } else {
            if g.clock0.is_none() && !g.queue.is_empty() { g.clock0 = Some(Instant::now()); }
            g.clock0.map(|c| (c.elapsed().as_secs_f64() * g.speed * 1e6) as i64).unwrap_or(0)
        }
    }
    pub fn cached(&self, f: &mut dyn FnMut(&Arc<Pic>)) {
        let v: Vec<_> = { let g = self.s.m.lock().unwrap(); g.cache.values().cloned().chain(g.queue.iter().map(|q| q.1.clone())).chain(g.cur.clone()).collect() };
        for p in &v { f(p) }
    }
}
impl Drop for Player {
    fn drop(&mut self) {
        self.s.m.lock().unwrap().quit = true;
        self.s.cv.notify_all();
    }
}
fn lookup(c: &BTreeMap<i64, Arc<Pic>>, us: i64) -> Option<Arc<Pic>> {
    c.range(..=us + TOL).next_back().filter(|(_, p)| us + TOL < p.us + p.dur).map(|(_, p)| p.clone())
}

fn video_loop(s: Arc<Sh>) {
    let mut rd: Option<VideoReader> = None;
    let mut path: Option<String> = None;
    loop {
        // chờ việc
        let (gen, target, scrub, plan, speed);
        {
            let mut g = s.m.lock().unwrap();
            g.busy = false;
            loop {
                if g.quit { return; }
                if g.path != path { break; }
                if g.path.is_some() && (g.target.is_some() || (g.playing && !g.eof)) { break; }
                g = s.cv.wait(g).unwrap();
            }
            gen = g.gen;
            target = g.target;
            scrub = g.scrub;
            speed = g.speed;
            plan = if g.playing { Some(g.plan.clone()) } else { None };
            if g.path != path {
                path = g.path.clone();
                rd = None;
            }
            g.busy = true;
        }
        let Some(p) = &path else { continue };
        if rd.is_none() {
            match VideoReader::open(p, best_hw(), 0) {
                Ok(r) => { s.m.lock().unwrap().hw = r.hw().name(); rd = Some(r); }
                Err(e) => {
                    let mut g = s.m.lock().unwrap();
                    crate::nhatky::log(&format!("Preview cannot open {p}: {e}\n{}", crate::nhatky::ff_lines()));
                    g.err = Some(e);
                    g.target = None;
                    g.playing = false;
                    path = None;
                    g.path = None;
                    drop(g);
                    (s.wake)();
                    continue;
                }
            }
        }
        let r = rd.as_mut().unwrap();
        let res = if let Some(plan) = plan { play_run(&s, r, gen, &plan, speed) } else if let Some(t) = target { seek_run(&s, r, gen, t, scrub) } else { Ok(()) };
        if let Err(e) = res {
            crate::nhatky::log(&format!("Preview error, decoder {}: {e}\n{}", r.hw().name(), crate::nhatky::ff_lines()));
            let mut g = s.m.lock().unwrap();
            if g.gen == gen { g.err = Some(e); g.target = None; g.playing = false; }
            rd = None;
            drop(g);
            (s.wake)();
        }
    }
}

fn stale(s: &Sh, gen: u64) -> bool { let g = s.m.lock().unwrap(); g.gen != gen || g.quit }

fn put_cache(g: &mut St, p: &Arc<Pic>, around: i64) {
    g.cache.insert(p.us, p.clone());
    // khung lớn: giữ khoảng 24 khung quanh vị trí đang xem
    while g.cache.len() > 24 {
        let (a, b) = (*g.cache.keys().next().unwrap(), *g.cache.keys().next_back().unwrap());
        let k = if (a - around).abs() > (b - around).abs() { a } else { b };
        g.cache.remove(&k);
    }
}

fn seek_run(s: &Sh, r: &mut VideoReader, gen: u64, t: i64, scrub: bool) -> R<()> {
    let hit = { let g = s.m.lock().unwrap(); lookup(&g.cache, t) };
    if hit.is_none() {
        let mut shown = false;
        let mut dead = false;
        let got = r.seek_exact(t, |r, us, f| {
            if stale(s, gen) { dead = true; return false; }
            let d = r.dur_of(f);
            let keep = us >= t - d * 12;
            if keep || (scrub && !shown) {
                if let Ok(ram) = f.clone_ref().to_ram() {
                    let p = Arc::new(Pic { us, dur: d, frame: ram, turn: r.turn });
                    let mut g = s.m.lock().unwrap();
                    if g.gen == gen {
                        if keep { put_cache(&mut g, &p, t); }
                        if scrub && !shown { g.cur = Some(p); shown = true; drop(g); (s.wake)(); }
                    }
                }
            }
            true
        })?;
        if dead { return Ok(()); }
        if let Some((us, f)) = got {
            let d = r.dur_of(&f);
            let p = Arc::new(Pic { us, dur: d, frame: f.to_ram()?, turn: r.turn });
            let mut g = s.m.lock().unwrap();
            put_cache(&mut g, &p, t);
            if g.gen == gen { g.cur = Some(p); g.target = None; }
        } else {
            let mut g = s.m.lock().unwrap();
            if g.gen == gen { g.target = None; }
        }
    } else {
        let mut g = s.m.lock().unwrap();
        if g.gen == gen { g.cur = hit; g.target = None; }
    }
    (s.wake)();
    if scrub { return Ok(()); }
    // đọc sẵn vài khung kế tiếp để bước tới không phải chờ
    for _ in 0..6 {
        if stale(s, gen) { return Ok(()); }
        let next = {
            let g = s.m.lock().unwrap();
            let mut n = t;
            while let Some(p) = lookup(&g.cache, n) { n = p.us + p.dur; if n > t + 8 * p.dur { return Ok(()); } }
            n
        };
        if !matches!(r.pos, Some(p) if p <= next + TOL && next - p < 500_000) { return Ok(()); }
        match r.seek_exact(next, |_, _, _| true)? {
            Some((us, f)) if us > t => {
                let d = r.dur_of(&f);
                let p = Arc::new(Pic { us, dur: d, frame: f.to_ram()?, turn: r.turn });
                put_cache(&mut s.m.lock().unwrap(), &p, t);
            }
            _ => return Ok(()),
        }
    }
    (s.wake)();
    Ok(())
}

fn play_run(s: &Sh, r: &mut VideoReader, gen: u64, plan: &[(i64, i64)], speed: f64) -> R<()> {
    let mut base = 0i64;
    for &(a, b) in plan {
        let mut cur = r.seek_exact(a, |_, _, _| !stale(s, gen))?;
        loop {
            if stale(s, gen) { return Ok(()); }
            let Some((us, f)) = cur else { break };
            if us >= b - TOL { r.unread(us, f); break; }
            let at = base + (us - a).max(0);
            // máy chậm hơn đồng hồ: bỏ bớt khung, đừng để hình trễ tiếng
            let skip = {
                let g = s.m.lock().unwrap();
                let now = if g.has_audio { (s.out.played_s() * speed * 1e6) as i64 } else { g.clock0.map(|c| (c.elapsed().as_secs_f64() * speed * 1e6) as i64).unwrap_or(0) };
                at + 40_000 < now
            };
            if !skip {
                let d = r.dur_of(&f);
                let p = Arc::new(Pic { us, dur: d, frame: f.to_ram()?, turn: r.turn });
                let mut g = s.m.lock().unwrap();
                while g.gen == gen && g.queue.len() >= 8 { g = s.cv.wait_timeout(g, Duration::from_millis(200)).unwrap().0; }
                if g.gen != gen || g.quit { return Ok(()); }
                g.queue.push_back((at, p));
            } else {
                s.m.lock().unwrap().late += 1;
            }
            cur = r.next()?;
        }
        base += b - a;
    }
    let mut g = s.m.lock().unwrap();
    if g.gen == gen { g.eof = true; }
    Ok(())
}

fn audio_loop(s: Arc<Sh>) {
    let mut rd: Option<(String, AudioReader)> = None;
    let mut done = 0u64;
    loop {
        let (gen, path, plan, speed);
        {
            let mut g = s.m.lock().unwrap();
            loop {
                if g.quit { return; }
                if g.playing && g.has_audio && g.gen != done && g.path.is_some() { break; }
                g = s.cv.wait(g).unwrap();
            }
            gen = g.gen;
            path = g.path.clone().unwrap();
            plan = g.plan.clone();
            speed = g.speed;
        }
        done = gen;
        if rd.as_ref().map(|r| r.0 != path).unwrap_or(true) {
            rd = AudioReader::open(&path, s.out.rate, 2).ok().map(|r| (path.clone(), r));
        }
        let Some((_, r)) = rd.as_mut() else {
            let mut g = s.m.lock().unwrap();
            if g.gen == gen { g.has_audio = false; }
            continue;
        };
        r.start(plan);
        let mut tempo = if (speed - 1.0).abs() > 0.01 { Tempo::new(speed, s.out.rate).ok() } else { None };
        loop {
            if stale(&s, gen) { break; }
            let buffered = s.out.buffered_s();
            if buffered > 0.12 && !s.out.running.load(Ordering::SeqCst) {
                // chờ khung hình đầu tiên sẵn sàng rồi mới phát, để hình và tiếng bắt đầu cùng lúc
                let g = s.m.lock().unwrap();
                if g.gen == gen && (!g.queue.is_empty() || g.eof) { s.out.running.store(true, Ordering::SeqCst); }
                drop(g);
                (s.wake)();
            }
            if buffered > 0.4 { std::thread::sleep(Duration::from_millis(8)); continue; }
            match r.next() {
                Ok(Some(v)) => {
                    let v = match &mut tempo { Some(t) => t.run(&v).unwrap_or(v), None => v };
                    let g = s.m.lock().unwrap();
                    if g.gen != gen { break; }
                    s.out.buf.lock().unwrap().extend(v);
                }
                _ => {
                    // hết tiếng: đệm im lặng để đồng hồ chạy nốt
                    let g = s.m.lock().unwrap();
                    if g.gen != gen { break; }
                    s.out.buf.lock().unwrap().extend(std::iter::repeat_n(0.0, s.out.rate as usize / 5 * 2));
                }
            }
        }
    }
}
