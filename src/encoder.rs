//! Bộ mã hóa: NVENC trong app, NVENC qua ffmpeg có sẵn trong máy, AMF, cuối cùng là CPU (x264).
use crate::ff::*;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::os::raw::{c_int, c_void};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::ptr;
use std::sync::mpsc::{sync_channel, Receiver};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EncCfg {
    /// h264_nvenc | hevc_nvenc | h264_amf | hevc_amf | libx264 | ext:h264_nvenc | ext:hevc_nvenc
    pub name: String,
    pub w: i32,
    pub h: i32,
    pub fps: (i32, i32),
    pub kbps: u32,
    pub max_kbps: u32,
    pub quality: String,
    pub ffmpeg: Option<String>,
    pub m709: bool,
}
pub struct EncPkt { pub pts: i64, pub key: bool, pub data: Packet }

/// các tùy chọn chung cho cả bộ mã hóa trong app lẫn ffmpeg ngoài
fn options(c: &EncCfg, codec: &str) -> Vec<(&'static str, String)> {
    let mut o: Vec<(&'static str, String)> = vec![];
    if codec.ends_with("_nvenc") {
        let (p, mp, la) = match c.quality.as_str() { "fast" => ("p3", "disabled", "0"), "best" => ("p7", "fullres", "32"), _ => ("p5", "qres", "16") };
        o.push(("preset", p.into()));
        o.push(("tune", "hq".into()));
        o.push(("rc", "vbr".into()));
        o.push(("multipass", mp.into()));
        if la != "0" { o.push(("rc-lookahead", la.into())); }
        o.push(("spatial-aq", "1".into()));
        o.push(("temporal-aq", "1".into()));
        o.push(("aq-strength", "8".into()));
        o.push(("b_ref_mode", if codec.starts_with("hevc") { "disabled" } else { "middle" }.into()));
        o.push(("strict_gop", "1".into()));
        o.push(("profile", if codec.starts_with("hevc") { "main" } else { "high" }.into()));
        if codec.starts_with("h264") { o.push(("coder", "cabac".into())); }
    } else if codec.ends_with("_amf") {
        o.push(("usage", "transcoding".into()));
        o.push(("quality", match c.quality.as_str() { "fast" => "speed", "best" => "quality", _ => "balanced" }.into()));
        o.push(("rc", "vbr_peak".into()));
        o.push(("profile", if codec.starts_with("hevc") { "main" } else { "high" }.into()));
    } else {
        o.push(("preset", match c.quality.as_str() { "fast" => "ultrafast", "best" => "medium", _ => "veryfast" }.into()));
        o.push(("profile", "high".into()));
        o.push(("x264-params", "open-gop=0:scenecut=40".into()));
    }
    o
}
fn gop(c: &EncCfg) -> i32 { ((c.fps.0 as f64 / c.fps.1 as f64) / 2.0).round().max(1.0) as i32 }

pub enum Encoder { Lib(LibEnc), Ext(ExtEnc) }
impl Encoder {
    pub fn open(c: &EncCfg) -> R<Encoder> {
        match c.name.strip_prefix("ext:") {
            Some(n) => ExtEnc::open(c, n).map(Encoder::Ext),
            None => LibEnc::open(c).map(Encoder::Lib),
        }
    }
    /// SPS/PPS (dạng Annex B)
    pub fn extradata(&self) -> Vec<u8> { match self { Encoder::Lib(e) => e.extradata(), Encoder::Ext(e) => e.extra.clone() } }
    pub fn delay(&self) -> i64 { match self { Encoder::Lib(e) => unsafe { (*e.ctx).has_b_frames as i64 }, Encoder::Ext(_) => 2 } }
    /// gửi một khung (pts tính bằng số thứ tự khung); None = xả nốt
    pub fn send(&mut self, f: Option<&Frame>, out: &mut Vec<EncPkt>) -> R<()> { match self { Encoder::Lib(e) => e.send(f, out), Encoder::Ext(e) => e.send(f, out) } }
}

pub struct LibEnc { ctx: *mut AVCodecContext }
unsafe impl Send for LibEnc {}
impl LibEnc {
    /// card đời cũ có thể thiếu vài tính năng: bỏ bớt tùy chọn nâng cao rồi thử lại
    fn open(c: &EncCfg) -> R<LibEnc> {
        LibEnc::open_level(c, 0).or_else(|e| if c.name == "libx264" { Err(e) } else { LibEnc::open_level(c, 1).or_else(|_| LibEnc::open_level(c, 2)).map_err(|_| e) })
    }
    fn open_level(c: &EncCfg, level: u8) -> R<LibEnc> {
        unsafe {
            let n = cs(&c.name);
            let codec = avcodec_find_encoder_by_name(n.as_ptr());
            if codec.is_null() { return Err(t!("không có bộ mã hóa {}", c.name)); }
            let ctx = avcodec_alloc_context3(codec);
            let e = LibEnc { ctx };
            (*ctx).width = c.w;
            (*ctx).height = c.h;
            (*ctx).pix_fmt = AVPixelFormat::AV_PIX_FMT_NV12;
            (*ctx).time_base = AVRational { num: c.fps.1, den: c.fps.0 };
            (*ctx).framerate = AVRational { num: c.fps.0, den: c.fps.1 };
            (*ctx).sample_aspect_ratio = AVRational { num: 1, den: 1 };
            (*ctx).bit_rate = c.kbps as i64 * 1000;
            (*ctx).rc_max_rate = c.max_kbps as i64 * 1000;
            (*ctx).rc_buffer_size = (c.max_kbps as i64 * 1500).min(i32::MAX as i64) as c_int;
            (*ctx).gop_size = gop(c);
            (*ctx).max_b_frames = if c.name.starts_with("hevc_amf") || level == 2 { 0 } else { 2 };
            (*ctx).flags |= (AV_CODEC_FLAG_GLOBAL_HEADER | AV_CODEC_FLAG_CLOSED_GOP) as c_int;
            (*ctx).color_range = AVColorRange::AVCOL_RANGE_MPEG;
            if c.m709 {
                (*ctx).colorspace = AVColorSpace::AVCOL_SPC_BT709;
                (*ctx).color_primaries = AVColorPrimaries::AVCOL_PRI_BT709;
                (*ctx).color_trc = AVColorTransferCharacteristic::AVCOL_TRC_BT709;
            } else {
                (*ctx).colorspace = AVColorSpace::AVCOL_SPC_SMPTE170M;
                (*ctx).color_primaries = AVColorPrimaries::AVCOL_PRI_SMPTE170M;
                (*ctx).color_trc = AVColorTransferCharacteristic::AVCOL_TRC_SMPTE170M;
            }
            if c.name == "libx264" { (*ctx).thread_count = 0; }
            for (k, v) in options(c, &c.name) {
                if level > 0 && ["b_ref_mode", "temporal-aq", "rc-lookahead", "multipass"].contains(&k) { continue; }
                set_opt((*ctx).priv_data, k, &v);
            }
            chk(avcodec_open2(ctx, codec, ptr::null_mut()), &t!("mở bộ mã hóa {}", c.name))?;
            Ok(e)
        }
    }
    fn extradata(&self) -> Vec<u8> {
        unsafe { if (*self.ctx).extradata.is_null() { vec![] } else { std::slice::from_raw_parts((*self.ctx).extradata, (*self.ctx).extradata_size as usize).to_vec() } }
    }
    fn send(&mut self, f: Option<&Frame>, out: &mut Vec<EncPkt>) -> R<()> {
        loop {
            let r = unsafe { avcodec_send_frame(self.ctx, f.map(|f| f.0 as *const _).unwrap_or(ptr::null())) };
            if r < 0 && r != EAGAIN { return Err(t!("mã hóa: {}", err(r))); }
            loop {
                let p = Packet::new();
                let q = unsafe { avcodec_receive_packet(self.ctx, p.0) };
                if q == EAGAIN { break; }
                if q == EOF { return Ok(()); }
                chk(q, t!("mã hóa"))?;
                out.push(EncPkt { pts: unsafe { (*p.0).pts }, key: p.key(), data: p });
            }
            if r != EAGAIN { return Ok(()); }
        }
    }
}
impl Drop for LibEnc {
    fn drop(&mut self) { unsafe { avcodec_free_context(&mut self.ctx) } }
}

// ---------------------------------------------------------------- ffmpeg.exe có sẵn trong máy
pub struct ExtEnc { child: Child, stdin: Option<ChildStdin>, rx: Receiver<Result<EncPkt, String>>, extra: Vec<u8>, base: Option<i64>, early: Vec<EncPkt> }

struct PipeSrc { r: std::process::ChildStdout }
unsafe extern "C" fn pipe_read(o: *mut c_void, buf: *mut u8, n: c_int) -> c_int {
    let s = &mut *(o as *mut PipeSrc);
    match s.r.read(std::slice::from_raw_parts_mut(buf, n as usize)) { Ok(0) => EOF, Ok(k) => k as c_int, Err(_) => -5 }
}
pub fn no_window(c: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    c
}
impl ExtEnc {
    fn open(c: &EncCfg, codec: &str) -> R<ExtEnc> {
        let exe = c.ffmpeg.clone().ok_or(t!("chưa thấy ffmpeg trong máy"))?;
        let mut a: Vec<String> = ["-hide_banner", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "nv12", "-s"].iter().map(|s| s.to_string()).collect();
        a.push(format!("{}x{}", c.w, c.h));
        a.extend(["-framerate".into(), format!("{}/{}", c.fps.0, c.fps.1), "-i".into(), "pipe:0".into(), "-c:v".into(), codec.into()]);
        for (k, v) in options(c, codec) { a.extend([format!("-{k}"), v]); }
        let spc = if c.m709 { "bt709" } else { "smpte170m" };
        a.extend([
            "-b:v".into(), format!("{}k", c.kbps), "-maxrate".into(), format!("{}k", c.max_kbps), "-bufsize".into(), format!("{}k", c.max_kbps as u64 * 3 / 2), "-g".into(), gop(c).to_string(), "-bf".into(), "2".into(), "-flags".into(), "+cgop".into(),
            "-color_range".into(), "tv".into(), "-colorspace".into(), spc.into(), "-color_primaries".into(), spc.into(), "-color_trc".into(), spc.into(), "-f".into(), "nut".into(), "pipe:1".into(),
        ]);
        let mut cmd = Command::new(&exe);
        cmd.args(&a).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        let mut child = no_window(&mut cmd).spawn().map_err(|e| t!("không chạy được ffmpeg: {}", e))?;
        let stdin = child.stdin.take();
        let r = child.stdout.take().unwrap();
        let (tx, rx) = sync_channel(64);
        let tb = AVRational { num: c.fps.1, den: c.fps.0 };
        std::thread::spawn(move || unsafe {
            let mut src = Box::new(PipeSrc { r });
            let buf = av_malloc(1 << 16) as *mut u8;
            let mut io = avio_alloc_context(buf, 1 << 16, 0, &mut *src as *mut PipeSrc as *mut c_void, Some(pipe_read), None, None);
            let mut ctx = avformat_alloc_context();
            (*ctx).pb = io;
            let nut = cs("nut");
            let mut ok = avformat_open_input(&mut ctx, ptr::null(), av_find_input_format(nut.as_ptr()), ptr::null_mut()) >= 0;
            if ok && (*ctx).nb_streams == 0 { ok = false; }
            if ok {
                let s = *(*ctx).streams;
                let par = (*s).codecpar;
                // gói đầu tiên mang theo SPS/PPS
                let ex = if (*par).extradata.is_null() { vec![] } else { std::slice::from_raw_parts((*par).extradata, (*par).extradata_size as usize).to_vec() };
                if let Ok(mut p) = Packet::from_bytes(&ex) { (*p.0).pts = i64::MIN + 1; let _ = tx.send(Ok(EncPkt { pts: -1, key: false, data: p.take() })); }
                loop {
                    let p = Packet::new();
                    if av_read_frame(ctx, p.0) < 0 { break; }
                    let pts = av_rescale_q_rnd((*p.0).pts, (*s).time_base, tb, AVRounding::AV_ROUND_NEAR_INF);
                    if tx.send(Ok(EncPkt { pts, key: p.key(), data: p })).is_err() { break; }
                }
                avformat_close_input(&mut ctx);
            } else {
                let _ = tx.send(Err(t!("ffmpeg trong máy không mã hóa được").into()));
            }
            if !io.is_null() { av_freep(&mut (*io).buffer as *mut _ as *mut c_void); avio_context_free(&mut io); }
            drop(src);
        });
        Ok(ExtEnc { child, stdin, rx, extra: vec![], base: None, early: vec![] })
    }
    fn take(&mut self, m: Result<EncPkt, String>) -> R<()> {
        let mut p = m?;
        if p.pts == -1 { self.extra = p.data.data().to_vec(); return Ok(()); }
        p.pts += self.base.unwrap_or(0);
        self.early.push(p);
        Ok(())
    }
    fn send(&mut self, f: Option<&Frame>, out: &mut Vec<EncPkt>) -> R<()> {
        if let Some(f) = f {
            if self.base.is_none() { self.base = Some(unsafe { (*f.0).pts }); }
            let si = self.stdin.as_mut().ok_or(t!("ffmpeg đã đóng"))?;
            let (w, h) = (f.w(), f.h());
            let mut b = Vec::with_capacity(w * h * 3 / 2);
            for (p, n) in [(0, h), (1, h / 2)] {
                let (d, st) = (f.plane(p, n), f.stride(p));
                if st == w { b.extend_from_slice(&d[..w * n]); } else { for y in 0..n { b.extend_from_slice(&d[y * st..y * st + w]); } }
            }
            si.write_all(&b).map_err(|_| t!("ffmpeg trong máy dừng giữa chừng").to_string())?;
            while let Ok(m) = self.rx.try_recv() { self.take(m)?; }
        } else {
            self.stdin = None;
            while let Ok(m) = self.rx.recv() { self.take(m)?; }
            let st = self.child.wait().map_err(|e| e.to_string())?;
            if !st.success() { return Err(t!("ffmpeg trong máy báo lỗi khi mã hóa").into()); }
        }
        out.append(&mut self.early);
        Ok(())
    }
}
impl Drop for ExtEnc {
    fn drop(&mut self) { self.stdin = None; let _ = self.child.kill(); let _ = self.child.wait(); }
}

/// Tìm ffmpeg có sẵn: chỗ người dùng chỉ, PATH, winget, cạnh app, vài thư mục quen thuộc.
pub fn find_ffmpeg(user: Option<&str>) -> Option<PathBuf> {
    let exe = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };
    let mut c: Vec<PathBuf> = vec![];
    if let Some(u) = user.filter(|u| !u.is_empty()) { c.push(u.into()); c.push(Path::new(u).join(exe)); c.push(Path::new(u).join("bin").join(exe)); }
    if let Some(p) = std::env::var_os("PATH") { c.extend(std::env::split_paths(&p).map(|d| d.join(exe))); }
    if let Some(d) = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.to_path_buf())) { c.push(d.join(exe)); c.push(d.join("ffmpeg").join("bin").join(exe)); }
    if let Some(l) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        let w = l.join("Microsoft").join("WinGet");
        c.push(w.join("Links").join(exe));
        if let Ok(rd) = std::fs::read_dir(w.join("Packages")) {
            for e in rd.flatten().filter(|e| e.file_name().to_string_lossy().to_lowercase().contains("ffmpeg")) {
                c.push(e.path().join(exe));
                if let Ok(r2) = std::fs::read_dir(e.path()) { c.extend(r2.flatten().map(|x| x.path().join("bin").join(exe))); }
            }
        }
    }
    for d in ["C:\\ffmpeg\\bin", "C:\\ffmpeg", "C:\\Program Files\\ffmpeg\\bin", "C:\\ProgramData\\chocolatey\\bin"] { c.push(Path::new(d).join(exe)); }
    c.into_iter().find(|p| p.is_file())
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Hardware { pub encoders: Vec<String>, pub decode: String, pub ffmpeg: Option<String>, pub notes: Vec<String> }

/// Thử thật từng bộ mã hóa bằng cách nén vài khung.
pub fn probe_hardware(ffmpeg: Option<&str>) -> Hardware {
    let ff = find_ffmpeg(ffmpeg).map(|p| p.to_string_lossy().into_owned());
    let mut h = Hardware { decode: best_hw().name().into(), ffmpeg: ff.clone(), ..Default::default() };
    for n in ["h264_nvenc", "hevc_nvenc", "ext:h264_nvenc", "ext:hevc_nvenc", "h264_amf", "hevc_amf", "libx264"] {
        // ffmpeg ngoài chỉ là đường dự phòng, khỏi thử nếu NVENC trong app đã chạy
        if let Some(x) = n.strip_prefix("ext:") { if ff.is_none() || h.encoders.iter().any(|e| e == x) { continue; } }
        let c = EncCfg { name: n.into(), w: 1280, h: 720, fps: (30, 1), kbps: 5000, max_kbps: 7500, quality: "balanced".into(), ffmpeg: ff.clone(), m709: true };
        match try_encoder(&c) { Ok(()) => h.encoders.push(n.into()), Err(e) => { let f = crate::nhatky::ff_lines(); h.notes.push(if f.is_empty() { format!("{n}: {e}") } else { format!("{n}: {e}\n{f}") }) } }
    }
    h
}
pub fn try_encoder(c: &EncCfg) -> R<()> {
    let mut e = Encoder::open(c)?;
    let mut out = vec![];
    for i in 0..40 {
        let mut f = Frame::video(AVPixelFormat::AV_PIX_FMT_NV12, c.w, c.h)?;
        let h = c.h as usize;
        f.plane_mut(0, h).fill(16 + (i * 5) as u8);
        f.plane_mut(1, h / 2).fill(128);
        unsafe { (*f.0).pts = i };
        e.send(Some(&f), &mut out)?;
    }
    e.send(None, &mut out)?;
    if out.len() != 40 { return Err(t!("ra {} khung thay vì 40", out.len())); }
    if e.extradata().is_empty() { return Err(t!("thiếu thông tin đầu luồng").into()); }
    Ok(())
}
/// chọn bộ mã hóa tốt nhất cho định dạng
pub fn choose(h: &Hardware, codec: &str) -> Option<String> {
    let order: &[&str] = if codec == "hevc" { &["hevc_nvenc", "ext:hevc_nvenc", "hevc_amf"] } else { &["h264_nvenc", "ext:h264_nvenc", "h264_amf", "libx264"] };
    order.iter().find(|n| h.encoders.iter().any(|e| e == *n)).map(|s| s.to_string())
}
pub fn pretty(n: &str) -> String {
    match n {
        "h264_nvenc" => "Card NVIDIA (NVENC H.264)".into(),
        "hevc_nvenc" => "Card NVIDIA (NVENC H.265)".into(),
        "ext:h264_nvenc" => t!("Card NVIDIA qua ffmpeg của máy (H.264)").into(),
        "ext:hevc_nvenc" => t!("Card NVIDIA qua ffmpeg của máy (H.265)").into(),
        "h264_amf" => "Card AMD (H.264)".into(),
        "hevc_amf" => "Card AMD (H.265)".into(),
        "libx264" => t!("CPU (x264, chậm)").into(),
        x => x.into(),
    }
}

/// Mức bitrate SDR trong bảng khuyến nghị tải lên của YouTube (kbps): fps thường / fps cao
pub fn youtube_kbps(w: u32, h: u32, fps: f64) -> u32 {
    let s = w.min(h).max((w.max(h) as f64 * 9.0 / 16.0) as u32);
    let t = [(360, 1000, 1500), (480, 2500, 4000), (720, 5000, 7500), (1080, 8000, 12000), (1440, 16000, 24000), (2160, 45000, 68000)];
    let r = t.iter().find(|x| s <= x.0 + x.0 / 12).unwrap_or(&(4320, 160_000, 240_000));
    if fps > 31.0 { r.2 } else { r.1 }
}
/// quy bitrate nguồn về mức H.264 tương đương
pub fn h264_equiv(codec: &str, kbps: u32) -> f64 {
    kbps as f64 * match codec { "av1" => 1.8, "hevc" | "vp9" => 1.5, _ => 1.0 }
}
/// Bitrate đích: theo bảng YouTube; nguồn dày hơn thì nâng theo nguồn, tối đa gấp đôi bảng.
pub fn target_kbps(codec: &str, w: u32, h: u32, fps: f64, src: &[(String, u32, u32, u32)]) -> u32 {
    let rec = youtube_kbps(w, h, fps) as f64;
    let area = (w as f64 * h as f64).max(1.0);
    let eq = src.iter().map(|(c, k, sw, sh)| h264_equiv(c, *k) * (area / (*sw as f64 * *sh as f64).max(1.0)).min(1.0)).fold(0.0, f64::max);
    let t = eq.clamp(rec, rec * 2.0);
    (if codec == "hevc" { t * 0.7 } else { t } / 100.0).round() as u32 * 100
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bitrate() {
        assert_eq!(youtube_kbps(2560, 1440, 30.0), 16000);
        assert_eq!(youtube_kbps(1920, 1080, 60.0), 12000);
        assert_eq!(target_kbps("h264", 2560, 1440, 30.0, &[("h264".into(), 15000, 2560, 1440)]), 16000);
        assert_eq!(target_kbps("h264", 1920, 1080, 30.0, &[("av1".into(), 3000, 1920, 1080)]), 8000);
        assert_eq!(target_kbps("h264", 1920, 1080, 30.0, &[("h264".into(), 12000, 1920, 1080)]), 12000);
    }
}
