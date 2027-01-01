//! Lớp mỏng, an toàn bao quanh FFmpeg (link tĩnh trong exe).
#![allow(dead_code)]

#[allow(non_upper_case_globals, non_camel_case_types, non_snake_case, dead_code, unused_imports, clippy::all)]
pub mod sys {
    #[cfg(windows)]
    include!("../ffi/win.rs");
    #[cfg(not(windows))]
    include!("../ffi/linux.rs");
}
use std::ffi::{CStr, CString};
use std::os::raw::{c_int, c_void};
use std::ptr;
use std::sync::atomic::{AtomicU8, Ordering};
pub use sys::*;

pub type R<T> = Result<T, String>;
pub const NOPTS: i64 = i64::MIN;
pub const EAGAIN: c_int = -11;
pub const EOF: c_int = -541478725; // FFERRTAG('E','O','F',' ')
pub const US: AVRational = AVRational { num: 1, den: 1_000_000 };

pub fn err(code: c_int) -> String {
    let mut b = [0i8; 256];
    unsafe {
        av_strerror(code, b.as_mut_ptr() as *mut _, 256);
        CStr::from_ptr(b.as_ptr() as *const _).to_string_lossy().into_owned()
    }
}
pub fn chk(code: c_int, what: &str) -> R<c_int> {
    if code < 0 { Err(format!("{what}: {}", err(code))) } else { Ok(code) }
}
pub fn cs(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap()
}
pub fn rescale(v: i64, a: AVRational, b: AVRational) -> i64 {
    unsafe { av_rescale_q(v, a, b) }
}
#[cfg(windows)]
type Va = va_list;
#[cfg(not(windows))]
type Va = *mut __va_list_tag;
/// Gom lời báo của FFmpeg và driver vào bộ nhớ; chỉ ghi ra file log khi có lỗi.
unsafe extern "C" fn on_log(ctx: *mut c_void, level: c_int, fmt: *const std::os::raw::c_char, vl: Va) {
    if level & 0xff > 24 { return; }
    let mut b = [0u8; 600];
    let mut pre = 1;
    av_log_format_line2(ctx, level, fmt, vl, b.as_mut_ptr() as *mut _, b.len() as c_int, &mut pre);
    crate::nhatky::ff_push(&CStr::from_ptr(b.as_ptr() as *const _).to_string_lossy());
}
pub fn quiet() {
    unsafe {
        if std::env::var_os("PEW_FFLOG").is_some() { av_log_set_level(40); } else { av_log_set_callback(Some(on_log)); }
    }
}
pub fn codec_name(id: AVCodecID::Type) -> String {
    unsafe { CStr::from_ptr(avcodec_get_name(id)).to_string_lossy().into_owned() }
}
pub fn pix_name(f: c_int) -> String {
    unsafe {
        let p = av_get_pix_fmt_name(f as _);
        if p.is_null() { "?".into() } else { CStr::from_ptr(p).to_string_lossy().into_owned() }
    }
}

// ---------------------------------------------------------------- Frame / Packet
pub struct Frame(pub *mut AVFrame);
unsafe impl Send for Frame {}
unsafe impl Sync for Frame {}
impl Frame {
    pub fn new() -> Self {
        Frame(unsafe { av_frame_alloc() })
    }
    pub fn video(fmt: c_int, w: i32, h: i32) -> R<Self> {
        let f = Frame::new();
        unsafe {
            (*f.0).format = fmt;
            (*f.0).width = w;
            (*f.0).height = h;
            chk(av_frame_get_buffer(f.0, 0), t!("cấp bộ nhớ khung hình"))?;
        }
        Ok(f)
    }
    pub fn w(&self) -> usize { unsafe { (*self.0).width as usize } }
    pub fn h(&self) -> usize { unsafe { (*self.0).height as usize } }
    pub fn fmt(&self) -> c_int { unsafe { (*self.0).format } }
    pub fn stride(&self, p: usize) -> usize { unsafe { (*self.0).linesize[p] as usize } }
    pub fn plane(&self, p: usize, h: usize) -> &[u8] {
        unsafe { std::slice::from_raw_parts((*self.0).data[p], self.stride(p) * h) }
    }
    #[allow(clippy::mut_from_ref)]
    pub fn plane_mut(&mut self, p: usize, h: usize) -> &mut [u8] {
        unsafe { std::slice::from_raw_parts_mut((*self.0).data[p], self.stride(p) * h) }
    }
    pub fn is_hw(&self) -> bool { unsafe { !(*self.0).hw_frames_ctx.is_null() } }
    pub fn unref(&mut self) { unsafe { av_frame_unref(self.0) } }
    pub fn clone_ref(&self) -> Frame { Frame(unsafe { av_frame_clone(self.0) }) }
    /// Kéo khung từ bộ nhớ card đồ họa về RAM (nếu cần).
    pub fn to_ram(self) -> R<Frame> {
        if !self.is_hw() {
            return Ok(self);
        }
        let o = Frame::new();
        unsafe {
            chk(av_hwframe_transfer_data(o.0, self.0, 0), t!("đọc khung hình từ card đồ họa"))?;
            av_frame_copy_props(o.0, self.0);
        }
        Ok(o)
    }
}
impl Drop for Frame {
    fn drop(&mut self) { unsafe { av_frame_free(&mut self.0) } }
}

pub struct Packet(pub *mut AVPacket);
unsafe impl Send for Packet {}
impl Packet {
    pub fn new() -> Self { Packet(unsafe { av_packet_alloc() }) }
    pub fn from_bytes(b: &[u8]) -> R<Self> {
        let p = Packet::new();
        unsafe {
            chk(av_new_packet(p.0, b.len() as c_int), t!("cấp gói dữ liệu"))?;
            ptr::copy_nonoverlapping(b.as_ptr(), (*p.0).data, b.len());
        }
        Ok(p)
    }
    pub fn data(&self) -> &[u8] {
        unsafe {
            if (*self.0).data.is_null() { &[] } else { std::slice::from_raw_parts((*self.0).data, (*self.0).size as usize) }
        }
    }
    pub fn key(&self) -> bool { unsafe { (*self.0).flags & AV_PKT_FLAG_KEY as c_int != 0 } }
    pub fn unref(&mut self) { unsafe { av_packet_unref(self.0) } }
    pub fn take(&mut self) -> Packet {
        let p = Packet::new();
        unsafe { av_packet_move_ref(p.0, self.0) };
        p
    }
}
impl Drop for Packet {
    fn drop(&mut self) { unsafe { av_packet_free(&mut self.0) } }
}

// ---------------------------------------------------------------- Input
pub struct Input {
    pub ctx: *mut AVFormatContext,
    pub path: String,
}
unsafe impl Send for Input {}
impl Input {
    pub fn open(path: &str) -> R<Input> {
        unsafe {
            let mut ctx = ptr::null_mut();
            let c = cs(path);
            let r = avformat_open_input(&mut ctx, c.as_ptr(), ptr::null(), ptr::null_mut());
            if r < 0 {
                return Err(t!("Không mở được {}: {}", path, err(r)));
            }
            let i = Input { ctx, path: path.into() };
            chk(avformat_find_stream_info(i.ctx, ptr::null_mut()), t!("đọc thông tin file"))?;
            Ok(i)
        }
    }
    pub fn best(&self, ty: AVMediaType::Type) -> Option<usize> {
        let r = unsafe { av_find_best_stream(self.ctx, ty, -1, -1, ptr::null_mut(), 0) };
        if r < 0 { None } else { Some(r as usize) }
    }
    pub fn stream(&self, i: usize) -> *mut AVStream { unsafe { *(*self.ctx).streams.add(i) } }
    pub fn par(&self, i: usize) -> *mut AVCodecParameters { unsafe { (*self.stream(i)).codecpar } }
    pub fn tb(&self, i: usize) -> AVRational { unsafe { (*self.stream(i)).time_base } }
    pub fn only(&self, idx: usize) {
        unsafe {
            for i in 0..(*self.ctx).nb_streams as usize {
                (*self.stream(i)).discard = if i == idx { AVDiscard::AVDISCARD_DEFAULT } else { AVDiscard::AVDISCARD_ALL };
            }
        }
    }
    /// gốc thời gian của file, micro giây
    pub fn start_us(&self) -> i64 {
        let s = unsafe { (*self.ctx).start_time };
        if s == NOPTS { 0 } else { s }
    }
    pub fn duration_us(&self) -> i64 {
        let d = unsafe { (*self.ctx).duration };
        if d == NOPTS { 0 } else { d }
    }
    pub fn read(&mut self, p: &mut Packet) -> R<bool> {
        p.unref();
        let r = unsafe { av_read_frame(self.ctx, p.0) };
        if r == EOF { return Ok(false); }
        chk(r, t!("đọc file"))?;
        Ok(true)
    }
    fn is_ts(&self) -> bool { unsafe { std::ffi::CStr::from_ptr((*(*self.ctx).iformat).name).to_bytes() == b"mpegts" } }
    pub fn seek_us(&mut self, stream: usize, us: i64) -> R<()> {
        // file .ts không có mục lục: tua về đầu theo mốc giờ sẽ rơi vào khung khóa thứ hai, nên tua theo byte
        if us <= 0 && self.is_ts() {
            let r = unsafe { av_seek_frame(self.ctx, -1, 0, AVSEEK_FLAG_BYTE as c_int) };
            if r >= 0 { return Ok(()); }
        }
        let ts = rescale(us + self.start_us(), US, self.tb(stream));
        self.seek_ts(stream, ts)
    }
    pub fn seek_ts(&mut self, stream: usize, ts: i64) -> R<()> {
        let mut r = unsafe { av_seek_frame(self.ctx, stream as c_int, ts, AVSEEK_FLAG_BACKWARD as c_int) };
        if r < 0 {
            // trước khung đầu tiên: về đầu file
            r = unsafe { av_seek_frame(self.ctx, stream as c_int, i64::MIN / 4, 0) };
            if r < 0 {
                r = unsafe { avformat_seek_file(self.ctx, stream as c_int, i64::MIN, ts, i64::MAX, 0) };
            }
        }
        chk(r, "tua file").map(|_| ())
    }
    pub fn index_len(&self, s: usize) -> usize { unsafe { avformat_index_get_entries_count(self.stream(s)).max(0) as usize } }
    pub fn index(&self, s: usize, i: usize) -> Option<IndexEntry> {
        unsafe {
            let e = avformat_index_get_entry(self.stream(s), i as c_int);
            if e.is_null() { return None; }
            Some(IndexEntry { pos: (*e).pos, ts: (*e).timestamp, size: (*e).size() as i64, key: (*e).flags() & AVINDEX_KEYFRAME as c_int != 0 })
        }
    }
    pub fn index_at(&self, s: usize, ts: i64) -> Option<usize> {
        let r = unsafe { av_index_search_timestamp(self.stream(s), ts, (AVSEEK_FLAG_BACKWARD | AVSEEK_FLAG_ANY) as c_int) };
        if r < 0 { None } else { Some(r as usize) }
    }
}
impl Drop for Input {
    fn drop(&mut self) { unsafe { avformat_close_input(&mut self.ctx) } }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IndexEntry { pub pos: i64, pub ts: i64, pub size: i64, pub key: bool }

// ---------------------------------------------------------------- Decoder
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Hw { None = 0, Cuda = 1, D3d11 = 2 }
impl Hw {
    pub fn name(self) -> &'static str {
        match self { Hw::None => "CPU", Hw::Cuda => "NVDEC", Hw::D3d11 => "D3D11VA" }
    }
    fn dev(self) -> AVHWDeviceType::Type {
        match self { Hw::Cuda => AVHWDeviceType::AV_HWDEVICE_TYPE_CUDA, Hw::D3d11 => AVHWDeviceType::AV_HWDEVICE_TYPE_D3D11VA, Hw::None => AVHWDeviceType::AV_HWDEVICE_TYPE_NONE }
    }
    fn fmt(self) -> c_int {
        match self { Hw::Cuda => AVPixelFormat::AV_PIX_FMT_CUDA, Hw::D3d11 => AVPixelFormat::AV_PIX_FMT_D3D11, Hw::None => -1 }
    }
}

unsafe extern "C" fn get_format(ctx: *mut AVCodecContext, fmts: *const AVPixelFormat::Type) -> AVPixelFormat::Type {
    let want = (*ctx).opaque as isize as c_int;
    let mut p = fmts;
    while *p != -1 {
        if *p == want { return want; }
        p = p.add(1);
    }
    // card không nhận định dạng này: dùng định dạng thường đầu tiên
    let mut p = fmts;
    while *p != -1 {
        let d = av_pix_fmt_desc_get(*p);
        if !d.is_null() && (*d).flags & (AV_PIX_FMT_FLAG_HWACCEL as u64) == 0 { return *p; }
        p = p.add(1);
    }
    -1
}

pub struct Decoder { pub ctx: *mut AVCodecContext, pub hw: Hw }
unsafe impl Send for Decoder {}
impl Decoder {
    pub fn open(par: *const AVCodecParameters, tb: AVRational, hw: Hw, threads: i32, low_delay: bool) -> R<Decoder> {
        unsafe {
            let id = (*par).codec_id;
            let mut codec = ptr::null();
            if id == AVCodecID::AV_CODEC_ID_AV1 {
                let n = cs(if hw == Hw::None { "libdav1d" } else { "av1" });
                codec = avcodec_find_decoder_by_name(n.as_ptr());
            }
            if codec.is_null() { codec = avcodec_find_decoder(id); }
            if codec.is_null() { return Err(t!("App chưa đọc được mã {}", codec_name(id))); }
            let ctx = avcodec_alloc_context3(codec);
            let mut d = Decoder { ctx, hw: Hw::None };
            chk(avcodec_parameters_to_context(ctx, par), t!("mở bộ giải mã"))?;
            (*ctx).pkt_timebase = tb;
            if hw != Hw::None {
                let mut dev = ptr::null_mut();
                chk(av_hwdevice_ctx_create(&mut dev, hw.dev(), ptr::null(), ptr::null_mut(), 0), t!("mở card đồ họa"))?;
                (*ctx).hw_device_ctx = dev;
                (*ctx).opaque = hw.fmt() as isize as *mut c_void;
                (*ctx).get_format = Some(get_format);
                (*ctx).extra_hw_frames = 6;
                (*ctx).thread_count = 1;
                d.hw = hw;
            } else {
                (*ctx).thread_count = threads;
                if low_delay { (*ctx).thread_type = FF_THREAD_SLICE as c_int; }
            }
            chk(avcodec_open2(ctx, codec, ptr::null_mut()), t!("mở bộ giải mã"))?;
            Ok(d)
        }
    }
    pub fn send(&mut self, p: Option<&Packet>) -> c_int { unsafe { avcodec_send_packet(self.ctx, p.map(|p| p.0 as *const _).unwrap_or(ptr::null())) } }
    pub fn recv(&mut self) -> Result<Frame, c_int> {
        let f = Frame::new();
        let r = unsafe { avcodec_receive_frame(self.ctx, f.0) };
        if r < 0 { Err(r) } else { Ok(f) }
    }
    pub fn flush(&mut self) { unsafe { avcodec_flush_buffers(self.ctx) } }
}
impl Drop for Decoder {
    fn drop(&mut self) { unsafe { avcodec_free_context(&mut self.ctx) } }
}

static BEST_HW: AtomicU8 = AtomicU8::new(255);
/// Thử lần lượt NVDEC, D3D11VA; có cái nào mở được thì nhớ lại.
pub fn best_hw() -> Hw {
    match BEST_HW.load(Ordering::Relaxed) {
        0 => return Hw::None, 1 => return Hw::Cuda, 2 => return Hw::D3d11, _ => {}
    }
    let mut got = Hw::None;
    if std::env::var_os("PEW_NO_HW").is_none() {
        for h in [Hw::Cuda, Hw::D3d11] {
            unsafe {
                let mut dev = ptr::null_mut();
                if av_hwdevice_ctx_create(&mut dev, h.dev(), ptr::null(), ptr::null_mut(), 0) >= 0 {
                    av_buffer_unref(&mut dev);
                    got = h;
                    break;
                }
            }
        }
    }
    BEST_HW.store(got as u8, Ordering::Relaxed);
    got
}

// ---------------------------------------------------------------- VideoReader
/// Đọc khung hình theo thứ tự chiếu, thời gian tính bằng micro giây từ đầu file.
pub struct VideoReader {
    pub input: Input,
    pub idx: usize,
    /// cách xoay khung về đúng chiều hiện
    pub turn: crate::mau::Turn,
    dec: Decoder,
    pkt: Packet,
    eof_sent: bool,
    /// thời điểm khung vừa trả ra
    pub pos: Option<i64>,
    frame_us: i64,
    pending: Option<(i64, Frame)>,
    errors: u32,
    threads: i32,
}
impl VideoReader {
    pub fn open(path: &str, hw: Hw, threads: i32) -> R<VideoReader> {
        let input = Input::open(path)?;
        let idx = input.best(AVMediaType::AVMEDIA_TYPE_VIDEO).ok_or(t!("File không có hình"))?;
        input.only(idx);
        let turn = crate::mau::turn_of(&input, idx);
        let dec = Decoder::open(input.par(idx), input.tb(idx), hw, threads, false).or_else(|e| {
            if hw == Hw::None { Err(e) } else { Decoder::open(input.par(idx), input.tb(idx), Hw::None, threads, false) }
        })?;
        let fr = unsafe { (*input.stream(idx)).avg_frame_rate };
        let frame_us = if fr.num > 0 { 1_000_000 * fr.den as i64 / fr.num as i64 } else { 33_333 };
        let mut v = VideoReader { input, idx, turn, dec, pkt: Packet::new(), eof_sent: false, pos: None, frame_us, pending: None, errors: 0, threads };
        if hw != Hw::None && v.dec.hw != Hw::None {
            // giải mã thử một khung; card không nhận thì chuyển CPU ngay
            let ok = match v.next() { Ok(Some((_, f))) => f.is_hw() && f.to_ram().is_ok(), _ => false };
            if !ok { v.to_cpu()?; }
            v.seek(0)?;
        }
        Ok(v)
    }
    pub fn hw(&self) -> Hw { self.dec.hw }
    fn to_cpu(&mut self) -> R<()> {
        self.dec = Decoder::open(self.input.par(self.idx), self.input.tb(self.idx), Hw::None, self.threads, false)?;
        Ok(())
    }
    /// về khung khóa ở hoặc trước us
    pub fn seek(&mut self, us: i64) -> R<()> {
        self.input.seek_us(self.idx, us.max(0))?;
        self.dec.flush();
        self.eof_sent = false;
        self.pos = None;
        self.pending = None;
        Ok(())
    }
    pub fn us(&self, ts: i64) -> i64 { rescale(ts, self.input.tb(self.idx), US) - self.input.start_us() }
    /// khung kế tiếp (có thể còn nằm trên card đồ họa)
    pub fn next(&mut self) -> R<Option<(i64, Frame)>> {
        if let Some(p) = self.pending.take() {
            self.pos = Some(p.0);
            return Ok(Some(p));
        }
        loop {
            match self.dec.recv() {
                Ok(f) => {
                    let ts = unsafe {
                        if (*f.0).best_effort_timestamp != NOPTS { (*f.0).best_effort_timestamp } else { (*f.0).pts }
                    };
                    let us = if ts == NOPTS { self.pos.map(|p| p + self.frame_us).unwrap_or(0) } else { self.us(ts) };
                    self.pos = Some(us);
                    self.errors = 0;
                    return Ok(Some((us, f)));
                }
                Err(EOF) => return Ok(None),
                Err(EAGAIN) => {}
                Err(e) => {
                    self.errors += 1;
                    if self.errors > 200 { return Err(t!("giải mã: {}", err(e))); }
                }
            }
            if self.eof_sent { return Ok(None); }
            if !self.input.read(&mut self.pkt)? {
                self.dec.send(None);
                self.eof_sent = true;
                continue;
            }
            if unsafe { (*self.pkt.0).stream_index } as usize != self.idx { continue; }
            let r = self.dec.send(Some(&self.pkt));
            if r < 0 && r != EAGAIN {
                self.errors += 1;
                if self.dec.hw != Hw::None && self.errors > 8 {
                    // card bỏ cuộc giữa chừng: tiếp tục bằng CPU từ đúng chỗ đó
                    let at = self.pos.unwrap_or_else(|| self.us(unsafe { (*self.pkt.0).pts }));
                    self.to_cpu()?;
                    let had = self.pos;
                    self.seek(at)?;
                    self.errors = 0;
                    if let Some(p) = had {
                        while let Some((u, f)) = self.next()? {
                            if u > p { return Ok(Some((u, f))); }
                        }
                        return Ok(None);
                    }
                } else if self.errors > 500 {
                    return Err(t!("giải mã: {}", err(r)));
                }
            }
        }
    }
    pub fn dur_of(&self, f: &Frame) -> i64 {
        let d = unsafe { (*f.0).duration };
        if d > 0 { rescale(d, self.input.tb(self.idx), US) } else { self.frame_us }
    }
    pub fn unread(&mut self, us: i64, f: Frame) { self.pending = Some((us, f)); }
    /// Trả về khung đang chiếu tại us. `each` nhận từng khung đi ngang qua; trả về false để bỏ dở.
    pub fn seek_exact(&mut self, us: i64, mut each: impl FnMut(&VideoReader, i64, &Frame) -> bool) -> R<Option<(i64, Frame)>> {
        const TOL: i64 = 600;
        let us = us.max(0);
        let near = matches!(self.pos, Some(p) if p <= us + TOL && us - p < 1_500_000) && self.pending.as_ref().map(|p| p.0 <= us + TOL).unwrap_or(true) && (!self.eof_sent || self.pending.is_some());
        let mut back = 0i64;
        let mut last: Option<(i64, Frame)> = None;
        if !near { self.seek(us)?; }
        let mut first = !near;
        loop {
            match self.next()? {
                None => {
                    // sau khung cuối: trả khung cuối cùng đọc được
                    if last.is_none() && us > 0 && back < 60_000_000 {
                        back = if back == 0 { 2_000_000 } else { back * 3 };
                        self.seek(us - back)?;
                        continue;
                    }
                    return Ok(last);
                }
                Some((t, f)) => {
                    if first && t > us + TOL && t > self.frame_us && back < 60_000_000 && us > 0 {
                        // khung khóa nằm sau điểm cần tìm (B-frame): lùi thêm
                        back = if back == 0 { 500_000 } else { back * 3 };
                        let to = us - back;
                        self.seek(to)?;
                        if to <= 0 { first = false; }
                        continue;
                    }
                    first = false;
                    if t > us + TOL {
                        if last.is_some() {
                            self.unread(t, f);
                            self.pos = last.as_ref().map(|l| l.0);
                            return Ok(last);
                        }
                        return Ok(Some((t, f)));
                    }
                    if !each(self, t, &f) { return Ok(None); }
                    let d = self.dur_of(&f);
                    if t + d > us + TOL && (t - us).abs() <= d + TOL && t <= us + TOL { return Ok(Some((t, f))); }
                    last = Some((t, f));
                }
            }
        }
    }
}

// ---------------------------------------------------------------- Scaler
pub struct Scaler { ctx: *mut SwsContext }
unsafe impl Send for Scaler {}
impl Scaler {
    pub fn new() -> Self { Scaler { ctx: ptr::null_mut() } }
    /// ma trận màu: 1 = BT.709, 5 = BT.601
    pub fn run(&mut self, src: &Frame, dst: &mut Frame, flags: u32, src_cs: i32, dst_cs: i32) -> R<()> {
        unsafe {
            let (s, d) = (src.0, dst.0);
            self.ctx = sws_getCachedContext(self.ctx, (*s).width, (*s).height, norm_fmt((*s).format), (*d).width, (*d).height, (*d).format, flags as c_int, ptr::null_mut(), ptr::null_mut(), ptr::null());
            if self.ctx.is_null() { return Err(t!("không đổi được định dạng {}", pix_name((*s).format))); }
            let full = (*s).color_range == AVColorRange::AVCOL_RANGE_JPEG || is_yuvj((*s).format);
            sws_setColorspaceDetails(self.ctx, sws_getCoefficients(src_cs), full as c_int, sws_getCoefficients(dst_cs), 0, 0, 1 << 16, 1 << 16);
            chk(sws_scale(self.ctx, (*s).data.as_ptr() as *const *const u8, (*s).linesize.as_ptr(), 0, (*s).height, (*d).data.as_ptr() as *const *mut u8, (*d).linesize.as_ptr()), t!("đổi cỡ khung hình"))?;
        }
        Ok(())
    }
}
impl Drop for Scaler {
    fn drop(&mut self) { unsafe { sws_freeContext(self.ctx) } }
}
fn is_yuvj(f: c_int) -> bool { f == AVPixelFormat::AV_PIX_FMT_YUVJ420P || f == AVPixelFormat::AV_PIX_FMT_YUVJ422P || f == AVPixelFormat::AV_PIX_FMT_YUVJ444P }
fn norm_fmt(f: c_int) -> c_int {
    if f == AVPixelFormat::AV_PIX_FMT_YUVJ420P { AVPixelFormat::AV_PIX_FMT_YUV420P } else if f == AVPixelFormat::AV_PIX_FMT_YUVJ422P { AVPixelFormat::AV_PIX_FMT_YUV422P } else if f == AVPixelFormat::AV_PIX_FMT_YUVJ444P { AVPixelFormat::AV_PIX_FMT_YUV444P } else { f }
}
/// 1 = BT.709, 5 = BT.601, đoán theo cỡ hình khi file không ghi
pub fn matrix_of(f: &Frame) -> i32 {
    let c = unsafe { (*f.0).colorspace };
    if c == AVColorSpace::AVCOL_SPC_BT709 { 1 } else if c == AVColorSpace::AVCOL_SPC_BT470BG || c == AVColorSpace::AVCOL_SPC_SMPTE170M { 5 } else if f.h() >= 720 { 1 } else { 5 }
}

/// đặt tùy chọn; sai tên thì bỏ qua (bản driver khác nhau)
pub unsafe fn set_opt(obj: *mut c_void, k: &str, v: &str) -> bool {
    let (k, v) = (cs(k), cs(v));
    av_opt_set(obj, k.as_ptr(), v.as_ptr(), AV_OPT_SEARCH_CHILDREN as c_int) >= 0
}
