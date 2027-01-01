//! Dữ liệu dự án: danh sách video, vùng cắt, khung chat. Mọi thời điểm là micro giây tính từ đầu video gốc.
use crate::ff::*;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct MediaInfo {
    pub dur: i64,
    pub w: u32,
    pub h: u32,
    pub fps_num: i32,
    pub fps_den: i32,
    pub vcodec: String,
    pub pix: String,
    pub vkbps: u32,
    pub size: u64,
    pub acodec: String,
    pub arate: i32,
    pub ach: i32,
    pub akbps: u32,
    pub alpha: bool,
    /// các khung cách đều nhau (điều kiện để giữ nguyên hình gốc)
    #[serde(default)]
    pub cfr: bool,
    /// cách xoay khung gốc về đúng chiều; w và h ở trên đã là cỡ sau khi xoay
    #[serde(default)]
    pub turn: u8,
    #[serde(default)]
    pub hdr: bool,
    #[serde(default)]
    pub mtime: u64,
}
impl MediaInfo {
    pub fn fps(&self) -> f64 { self.fps_num as f64 / self.fps_den.max(1) as f64 }
    pub fn frame_us(&self) -> f64 { 1e6 / self.fps().max(1.0) }
    pub fn mb_at(&self, t: i64) -> f64 { self.size as f64 / 1e6 * t as f64 / self.dur.max(1) as f64 }
}

pub fn probe(path: &str) -> R<MediaInfo> {
    let meta = std::fs::metadata(path).map_err(|_| t!("Không thấy file {}", path))?;
    let i = Input::open(path)?;
    let v = i.best(AVMediaType::AVMEDIA_TYPE_VIDEO).ok_or(t!("File này không có hình"))?;
    let mut m = MediaInfo { size: meta.len(), dur: i.duration_us(), ..Default::default() };
    m.mtime = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    unsafe {
        let (s, p) = (i.stream(v), i.par(v));
        m.w = (*p).width as u32;
        m.h = (*p).height as u32;
        let mut fr = (*s).avg_frame_rate;
        if fr.num <= 0 || fr.den <= 0 { fr = (*s).r_frame_rate; }
        if fr.num <= 0 || fr.den <= 0 { fr = AVRational { num: 30, den: 1 }; }
        let (n, d) = nice_fps(fr.num as f64 / fr.den as f64).unwrap_or((fr.num, fr.den));
        m.fps_num = n;
        m.fps_den = d;
        m.vcodec = codec_name((*p).codec_id);
        m.pix = pix_name((*p).format);
        let desc = av_pix_fmt_desc_get((*p).format);
        m.alpha = !desc.is_null() && (*desc).flags & AV_PIX_FMT_FLAG_ALPHA as u64 != 0;
        if (*s).duration != NOPTS && (*s).duration > 0 {
            m.dur = rescale((*s).duration, (*s).time_base, US);
        }
        m.vkbps = ((*p).bit_rate / 1000).max(0) as u32;
        if let Some(a) = i.best(AVMediaType::AVMEDIA_TYPE_AUDIO) {
            let p = i.par(a);
            m.acodec = codec_name((*p).codec_id);
            m.arate = (*p).sample_rate;
            m.ach = (*p).ch_layout.nb_channels;
            m.akbps = ((*p).bit_rate / 1000).max(0) as u32;
        }
        if m.vkbps == 0 && m.dur > 0 {
            m.vkbps = ((m.size as f64 * 8.0 / (m.dur as f64 / 1e6)) / 1000.0) as u32;
            m.vkbps = m.vkbps.saturating_sub(m.akbps);
        }
        // kiểm tra các khung có cách đều nhau không, dựa vào bảng mục lục của file
        let n = i.index_len(v);
        let want = (m.dur as f64 / m.frame_us()).round() as i64;
        if n > 2 && n as i64 >= want * 8 / 10 {
            let ts: Vec<i64> = (0..n).filter_map(|k| i.index(v, k).map(|e| e.ts)).collect();
            let mut d: Vec<i64> = ts.windows(2).map(|w| w[1] - w[0]).collect();
            // nhịp thật của khung, không tính chỗ rớt mạng bị hụt khung (fps trung bình bị kéo thấp vì mấy chỗ đó)
            let mid = *d.clone().select_nth_unstable((n - 1) / 2).1 as f64;
            d.retain(|x| (*x as f64) > mid * 0.6 && (*x as f64) < mid * 1.5);
            let step = d.iter().sum::<i64>() as f64 / d.len().max(1) as f64;
            let odd = ts.len() - 1 - d.len();
            if step > 0.0 && odd <= 2 + n / 300 {
                if let Some((a, b)) = nice_fps((*s).time_base.den as f64 / ((*s).time_base.num as f64 * step)) { m.fps_num = a; m.fps_den = b; }
                // vài chỗ hụt khung thì vẫn coi là đều, lúc xuất sẽ tránh những chỗ đó
                m.cfr = true;
            } else if step > 0.0 {
                // máy quay tự giảm nhịp khi thiếu sáng: lấy nhịp chính, không lấy trung bình, kẻo video 30 fps xuất ra 25
                let f = (*s).time_base.den as f64 / ((*s).time_base.num as f64 * step);
                if f > m.fps() * 1.01 && f < 121.0 { (m.fps_num, m.fps_den) = nice_fps(f).unwrap_or_else(|| out_fps((f * 1000.0).round() as i32, 1000)); }
            }
        }
    }
    // video điện thoại cầm dọc thường lưu hình nằm ngang kèm cờ xoay
    m.turn = crate::mau::turn_of(&i, v);
    if m.turn & crate::mau::SWAP != 0 { (m.w, m.h) = (m.h, m.w); }
    m.hdr = crate::mau::is_hdr(i.par(v));
    if m.w == 0 || m.h == 0 || m.dur <= 0 { return Err(t!("Không đọc được cỡ hình hoặc thời lượng của file này").into()); }
    Ok(m)
}

/// đưa fps lẻ về số quen thuộc (29.97, 59.94…)
pub fn nice_fps(f: f64) -> Option<(i32, i32)> {
    for (n, d) in [(24000, 1001), (24, 1), (25, 1), (30000, 1001), (30, 1), (48, 1), (50, 1), (60000, 1001), (60, 1), (120, 1), (15, 1)] {
        if (f - n as f64 / d as f64).abs() < 0.005 { return Some((n, d)); }
    }
    None
}

/// Nhịp khung khi xuất: file quay điện thoại hay có nhịp lẻ (29,83...), đưa về nhịp chuẩn gần nhất.
pub fn out_fps(n: i32, d: i32) -> (i32, i32) {
    let f = n as f64 / d.max(1) as f64;
    if let Some(x) = nice_fps(f) { return x; }
    [(24, 1), (25, 1), (30, 1), (50, 1), (60, 1)].into_iter().min_by(|a, b| (a.0 as f64 - f).abs().total_cmp(&(b.0 as f64 - f).abs())).unwrap()
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Chat {
    pub path: String,
    pub info: MediaInfo,
    /// thời điểm trong video ứng với khung đầu của file chat
    pub offset: i64,
    /// góc trên trái của khung chat, theo tỉ lệ khung hình video
    pub x: f64,
    pub y: f64,
    /// bề ngang khung chat theo tỉ lệ bề ngang video
    pub w: f64,
    pub opacity: f32,
    pub on: bool,
    /// vùng thật sự có chữ (x0,y0,x1,y1 theo tỉ lệ khung chat), chỉ để vẽ khung kéo
    #[serde(default)]
    pub bbox: Option<[f64; 4]>,
}
impl Chat {
    /// chiều cao theo tỉ lệ chiều cao video
    pub fn h(&self, cw: f64, ch: f64) -> f64 { self.w * cw * self.info.h as f64 / self.info.w as f64 / ch }
    pub fn covers(&self, a: i64, b: i64) -> bool { self.on && self.opacity > 0.0 && b > self.offset && a < self.offset + self.info.dur }
    pub fn new(path: String, info: MediaInfo, offset: i64, v: &MediaInfo) -> Chat {
        let mut c = Chat { path, offset, x: 0.0, y: 0.0, w: 1.0, opacity: 1.0, on: true, bbox: None, info };
        c.reset_place(v);
        c
    }
    /// Vị trí mặc định: file cả khung hình thì phủ khít; file chỉ có khung chat thì góc trái dưới, đúng cỡ gốc.
    pub fn reset_place(&mut self, v: &MediaInfo) {
        let (cw, ch, vw, vh) = (self.info.w as f64, self.info.h as f64, v.w as f64, v.h as f64);
        if (cw / ch - vw / vh).abs() < 0.02 {
            (self.x, self.y, self.w) = (0.0, 0.0, 1.0);
        } else {
            let s = (0.9 * vw / cw).min(0.9 * vh / ch).min(1.0);
            self.w = cw * s / vw;
            self.x = 0.02;
            self.y = (1.0 - ch * s / vh - 0.03).max(0.0);
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Clip {
    pub path: String,
    pub info: MediaInfo,
    /// các vùng bị cắt bỏ, đã sắp xếp, không chồng nhau
    pub cuts: Vec<(i64, i64)>,
    pub chats: Vec<Chat>,
    #[serde(default)]
    pub sel: (Option<i64>, Option<i64>),
    #[serde(default)]
    pub cursor: i64,
}
impl Clip {
    pub fn new(path: String, info: MediaInfo) -> Clip { Clip { path, info, cuts: vec![], chats: vec![], sel: (None, None), cursor: 0 } }
    pub fn name(&self) -> String { file_name(&self.path) }
    pub fn dur(&self) -> i64 { self.info.dur }
    /// hai mốc đầu và cuối đoạn chọn; chưa đặt thì nằm ở đầu và cuối video
    pub fn marks(&self) -> (i64, i64) { (self.sel.0.unwrap_or(0), self.sel.1.unwrap_or(self.dur())) }
    /// đoạn đang chọn; None khi hai mốc vẫn ôm cả video
    pub fn selection(&self) -> Option<(i64, i64)> {
        let (a, b) = self.marks();
        if b > a && (a > 0 || b < self.dur()) { Some((a, b)) } else { None }
    }
    /// phần giữa hai mốc sẽ được xuất, trừ các đoạn đã cắt bỏ; mốc nằm gọn trong một vết cắt thì lấy nguyên đoạn đó
    pub fn chosen(&self) -> Vec<(i64, i64)> {
        let Some((a, b)) = self.selection() else { return vec![] };
        let v: Vec<_> = self.keeps().into_iter().map(|k| (k.0.max(a), k.1.min(b))).filter(|k| k.1 > k.0 + 1500).collect();
        if v.is_empty() { vec![(a, b)] } else { v }
    }
    /// hai mốc đã đặt mà video vẫn còn giữ phần nằm ngoài mốc
    pub fn marks_unused(&self) -> bool { self.selection().map(|(a, b)| self.keeps().iter().any(|k| k.0 < a - 1500 || k.1 > b + 1500)).unwrap_or(false) }
    pub fn add_cut(&mut self, a: i64, b: i64) {
        let (a, b) = (a.max(0), b.min(self.dur()));
        if b <= a { return; }
        self.cuts.push((a, b));
        self.normalize();
    }
    fn normalize(&mut self) {
        self.cuts.sort();
        let mut o: Vec<(i64, i64)> = vec![];
        for &(a, b) in &self.cuts {
            match o.last_mut() {
                Some(l) if a <= l.1 + 1500 => l.1 = l.1.max(b),
                _ => o.push((a, b)),
            }
        }
        self.cuts = o;
    }
    /// bỏ dấu cắt trong khoảng [a,b): phần đó được giữ lại
    pub fn uncut(&mut self, a: i64, b: i64) {
        let mut o = vec![];
        for &(x, y) in &self.cuts {
            if y <= a || x >= b { o.push((x, y)); continue; }
            if x < a { o.push((x, a)); }
            if y > b { o.push((b, y)); }
        }
        self.cuts = o;
    }
    pub fn trim_outside(&mut self, a: i64, b: i64) {
        self.add_cut(0, a);
        let d = self.dur();
        self.add_cut(b, d);
    }
    pub fn invert(&mut self) { self.cuts = self.keeps(); }
    /// các đoạn còn giữ
    pub fn keeps(&self) -> Vec<(i64, i64)> {
        let mut o = vec![];
        let mut p = 0;
        for &(a, b) in &self.cuts {
            if a > p + 1500 { o.push((p, a)); }
            p = p.max(b);
        }
        if self.dur() > p + 1500 { o.push((p, self.dur())); }
        o
    }
    pub fn out_dur(&self) -> i64 { self.keeps().iter().map(|k| k.1 - k.0).sum() }
    pub fn cut_at(&self, t: i64) -> Option<usize> { self.cuts.iter().position(|c| t >= c.0 - 500 && t < c.1 - 500) }
    /// thời điểm trong video xuất ứng với t của video gốc
    pub fn out_time(&self, t: i64) -> i64 { self.keeps().iter().map(|&(a, b)| (t.min(b) - a).max(0)).sum() }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct ExportCfg {
    pub codec: String,      // h264 | hevc
    pub container: String,  // mp4 | mov
    pub quality: String,    // fast | balanced | best
    pub rate_mode: String,  // youtube | small | high | custom
    pub custom_kbps: u32,
    pub size: String,       // source | 1080 | 1440 | 2160
    pub smart: bool,
    pub only_sel: bool,
    pub encoder: String,    // auto | tên bộ mã hóa
}
impl Default for ExportCfg {
    fn default() -> Self {
        ExportCfg { codec: "h264".into(), container: "mp4".into(), quality: "balanced".into(), rate_mode: "youtube".into(), custom_kbps: 16000, size: "source".into(), smart: true, only_sel: false, encoder: "auto".into() }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Project {
    pub clips: Vec<Clip>,
    pub active: usize,
    #[serde(default)]
    pub export: ExportCfg,
    #[serde(default)]
    pub file: Option<String>,
    #[serde(default)]
    pub last_out: Option<String>,
}
impl Project {
    pub fn clip(&self) -> Option<&Clip> { self.clips.get(self.active) }
    pub fn clip_mut(&mut self) -> Option<&mut Clip> { self.clips.get_mut(self.active) }
    pub fn out_dur(&self) -> i64 { self.clips.iter().map(|c| c.out_dur()).sum() }
    /// thời điểm t của video xuất nằm ở video nguồn nào, chỗ nào
    pub fn at_out(&self, mut t: i64) -> Option<(usize, i64)> {
        for (i, c) in self.clips.iter().enumerate() {
            for (a, b) in c.keeps() { if t < b - a { return Some((i, a + t)); } t -= b - a; }
        }
        None
    }
}

pub fn file_name(p: &str) -> String { Path::new(p).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.into()) }

// ---------------------------------------------------------------- tìm chat cùng tên
/// "1h02m00s" / "62m00s" / "1-02-00"… → micro giây
fn parse_tag(s: &str) -> Option<i64> {
    let (mut tot, mut n, mut any) = (0i64, None::<i64>, false);
    for c in s.chars() {
        if let Some(d) = c.to_digit(10) {
            n = Some(n.unwrap_or(0) * 10 + d as i64);
        } else {
            let v = n.take()?;
            tot += v * match c { 'h' => 3600, 'm' => 60, 's' => 1, _ => return None };
            any = true;
        }
    }
    if n.is_some() || !any { return None; }
    Some(tot * 1_000_000)
}
fn strip_ci<'a>(s: &'a str, suf: &str) -> Option<&'a str> {
    let i = s.len().checked_sub(suf.len())?;
    if s.is_char_boundary(i) && s[i..].eq_ignore_ascii_case(suf) { Some(&s[..i]) } else { None }
}
/// phần tên chung của video: bỏ _final và số " (1)"
pub fn video_base(stem: &str) -> String {
    let mut s = stem.trim();
    loop {
        let mut again = false;
        for suf in ["_final", "-final", " final"] {
            if let Some(x) = strip_ci(s, suf) { s = x.trim_end(); again = true; }
        }
        if s.ends_with(')') {
            if let Some(i) = s.rfind(" (") {
                if s[i + 2..s.len() - 1].chars().all(|c| c.is_ascii_digit()) && s.len() - i > 3 { s = s[..i].trim_end(); again = true; }
            }
        }
        if !again { break; }
    }
    s.to_lowercase()
}
/// (tên chung, thời điểm bắt đầu, tên có dấu hiệu là chat)
pub fn chat_base(stem: &str) -> (String, i64, bool) {
    let mut s = video_base(stem);
    let mut off = 0;
    let mut mark = false;
    // …_chat_overlay_1h02m00s-1h10m00s
    if let Some(i) = s.rfind("_chat_overlay") {
        let tail = s[i + "_chat_overlay".len()..].to_string();
        if tail.is_empty() {
            s.truncate(i);
            mark = true;
        } else if let Some(t) = tail.strip_prefix('_') {
            if let Some(o) = t.split('-').next().and_then(parse_tag) {
                off = o;
                s.truncate(i);
                mark = true;
            }
        }
    }
    if !mark {
        for suf in ["_live_chat", ".live_chat", "_livechat", " live chat", "_chat", "-chat", " chat", "_overlay"] {
            if let Some(x) = strip_ci(&s, suf) { s = x.trim_end().to_string(); mark = true; break; }
        }
    }
    (video_base(&s), off, mark)
}
/// mã YouTube trong "Tiêu đề [abcdefghijk]"
pub fn yt_id(name: &str) -> Option<String> {
    let mut best = None;
    for (i, _) in name.match_indices('[') {
        let id: String = name[i + 1..].chars().take_while(|c| *c != ']').collect();
        if id.len() == 11 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') && name[i + 1 + 11..].starts_with(']') { best = Some(id); }
    }
    best
}
pub struct ChatHit { pub path: PathBuf, pub offset: i64, pub exact: bool }
/// Các file chat khớp tên với video, trong cùng thư mục, các thư mục con một cấp và `more`.
pub fn find_chats(video: &Path, more: &[PathBuf]) -> Vec<ChatHit> {
    let Some(stem) = video.file_stem().map(|s| s.to_string_lossy().into_owned()) else { return vec![] };
    let base = video_base(&stem);
    let id = yt_id(&stem);
    let mut dirs: Vec<PathBuf> = vec![];
    if let Some(d) = video.parent() {
        dirs.push(d.into());
        if let Ok(rd) = std::fs::read_dir(d) { dirs.extend(rd.flatten().filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false)).map(|e| e.path()).take(60)); }
    }
    dirs.extend(more.iter().cloned());
    let mut seen = std::collections::HashSet::new();
    let mut hits = vec![];
    for d in dirs {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten().take(5000) {
            let p = e.path();
            let ext = p.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
            if !["mov", "mkv", "webm", "avi"].contains(&ext.as_str()) || p == video || !seen.insert(p.clone()) { continue; }
            let st = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            if st.ends_with(".partial") { continue; }
            let (cb, off, mark) = chat_base(&st);
            let same = cb == base;
            let same_id = id.is_some() && yt_id(&st) == id && mark;
            if same || same_id { hits.push(ChatHit { path: p, offset: off, exact: same }); }
        }
    }
    hits.sort_by_key(|h| (!h.exact, h.offset, h.path.clone()));
    hits
}

#[cfg(test)]
mod tests {
    use super::*;
    fn clip(d: i64) -> Clip { Clip::new("x.mp4".into(), MediaInfo { dur: d, w: 1920, h: 1080, fps_num: 30, fps_den: 1, ..Default::default() }) }
    #[test]
    fn hai_moc() {
        let d = 100_000_000;
        let mut c = clip(d);
        assert_eq!((c.marks(), c.selection()), ((0, d), None)); // mặc định ôm cả video, chưa phải là đoạn chọn
        c.sel = (Some(5), None);
        assert_eq!(c.selection(), Some((5, d)));
        c.sel = (None, Some(7));
        assert_eq!(c.selection(), Some((0, 7)));
        c.sel = (Some(0), Some(d));
        assert_eq!(c.selection(), None);
        c.sel = (Some(9), Some(9));
        assert_eq!(c.selection(), None);
    }
    #[test]
    fn chi_xuat_giua_moc() {
        let d = 100_000_000;
        let mut c = clip(d);
        assert!(!c.marks_unused()); // mốc còn ở đầu và cuối video thì không nhắc
        c.sel = (Some(10_000_000), Some(60_000_000));
        assert!(c.marks_unused());
        assert_eq!(c.chosen(), vec![(10_000_000, 60_000_000)]);
        // đoạn đã cắt nằm giữa hai mốc không được lọt vào file xuất
        c.add_cut(20_000_000, 30_000_000);
        c.add_cut(50_000_000, 70_000_000);
        assert_eq!(c.chosen(), vec![(10_000_000, 20_000_000), (30_000_000, 50_000_000)]);
        // đã cắt hết phần ngoài mốc thì không còn gì để nhắc
        c.trim_outside(10_000_000, 60_000_000);
        assert!(!c.marks_unused());
        // hai mốc nằm trong một vết cắt: xuất riêng đoạn đó
        c.sel = (Some(52_000_000), Some(55_000_000));
        assert_eq!(c.chosen(), vec![(52_000_000, 55_000_000)]);
        // mới dời một mốc cũng tính là đã chọn
        let mut c = clip(d);
        c.sel = (Some(5_000_000), None);
        assert!(c.marks_unused());
    }
    #[test]
    fn moc_ra_nguon() {
        // hai video, video đầu cắt bỏ giây 10 tới 30: mốc của bản xuất phải về đúng chỗ trong video nguồn
        let mut p = Project::default();
        let mut c = clip(60_000_000);
        c.add_cut(10_000_000, 30_000_000);
        p.clips = vec![c, clip(20_000_000)];
        assert_eq!([0, 9_000_000, 10_000_000, 39_000_000, 45_000_000, 60_000_000].map(|t| p.at_out(t)), [Some((0, 0)), Some((0, 9_000_000)), Some((0, 30_000_000)), Some((0, 59_000_000)), Some((1, 5_000_000)), None]);
    }
    #[test]
    fn cat() {
        let mut c = clip(100_000_000);
        c.add_cut(10_000_000, 20_000_000);
        c.add_cut(15_000_000, 30_000_000);
        c.add_cut(50_000_000, 60_000_000);
        assert_eq!(c.cuts, vec![(10_000_000, 30_000_000), (50_000_000, 60_000_000)]);
        assert_eq!(c.out_dur(), 70_000_000);
        assert_eq!(c.out_time(35_000_000), 15_000_000);
        c.uncut(12_000_000, 14_000_000);
        assert_eq!(c.cuts.len(), 3);
        let k = c.keeps();
        c.invert();
        assert_eq!(c.cuts, k);
        c.invert();
        c.cuts.clear();
        c.trim_outside(5_000_000, 7_000_000);
        assert_eq!(c.keeps(), vec![(5_000_000, 7_000_000)]);
    }
    #[test]
    fn ten() {
        assert_eq!(chat_base("Buổi A [abcdefghijk]_chat_overlay"), ("buổi a [abcdefghijk]".into(), 0, true));
        assert_eq!(chat_base("2611_chat_overlay_1h02m00s-1h10m00s"), ("2611".into(), 3720_000_000, true));
        assert_eq!(chat_base("2611"), ("2611".into(), 0, false));
        assert_eq!(video_base("2611_final"), "2611");
        assert_eq!(video_base("2611_final (1)"), "2611");
        assert_eq!(yt_id("Buổi [x] [abc-efg_ijk]_final").as_deref(), Some("abc-efg_ijk"));
    }
}
