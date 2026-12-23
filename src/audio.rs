//! Đọc tiếng theo danh sách đoạn giữ lại, và phát ra loa.
use crate::ff::*;
use std::collections::VecDeque;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Trả về mẫu f32 xen kẽ (stereo hoặc mono), nối liền các đoạn, chính xác tới từng mẫu.
pub struct AudioReader {
    input: Input,
    idx: usize,
    dec: Decoder,
    swr: *mut SwrContext,
    pub rate: i32,
    pub ch: i32,
    pkt: Packet,
    plan: Vec<(i64, i64)>,
    seg: usize,
    /// mẫu đã xuất trong đoạn, và tổng mẫu phải có của đoạn
    got: i64,
    want: i64,
    cum_us: i64,
    cum_samples: i64,
    started: bool,
    ended: bool,
}
unsafe impl Send for AudioReader {}
impl AudioReader {
    pub fn open(path: &str, rate: i32, ch: i32) -> R<AudioReader> {
        let input = Input::open(path)?;
        let idx = input.best(AVMediaType::AVMEDIA_TYPE_AUDIO).ok_or(t!("không có tiếng"))?;
        input.only(idx);
        let dec = Decoder::open(input.par(idx), input.tb(idx), Hw::None, 1, false)?;
        Ok(AudioReader { input, idx, dec, swr: ptr::null_mut(), rate, ch, pkt: Packet::new(), plan: vec![], seg: 0, got: 0, want: 0, cum_us: 0, cum_samples: 0, started: false, ended: true })
    }
    pub fn start(&mut self, plan: Vec<(i64, i64)>) {
        self.plan = plan;
        self.seg = 0;
        self.cum_us = 0;
        self.cum_samples = 0;
        self.started = false;
        self.ended = self.plan.is_empty();
    }
    fn begin(&mut self) -> R<()> {
        let (a, b) = self.plan[self.seg];
        self.cum_us += b - a;
        let end = (self.cum_us as i128 * self.rate as i128 / 1_000_000) as i64;
        self.want = end - self.cum_samples;
        self.cum_samples = end;
        self.got = 0;
        unsafe { swr_free(&mut self.swr) };
        // lùi một chút vì gói AAC đầu tiên sau khi tua chưa đủ dữ liệu
        self.input.seek_us(self.idx, (a - 120_000).max(0))?;
        self.dec.flush();
        self.started = true;
        Ok(())
    }
    fn convert(&mut self, f: Option<&Frame>) -> R<Vec<f32>> {
        unsafe {
            if self.swr.is_null() {
                let Some(f) = f else { return Ok(vec![]) };
                let mut out = std::mem::zeroed::<AVChannelLayout>();
                av_channel_layout_default(&mut out, self.ch);
                let mut inl = std::mem::zeroed::<AVChannelLayout>();
                if (*f.0).ch_layout.order == AVChannelOrder::AV_CHANNEL_ORDER_UNSPEC { av_channel_layout_default(&mut inl, (*f.0).ch_layout.nb_channels); } else { av_channel_layout_copy(&mut inl, &(*f.0).ch_layout); }
                chk(swr_alloc_set_opts2(&mut self.swr, &out, AVSampleFormat::AV_SAMPLE_FMT_FLT, self.rate, &inl, (*f.0).format, (*f.0).sample_rate, 0, ptr::null_mut()), t!("đổi tần số tiếng"))?;
                chk(swr_init(self.swr), t!("đổi tần số tiếng"))?;
            }
            let n_in = f.map(|f| (*f.0).nb_samples).unwrap_or(0);
            let cap = swr_get_out_samples(self.swr, n_in).max(0) as usize + 32;
            let mut v = vec![0f32; cap * self.ch as usize];
            let mut o = [v.as_mut_ptr() as *mut u8];
            let inp = f.map(|f| (*f.0).extended_data as *const *const u8).unwrap_or(ptr::null());
            let n = swr_convert(self.swr, o.as_mut_ptr(), cap as i32, inp as *mut _, n_in);
            chk(n, t!("đổi tần số tiếng"))?;
            v.truncate(n as usize * self.ch as usize);
            Ok(v)
        }
    }
    /// khối mẫu kế tiếp; None khi hết danh sách
    pub fn next(&mut self) -> R<Option<Vec<f32>>> {
        let c = self.ch as usize;
        loop {
            if self.ended { return Ok(None); }
            if !self.started { self.begin()?; }
            if self.got >= self.want {
                self.seg += 1;
                self.started = false;
                if self.seg >= self.plan.len() { self.ended = true; }
                continue;
            }
            let (a, _) = self.plan[self.seg];
            let f = match self.dec.recv() {
                Ok(f) => f,
                Err(EAGAIN) => {
                    if self.input.read(&mut self.pkt)? {
                        if unsafe { (*self.pkt.0).stream_index } as usize == self.idx { self.dec.send(Some(&self.pkt)); }
                    } else { self.dec.send(None); }
                    continue;
                }
                Err(_) => {
                    // hết file: phần còn thiếu là im lặng
                    let mut v = self.convert(None).unwrap_or_default();
                    let need = (self.want - self.got) as usize * c;
                    if v.is_empty() { v = vec![0.0; need.min(48000 * c)]; }
                    v.truncate(need);
                    self.got += (v.len() / c) as i64;
                    return Ok(Some(v));
                }
            };
            let ts = unsafe { if (*f.0).best_effort_timestamp != NOPTS { (*f.0).best_effort_timestamp } else { (*f.0).pts } };
            let us = if ts == NOPTS { a } else { rescale(ts, self.input.tb(self.idx), US) - self.input.start_us() };
            let first = self.swr.is_null();
            let delay = if first { 0 } else { unsafe { swr_get_delay(self.swr, self.rate as i64) } };
            // vị trí (tính theo mẫu) mà khung này phải bắt đầu, so với đầu đoạn
            let at = ((us - a) as i128 * self.rate as i128 / 1_000_000) as i64;
            let n_out = unsafe { (*f.0).nb_samples as i64 * self.rate as i64 / (*f.0).sample_rate.max(1) as i64 };
            if first && at + n_out <= 0 { continue; }
            let mut v = self.convert(Some(&f))?;
            if first {
                if at < 0 { v.drain(..((-at) as usize * c).min(v.len())); } else if at > 0 { v.splice(0..0, std::iter::repeat_n(0.0, at.min(self.want) as usize * c)); }
            } else {
                let gap = at - (self.got + delay);
                if gap > self.rate as i64 / 25 {
                    v.splice(0..0, std::iter::repeat_n(0.0, gap.min(self.want - self.got) as usize * c));
                } else if gap < -(self.rate as i64) / 25 {
                    v.drain(..((-gap) as usize * c).min(v.len()));
                }
            }
            let need = (self.want - self.got) as usize * c;
            v.truncate(need);
            // vuốt 3 ms ở hai mép chỗ nối để không có tiếng tách
            let fade = (self.rate as i64 * 3 / 1000).max(1);
            let joined_in = self.seg > 0 || a > 0;
            let joined_out = self.seg + 1 < self.plan.len();
            if (joined_in && self.got < fade) || (joined_out && self.got + (v.len() / c) as i64 > self.want - fade) {
                for (i, s) in v.chunks_mut(c).enumerate() {
                    let p = self.got + i as i64;
                    let mut g = 1.0f32;
                    if joined_in && p < fade { g *= p as f32 / fade as f32; }
                    if joined_out && self.want - p < fade { g *= (self.want - p) as f32 / fade as f32; }
                    if g < 1.0 { s.iter_mut().for_each(|x| *x *= g); }
                }
            }
            if v.is_empty() { continue; }
            self.got += (v.len() / c) as i64;
            return Ok(Some(v));
        }
    }
}
impl Drop for AudioReader {
    fn drop(&mut self) { unsafe { swr_free(&mut self.swr) } }
}

/// Đổi tốc độ phát mà không đổi cao độ
pub struct Tempo { g: *mut AVFilterGraph, src: *mut AVFilterContext, sink: *mut AVFilterContext, rate: i32, pts: i64 }
unsafe impl Send for Tempo {}
impl Tempo {
    pub fn new(speed: f64, rate: i32) -> R<Tempo> {
        unsafe {
            let g = avfilter_graph_alloc();
            let mut t = Tempo { g, src: ptr::null_mut(), sink: ptr::null_mut(), rate, pts: 0 };
            let mk = |name: &str, inst: &str, args: &str| -> R<*mut AVFilterContext> {
                let mut c = ptr::null_mut();
                let (n, i, a) = (cs(name), cs(inst), cs(args));
                chk(avfilter_graph_create_filter(&mut c, avfilter_get_by_name(n.as_ptr()), i.as_ptr(), a.as_ptr(), ptr::null_mut(), g), name)?;
                Ok(c)
            };
            t.src = mk("abuffer", "in", &format!("sample_rate={rate}:sample_fmt=flt:channel_layout=stereo:time_base=1/{rate}"))?;
            let mut prev = t.src;
            let mut s = speed;
            let mut i = 0;
            while !(0.5..=2.0).contains(&s) || i == 0 || (s - 1.0).abs() > 1e-6 {
                let k = s.clamp(0.5, 2.0);
                let f = mk("atempo", &format!("t{i}"), &format!("{k}"))?;
                chk(avfilter_link(prev, 0, f, 0), t!("nối bộ lọc"))?;
                prev = f;
                s /= k;
                i += 1;
            }
            let fmt = mk("aformat", "fmt", &format!("sample_fmts=flt:sample_rates={rate}:channel_layouts=stereo"))?;
            chk(avfilter_link(prev, 0, fmt, 0), t!("nối bộ lọc"))?;
            t.sink = mk("abuffersink", "out", "")?;
            chk(avfilter_link(fmt, 0, t.sink, 0), t!("nối bộ lọc"))?;
            chk(avfilter_graph_config(g, ptr::null_mut()), t!("bộ lọc tốc độ"))?;
            Ok(t)
        }
    }
    pub fn run(&mut self, v: &[f32]) -> R<Vec<f32>> {
        let mut out = vec![];
        unsafe {
            let f = Frame::new();
            (*f.0).format = AVSampleFormat::AV_SAMPLE_FMT_FLT;
            (*f.0).sample_rate = self.rate;
            (*f.0).nb_samples = (v.len() / 2) as i32;
            av_channel_layout_default(&mut (*f.0).ch_layout, 2);
            (*f.0).pts = self.pts;
            self.pts += (v.len() / 2) as i64;
            chk(av_frame_get_buffer(f.0, 0), t!("bộ nhớ tiếng"))?;
            ptr::copy_nonoverlapping(v.as_ptr(), (*f.0).data[0] as *mut f32, v.len());
            chk(av_buffersrc_add_frame(self.src, f.0), t!("bộ lọc tốc độ"))?;
            loop {
                let o = Frame::new();
                if av_buffersink_get_frame(self.sink, o.0) < 0 { break; }
                out.extend_from_slice(std::slice::from_raw_parts((*o.0).data[0] as *const f32, (*o.0).nb_samples as usize * 2));
            }
        }
        Ok(out)
    }
}
impl Drop for Tempo {
    fn drop(&mut self) { unsafe { avfilter_graph_free(&mut self.g) } }
}

// ---------------------------------------------------------------- loa
pub struct AudioOut {
    pub rate: i32,
    pub buf: Mutex<VecDeque<f32>>,
    /// số khung mẫu đã phát từ lần reset gần nhất, và lúc ghi nhận
    played: Mutex<(u64, Instant)>,
    pub running: AtomicBool,
    pub volume: AtomicU32,
    pub gen: AtomicU64,
    _dead: AtomicBool,
}
impl AudioOut {
    fn fill(&self, out: &mut [f32], ch: usize) {
        out.fill(0.0);
        if !self.running.load(Ordering::Relaxed) { return; }
        let vol = f32::from_bits(self.volume.load(Ordering::Relaxed));
        let mut b = self.buf.lock().unwrap();
        let n = (out.len() / ch).min(b.len() / 2);
        for o in out.chunks_mut(ch).take(n) {
            let l = b.pop_front().unwrap() * vol;
            let r = b.pop_front().unwrap() * vol;
            if ch == 1 { o[0] = (l + r) * 0.5; } else { o[0] = l; o[1] = r; }
        }
        let mut p = self.played.lock().unwrap();
        p.0 += n as u64;
        p.1 = Instant::now();
    }
    pub fn reset(&self) {
        self.running.store(false, Ordering::SeqCst);
        self.buf.lock().unwrap().clear();
        *self.played.lock().unwrap() = (0, Instant::now());
    }
    /// số giây tiếng đã phát, nội suy giữa hai lần loa lấy dữ liệu
    pub fn played_s(&self) -> f64 {
        let (n, t) = *self.played.lock().unwrap();
        if n == 0 { return 0.0; }
        let extra = if self.running.load(Ordering::Relaxed) { t.elapsed().as_secs_f64().min(0.06) } else { 0.0 };
        n as f64 / self.rate as f64 + extra
    }
    pub fn set_volume(&self, v: f32) { self.volume.store(v.to_bits(), Ordering::Relaxed); }
    pub fn buffered_s(&self) -> f64 { self.buf.lock().unwrap().len() as f64 / 2.0 / self.rate as f64 }

    /// Mở loa mặc định. Không có loa thì dùng một đồng hồ giả để hình vẫn chạy đúng tốc độ.
    pub fn open() -> Arc<AudioOut> {
        let mk = |rate: i32| Arc::new(AudioOut { rate, buf: Default::default(), played: Mutex::new((0, Instant::now())), running: false.into(), volume: 1.0f32.to_bits().into(), gen: 0.into(), _dead: false.into() });
        let (tx, rx) = std::sync::mpsc::channel();
        // luồng riêng giữ cpal::Stream (không gửi qua luồng khác được)
        std::thread::spawn(move || {
            use cpal::traits::*;
            let start = || -> Option<(Arc<AudioOut>, cpal::Stream)> {
                if std::env::var_os("PEW_NO_AUDIO").is_some() { return None; }
                let dev = cpal::default_host().default_output_device()?;
                let cfg = dev.default_output_config().ok()?;
                let out = mk(cfg.sample_rate().0 as i32);
                let ch = cfg.channels() as usize;
                let o = out.clone();
                let sc: cpal::StreamConfig = cfg.config();
                let st = match cfg.sample_format() {
                    cpal::SampleFormat::F32 => dev.build_output_stream(&sc, move |d: &mut [f32], _| o.fill(d, ch), |_| {}, None),
                    cpal::SampleFormat::I16 => { let mut t = vec![]; dev.build_output_stream(&sc, move |d: &mut [i16], _| { t.resize(d.len(), 0.0); o.fill(&mut t, ch); for (a, b) in d.iter_mut().zip(&t) { *a = (b.clamp(-1.0, 1.0) * 32767.0) as i16; } }, |_| {}, None) }
                    cpal::SampleFormat::I32 => { let mut t = vec![]; dev.build_output_stream(&sc, move |d: &mut [i32], _| { t.resize(d.len(), 0.0); o.fill(&mut t, ch); for (a, b) in d.iter_mut().zip(&t) { *a = (b.clamp(-1.0, 1.0) as f64 * 2147483647.0) as i32; } }, |_| {}, None) }
                    _ => return None,
                }.ok()?;
                st.play().ok()?;
                Some((out, st))
            };
            match start() {
                Some((o, _st)) => { let _ = tx.send(o); loop { std::thread::park(); } }
                None => {
                    let o = mk(48000);
                    let _ = tx.send(o.clone());
                    let mut last = Instant::now();
                    let mut t = vec![];
                    loop {
                        std::thread::sleep(std::time::Duration::from_millis(10));
                        let n = (last.elapsed().as_secs_f64() * 48000.0) as usize;
                        last = Instant::now();
                        t.resize(n * 2, 0.0);
                        o.fill(&mut t, 2);
                    }
                }
            }
        });
        rx.recv().unwrap_or_else(|_| mk(48000))
    }
}
