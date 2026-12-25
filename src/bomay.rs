//! Gọi bộ máy làm timeline cài riêng trên máy: chạy lệnh ở luồng nền, đọc từng dòng JSON, giữ thứ tự các lệnh.
//! Talks to the separately installed timeline engine: one JSON object per line on stdout.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// cứ 30 phút thử lại các video đang chờ phụ đề hoặc chờ Claude
fn every() -> Duration {
    #[cfg(not(windows))]
    if let Some(s) = std::env::var("PEW_TT_EVERY").ok().and_then(|v| v.parse().ok()) { return Duration::from_secs(s); }
    Duration::from_secs(30 * 60)
}

// ------------------------------------------------------------ nối với bộ máy
#[derive(Clone, PartialEq, Debug)]
pub enum Conf { None, NewVer, Ok(Vec<String>) }
/// đọc cong-app.json trong thư mục người dùng chọn
pub fn conf(dir: &str) -> Conf {
    if dir.trim().is_empty() { return Conf::None; }
    std::fs::read_to_string(Path::new(dir.trim()).join("cong-app.json")).map(|t| conf_of(&t)).unwrap_or(Conf::None)
}
fn conf_of(t: &str) -> Conf {
    let v: Value = serde_json::from_str(t.trim_start_matches('\u{feff}')).unwrap_or(Value::Null);
    match v["phien_ban"].as_i64() { Some(1) => {} Some(_) => return Conf::NewVer, None => return Conf::None }
    let c: Vec<String> = v["chay"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    if c.first().map(|s| s.is_empty()).unwrap_or(true) { Conf::None } else { Conf::Ok(c) }
}

// ------------------------------------------------------------ một video
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum St { ChoLam, CanNgay, ChoPhuDe, ChoClaude, Loi, CanXem, SanSang, DaDuyet, DaDang, BoQua, La }
pub const STATES: [(&str, St); 10] = [("cho-lam", St::ChoLam), ("can-ngay", St::CanNgay), ("cho-phu-de", St::ChoPhuDe), ("cho-claude", St::ChoClaude), ("loi", St::Loi), ("can-xem", St::CanXem), ("san-sang", St::SanSang), ("da-duyet", St::DaDuyet), ("da-dang", St::DaDang), ("bo-qua", St::BoQua)];
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Nut { LamNgay, BoQua, Ngay, ThuLai, DungFile, Duyet, LamLai, Day, Chep, MoVideo }
impl St {
    pub fn of(s: &str) -> St { STATES.iter().find(|x| x.0 == s).map(|x| x.1).unwrap_or(St::La) }
    /// Nút hiện ở mỗi trạng thái. Day là đẩy sang app PewPew Tracker, nơi giữ kết nối YouTube (noi.rs).
    pub fn nut(self) -> &'static [Nut] {
        match self {
            St::ChoLam => &[Nut::LamNgay, Nut::BoQua],
            St::CanNgay => &[Nut::Ngay],
            St::ChoPhuDe => &[Nut::ThuLai, Nut::DungFile],
            St::ChoClaude | St::Loi => &[Nut::ThuLai],
            St::CanXem | St::SanSang => &[Nut::Duyet, Nut::LamLai],
            St::DaDuyet => &[Nut::Day, Nut::Chep],
            St::DaDang => &[Nut::MoVideo],
            St::BoQua | St::La => &[],
        }
    }
}
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Ten { pub nghe: String, pub dung: String, pub moc: String }
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Y { pub moc: String, pub giay: f64, pub chu: String, pub goi_y: String }
#[derive(Clone, PartialEq, Debug)]
pub struct Video {
    pub id: String, pub youtube_id: Option<String>, pub st: St, pub st_chu: String, pub loi: String,
    pub goc: String, pub loai: String, pub do_dai: f64, pub canh_bao: Vec<String>,
    pub timeline: String, pub tieu_de: String, pub goi_y: Vec<String>, pub ten: Vec<Ten>, pub y: Vec<Y>,
}
impl Video {
    /// khoá thiếu, null hay lạ đều bỏ qua, chỉ bắt buộc có id
    pub fn of(v: &Value) -> Option<Video> {
        let s = |v: &Value, k: &str| match &v[k] { Value::String(s) => s.clone(), Value::Number(n) => n.to_string(), _ => String::new() };
        let l = |k: &str| v[k].as_array().cloned().unwrap_or_default();
        let ls = |k: &str| l(k).iter().filter_map(|x| x.as_str()).filter(|x| !x.trim().is_empty()).map(String::from).collect::<Vec<_>>();
        let id = s(v, "id");
        if id.is_empty() { return None; }
        let st_chu = s(v, "trang_thai");
        Some(Video {
            id, youtube_id: Some(s(v, "youtube_id")).filter(|x| !x.is_empty()), st: St::of(&st_chu), st_chu, loi: s(v, "loi"),
            goc: s(v, "tieu_de_goc"), loai: s(v, "loai"), do_dai: v["do_dai"].as_f64().unwrap_or(0.0), canh_bao: ls("canh_bao"),
            timeline: s(v, "timeline_chu").replace("\r\n", "\n"), tieu_de: s(v, "tieu_de"), goi_y: ls("goi_y_tieu_de"),
            ten: l("ten_hoi").iter().map(|x| Ten { nghe: s(x, "nghe_thanh"), dung: s(x, "dung"), moc: s(x, "moc") }).filter(|x| !x.nghe.is_empty()).collect(),
            y: l("y_noi_bat").iter().map(|x| Y { moc: s(x, "moc"), giay: x["giay"].as_f64().or_else(|| moc(&s(x, "moc")).map(|m| m as f64)).unwrap_or(-1.0), chu: s(x, "chu"), goi_y: s(x, "goi_y") }).filter(|x| !x.chu.is_empty() || !x.goi_y.is_empty()).collect(),
        })
    }
    pub fn ten_hien(&self) -> &str { [&self.tieu_de, &self.goc].into_iter().find(|s| !s.trim().is_empty()).unwrap_or(&self.id) }
    pub fn dang_cho(&self) -> bool { matches!(self.st, St::ChoPhuDe | St::ChoClaude) }
}
pub fn videos(v: &Value) -> Vec<Video> { v["video"].as_array().map(|a| a.iter().filter_map(Video::of).collect()).unwrap_or_default() }
/// mốc giờ ở đầu dòng, "8:17" hay "1:05:10", ra giây
pub fn moc(line: &str) -> Option<i64> {
    let l = line.trim_start();
    let n = l.find(|c: char| !c.is_ascii_digit() && c != ':').unwrap_or(l.len());
    let p: Vec<&str> = l[..n].split(':').collect();
    if !(2..=3).contains(&p.len()) || p.iter().any(|x| x.is_empty() || x.len() > 3) || p[1..].iter().any(|x| x.len() != 2) { return None; }
    if l[n..].starts_with(|c: char| c.is_alphanumeric()) { return None; }
    let v: Vec<i64> = p.iter().filter_map(|x| x.parse().ok()).collect();
    if v[1..].iter().any(|x| *x > 59) { return None; }
    Some(v.iter().fold(0, |a, x| a * 60 + x))
}

// ------------------------------------------------------------ lệnh
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub enum O { TieuDe, Timeline }
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub enum Viec {
    KiemTra, Ds,
    Lam { nguon: String, ngay: Option<String>, video: Option<String>, lam_lai: bool },
    /// tu_dong: hỏi danh sách trước, chỉ chạy khi có video đang chờ (lúc mở app và mỗi 30 phút)
    LamTiep { tu_dong: bool },
    Quet, Duyet(String), BoQua(String),
    Luu { id: String, o: O, chu: String },
    TenHoi { id: String, nghe: String, dung: String },
    /// làm từ phụ đề mà Tracker vừa tải, cho dòng `hang` đang chờ phụ đề của video `yid`
    PhuDe { hang: String, yid: String, file: String, ngay: Option<String>, loai: Option<String>, dai: Option<i64> },
    GanLink { id: String, yid: String },
    DaDang(String),
}
impl Viec {
    /// lệnh nặng chạy lần lượt, bộ máy chỉ nhận mỗi lúc một lệnh
    pub fn nang(&self) -> bool { matches!(self, Viec::Lam { .. } | Viec::LamTiep { .. } | Viec::Quet | Viec::Duyet(_) | Viec::PhuDe { .. }) }
    pub fn id(&self) -> Option<&str> { match self { Viec::Lam { nguon: s, .. } | Viec::Duyet(s) | Viec::BoQua(s) | Viec::Luu { id: s, .. } | Viec::TenHoi { id: s, .. } | Viec::PhuDe { hang: s, .. } | Viec::GanLink { id: s, .. } | Viec::DaDang(s) => Some(s), _ => None } }
    pub fn lenh(&self, dai: Option<i64>) -> Vec<String> {
        let v = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        match self {
            Viec::KiemTra => v(&["kiem-tra"]),
            Viec::Ds => v(&["ds"]),
            Viec::LamTiep { .. } => v(&["lam-tiep"]),
            Viec::Quet => v(&["quet"]),
            Viec::Duyet(id) => v(&["duyet", id]),
            Viec::BoQua(id) => v(&["bo-qua", id]),
            Viec::Luu { id, .. } => v(&["luu", id]),
            Viec::TenHoi { id, .. } => v(&["ten", id]),
            Viec::GanLink { id, yid } => v(&["gan-link", id, &format!("https://www.youtube.com/watch?v={yid}")]),
            Viec::DaDang(id) => v(&["da-dang", id]),
            Viec::PhuDe { file, ngay, loai, dai, .. } => {
                let mut o = v(&["lam", file]);
                if let Some(n) = ngay { o.extend(v(&["--ngay", n])); }
                if let Some(l) = loai { o.extend(v(&["--loai", l])); }
                if let Some(d) = dai { o.extend(v(&["--dai", &d.to_string()])); }
                o
            }
            Viec::Lam { nguon, ngay, video, lam_lai } => {
                let mut o = v(&["lam", nguon]);
                if let Some(n) = ngay { o.extend(v(&["--ngay", n])); }
                if let Some(f) = video { o.extend(v(&["--video", f])); if let Some(d) = dai { o.extend(v(&["--dai", &d.to_string()])); } }
                if *lam_lai { o.push("--lam-lai".into()); }
                o
            }
        }
    }
    pub fn vao(&self) -> Option<String> {
        match self {
            Viec::Luu { o: O::TieuDe, chu, .. } => Some(json!({ "tieu_de": chu }).to_string()),
            Viec::Luu { o: O::Timeline, chu, .. } => Some(json!({ "timeline_chu": chu }).to_string()),
            Viec::TenHoi { nghe, dung, .. } => Some(json!({ "nghe_thanh": nghe, "dung": dung }).to_string()),
            _ => None,
        }
    }
    fn han(&self) -> Duration { Duration::from_secs(60 * match self { Viec::Lam { .. } | Viec::PhuDe { .. } => 40, Viec::LamTiep { .. } => 180, Viec::Quet | Viec::Duyet(_) => 10, _ => 2 }) }
}
#[derive(Clone, PartialEq, Debug)]
pub struct Hong { pub ma: String, pub loi: String }
fn hong(ma: &str, loi: impl Into<String>) -> Hong { Hong { ma: ma.into(), loi: loi.into() } }

#[derive(PartialEq, Debug)]
enum Dong { Buoc(String), Het(Result<Value, Hong>), Khac }
fn dong(l: &str) -> Dong {
    let Ok(v) = serde_json::from_str::<Value>(l.trim().trim_start_matches('\u{feff}')) else { return Dong::Khac };
    match v["loai"].as_str() {
        Some("tien_do") => Dong::Buoc(v["chu"].as_str().unwrap_or("").into()),
        Some("ket_qua") if v["ok"].as_bool() == Some(true) => Dong::Het(Ok(v["du_lieu"].clone())),
        Some("ket_qua") => Dong::Het(Err(hong(v["ma"].as_str().unwrap_or("loi"), v["loi"].as_str().unwrap_or("")))),
        _ => Dong::Khac,
    }
}
/// đọc tới dòng ket_qua; hết dữ liệu mà chưa thấy là bộ máy dừng giữa chừng
fn doc(r: impl Read, mut buoc: impl FnMut(String)) -> Result<Value, Hong> {
    let mut r = BufReader::new(r);
    let mut b = vec![];
    loop {
        b.clear();
        if r.read_until(b'\n', &mut b).unwrap_or(0) == 0 { return Err(hong("dut", "")); }
        match dong(&String::from_utf8_lossy(&b)) { Dong::Buoc(s) => buoc(s), Dong::Het(x) => return x, Dong::Khac => {} }
    }
}

/// Tiến trình đang chạy. Bỏ đi (drop) là tắt cả những tiến trình con mà bộ máy mở ra.
struct Proc { child: Child, #[cfg(windows)] job: windows_sys::Win32::Foundation::HANDLE }
#[cfg(windows)]
unsafe impl Send for Proc {}
impl Proc {
    fn new(child: Child) -> Proc {
        #[cfg(windows)]
        unsafe {
            use std::os::windows::io::AsRawHandle;
            use windows_sys::Win32::System::JobObjects::*;
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            let mut i: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            i.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(job, JobObjectExtendedLimitInformation, &i as *const _ as *const _, std::mem::size_of_val(&i) as u32);
            AssignProcessToJobObject(job, child.as_raw_handle() as _);
            Proc { child, job }
        }
        #[cfg(not(windows))]
        Proc { child }
    }
}
impl Drop for Proc {
    fn drop(&mut self) {
        let _ = self.child.kill();
        #[cfg(windows)]
        unsafe { if !self.job.is_null() { windows_sys::Win32::Foundation::CloseHandle(self.job); } }
        let _ = self.child.wait();
    }
}
type Cho = Arc<Mutex<Option<Proc>>>;

fn chay(dir: &str, args: &[String], vao: Option<String>, han: Duration, cho: &Cho, buoc: impl FnMut(String)) -> Result<Value, Hong> {
    let c = match conf(dir) { Conf::Ok(c) => c, Conf::NewVer => return Err(hong("can-cap-nhat", "")), Conf::None => return Err(hong("chua-cai", "")) };
    let mut k = Command::new(&c[0]);
    crate::encoder::no_window(&mut k);
    k.args(&c[1..]).args(args).current_dir(dir.trim()).stdin(if vao.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut p = k.spawn().map_err(|e| hong("khong-chay", e.to_string()))?;
    let (out, err, inp) = (p.stdout.take(), p.stderr.take(), p.stdin.take());
    *cho.lock().unwrap() = Some(Proc::new(p));
    // ghi xong là inp bị bỏ đi, tức là đóng stdin
    if let (Some(mut i), Some(v)) = (inp, vao) { let _ = i.write_all(v.as_bytes()); }
    let tail = Arc::new(Mutex::new(String::new()));
    if let Some(e) = err {
        let t = tail.clone();
        std::thread::spawn(move || for l in BufReader::new(e).split(b'\n').map_while(Result::ok) { let mut t = t.lock().unwrap(); t.push_str(&String::from_utf8_lossy(&l)); t.push('\n'); let n = t.len(); if n > 6000 { let k = (n - 3000..n).find(|i| t.is_char_boundary(*i)).unwrap_or(n); t.drain(..k); } });
    }
    let (done, late) = (Arc::new((Mutex::new(false), Condvar::new())), Arc::new(Mutex::new(false)));
    let (d2, l2, c2) = (done.clone(), late.clone(), cho.clone());
    let dog = std::thread::spawn(move || {
        let (g, w) = d2.1.wait_timeout_while(d2.0.lock().unwrap(), han, |d| !*d).unwrap();
        if w.timed_out() && !*g { *l2.lock().unwrap() = true; c2.lock().unwrap().take(); }
    });
    let r = match out { Some(o) => doc(o, buoc), None => Err(hong("dut", "")) };
    *done.0.lock().unwrap() = true;
    done.1.notify_all();
    let _ = dog.join();
    // ket_qua là dòng cuối: cho bộ máy vài giây để tự thoát rồi mới dọn
    for _ in 0..50 {
        match cho.lock().unwrap().as_mut() { Some(p) => if !matches!(p.child.try_wait(), Ok(None)) { break; }, None => break }
        std::thread::sleep(Duration::from_millis(60));
    }
    cho.lock().unwrap().take();
    if *late.lock().unwrap() { return Err(hong("qua-lau", "")); }
    if let Err(h) = &r {
        std::thread::sleep(Duration::from_millis(50));
        crate::util::log(&format!("Timeline engine: {} failed ({}) {}\n{}", args.first().map(|s| s.as_str()).unwrap_or(""), h.ma, h.loi, tail.lock().unwrap().trim()));
    }
    r
}

// ------------------------------------------------------------ hai luồng: lệnh nặng và lệnh nhẹ
#[derive(Clone)]
pub struct Dang { pub viec: Viec, pub chu: String, pub luc: Instant }
#[derive(Default)]
struct Trong { dir: String, nang: VecDeque<Viec>, nhe: VecDeque<Viec>, dang: Option<Dang>, nhe_dang: bool, ra: Vec<(Viec, Result<Value, Hong>)>, thoi: bool }
struct Chung { m: Mutex<Trong>, cv: Condvar, nang: Cho, nhe: Cho, wake: Box<dyn Fn() + Send + Sync> }
pub struct BoMay(Arc<Chung>);
impl BoMay {
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> BoMay {
        let c = Arc::new(Chung { m: Default::default(), cv: Condvar::new(), nang: Default::default(), nhe: Default::default(), wake: Box::new(wake) });
        for nang in [true, false] { let c = c.clone(); std::thread::Builder::new().name("bomay".into()).spawn(move || vong(&c, nang)).ok(); }
        BoMay(c)
    }
    /// đổi thư mục: bỏ các việc chưa chạy của thư mục cũ
    pub fn dir(&self, d: &str) { let mut t = self.0.m.lock().unwrap(); if t.dir != d { t.dir = d.into(); t.nang.clear(); t.nhe.clear(); t.ra.clear(); } }
    pub fn gui(&self, v: Viec) {
        let mut t = self.0.m.lock().unwrap();
        if v.nang() { if !t.nang.contains(&v) { t.nang.push_back(v); } } else if v != Viec::Ds || !t.nhe.contains(&v) { t.nhe.push_back(v); }
        self.0.cv.notify_all();
    }
    pub fn dang(&self) -> Option<Dang> { self.0.m.lock().unwrap().dang.clone() }
    /// các lệnh nặng đang chạy và đang chờ
    pub fn het(&self) -> Vec<Viec> { let t = self.0.m.lock().unwrap(); t.dang.iter().map(|d| d.viec.clone()).chain(t.nang.iter().cloned()).collect() }
    pub fn cho(&self) -> usize { self.0.m.lock().unwrap().nang.len() }
    /// video này đang chạy hoặc đang chờ chạy một lệnh nặng
    pub fn ban(&self, id: &str) -> bool { let t = self.0.m.lock().unwrap(); t.nang.iter().chain(t.dang.iter().map(|d| &d.viec)).any(|v| v.id() == Some(id)) }
    pub fn lay(&self) -> Vec<(Viec, Result<Value, Hong>)> { std::mem::take(&mut self.0.m.lock().unwrap().ra) }
    /// lúc đóng app: chờ các lần lưu chạy xong (có hạn), rồi dừng bộ máy
    pub fn dong(&self, han: Duration) {
        let t0 = Instant::now();
        while t0.elapsed() < han { { let t = self.0.m.lock().unwrap(); if t.nhe.is_empty() && !t.nhe_dang { break; } } std::thread::sleep(Duration::from_millis(30)); }
        self.0.m.lock().unwrap().thoi = true;
        self.0.cv.notify_all();
        self.0.nang.lock().unwrap().take();
        self.0.nhe.lock().unwrap().take();
    }
}
fn vong(c: &Chung, nang: bool) {
    let mut hen = Instant::now() + every();
    loop {
        let (v, dir) = {
            let mut t = c.m.lock().unwrap();
            loop {
                if t.thoi { return; }
                if let Some(v) = if nang { t.nang.pop_front() } else { t.nhe.pop_front() } {
                    if nang { t.dang = Some(Dang { viec: v.clone(), chu: String::new(), luc: Instant::now() }); } else { t.nhe_dang = true; }
                    break (v, t.dir.clone());
                }
                if !nang { t = c.cv.wait(t).unwrap(); continue; }
                let left = hen.saturating_duration_since(Instant::now());
                if left.is_zero() { hen = Instant::now() + every(); if matches!(conf(&t.dir), Conf::Ok(_)) { t.nang.push_back(Viec::LamTiep { tu_dong: true }); } continue; }
                t = c.cv.wait_timeout(t, left).unwrap().0;
            }
        };
        (c.wake)();
        let cho = if nang { &c.nang } else { &c.nhe };
        let ds = || chay(&dir, &Viec::Ds.lenh(None), None, Viec::Ds.han(), cho, |_| {});
        let mut ra = vec![];
        let pd = matches!(v, Viec::PhuDe { .. });
        let skip = if v == (Viec::LamTiep { tu_dong: true }) {
            hen = Instant::now() + every();
            !ds().map(|d| videos(&d).iter().any(|v| v.dang_cho())).unwrap_or(false)
        } else if let Viec::PhuDe { hang, .. } = &v {
            // trong lúc chờ tới lượt, bộ máy có thể đã tự lấy được phụ đề của video này: khỏi tốn thêm một lượt Claude
            ds().map(|d| !videos(&d).iter().any(|v| v.id == *hang && matches!(v.st, St::ChoPhuDe | St::Loi))).unwrap_or(false)
        } else { false };
        if !skip {
            // thời lượng thật của file video, để bộ máy biết phụ đề có phải của bản chưa cắt không
            let dai = match &v { Viec::Lam { video: Some(f), .. } => crate::project::probe(f).ok().map(|m| (m.dur + 500_000) / 1_000_000), _ => None };
            let r = chay(&dir, &v.lenh(dai), v.vao(), v.han(), cho, |s| { if nang { if let Some(d) = c.m.lock().unwrap().dang.as_mut() { d.chu = s; } } (c.wake)(); });
            ra.push((v, r));
        }
        let mut t = c.m.lock().unwrap();
        // danh sách mới đọc ở luồng lệnh nhẹ, sau các lần lưu, nên không bao giờ mang chữ cũ hơn lần lưu cuối
        if nang && (!ra.is_empty() || skip && pd) && !t.nhe.contains(&Viec::Ds) { t.nhe.push_back(Viec::Ds); c.cv.notify_all(); }
        if nang { t.dang = None; } else { t.nhe_dang = false; }
        if t.dir == dir { t.ra.extend(ra); }
        drop(t);
        (c.wake)();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn doc_dong() {
        let mut b = vec![];
        let r = doc("rác không phải JSON\n\u{feff}{\"loai\":\"tien_do\",\"buoc\":\"claude\",\"chu\":\"Đang hỏi\",\"la\":[1]}\r\n{\"loai\":\"moi\"}\n{\"loai\":\"ket_qua\",\"ok\":true,\"du_lieu\":{\"id\":\"SRT-0000001\"},\"la\":2}\nsau đó\n".as_bytes(), |s| b.push(s)).unwrap();
        assert_eq!((b, r["id"].as_str()), (vec!["Đang hỏi".to_string()], Some("SRT-0000001")));
        assert_eq!(doc("{\"loai\":\"ket_qua\",\"ok\":false,\"ma\":\"link-sai\",\"loi\":\"Sai\"}".as_bytes(), |_| {}), Err(hong("link-sai", "Sai")));
        // chết giữa chừng: không có dòng ket_qua, hoặc dòng cuối bị cụt
        assert_eq!(doc("{\"loai\":\"tien_do\",\"chu\":\"x\"}\n".as_bytes(), |_| {}), Err(hong("dut", "")));
        assert_eq!(doc("{\"loai\":\"ket_qua\",\"ok\":tr".as_bytes(), |_| {}), Err(hong("dut", "")));
        assert_eq!(doc(&b"\xff\xfe{\n"[..], |_| {}), Err(hong("dut", "")));
    }
    #[test]
    fn doc_video() {
        let v = Video::of(&json!({"id": "SRT-1a2b3c4", "youtube_id": null, "trang_thai": "san-sang", "loi": null, "do_dai": 1866, "khoa_la": {"x": 1}, "canh_bao": ["a"], "timeline_chu": "00:00 A\r\n1:02:43 B",
            "goi_y_tieu_de": ["1", "", null], "ten_hoi": [{"nghe_thanh": "Tên Lạ", "dung": null}, {}], "y_noi_bat": [{"moc": "05:28", "giay": 328, "chu": "Ý"}, {"moc": "1:00:01", "chu": "Z"}]})).unwrap();
        assert_eq!((v.st, v.youtube_id.clone(), v.do_dai, v.timeline.as_str(), v.goi_y.len()), (St::SanSang, None, 1866.0, "00:00 A\n1:02:43 B", 1));
        assert_eq!((v.ten.len(), v.ten[0].dung.as_str(), v.y[1].giay), (1, "", 3601.0));
        assert_eq!(v.ten_hien(), "SRT-1a2b3c4");
        assert_eq!(Video::of(&json!({"trang_thai": "loi"})), None);
        assert_eq!(Video::of(&json!({"id": "x", "trang_thai": "moi-toanh"})).unwrap().st, St::La);
        assert_eq!(videos(&json!({"video": [{"id": "a"}, 5, {"id": "b"}]})).len(), 2);
        assert!(videos(&Value::Null).is_empty());
    }
    #[test]
    fn nut_theo_trang_thai() {
        use Nut::*;
        let want: [(&str, &[Nut]); 10] = [("cho-lam", &[LamNgay, BoQua]), ("can-ngay", &[Ngay]), ("cho-phu-de", &[ThuLai, DungFile]), ("cho-claude", &[ThuLai]), ("loi", &[ThuLai]), ("can-xem", &[Duyet, LamLai]), ("san-sang", &[Duyet, LamLai]), ("da-duyet", &[Day, Chep]), ("da-dang", &[MoVideo]), ("bo-qua", &[])];
        for (s, n) in want { assert_eq!(St::of(s).nut(), n, "{s}"); }
        assert!(St::of("gi-do").nut().is_empty());
    }
    #[test]
    fn mot_moc() {
        assert_eq!(["00:00 Mở", "8:17", " 1:05:10 - x", "102:03 x"].map(moc), [Some(0), Some(497), Some(3910), Some(6123)]);
        assert_eq!(["Mở 00:00", "12 x", "1:2 x", "1:75 x", "12:30pm", "1:02:03:04", ""].map(moc), [None; 7]);
    }
    #[test]
    fn tham_so() {
        let l = Viec::Lam { nguon: "D:\\Phụ đề & \"x\".srt".into(), ngay: Some("26/12/2026".into()), video: Some("D:\\a b.mp4".into()), lam_lai: true };
        assert_eq!(l.lenh(Some(1866)), ["lam", "D:\\Phụ đề & \"x\".srt", "--ngay", "26/12/2026", "--video", "D:\\a b.mp4", "--dai", "1866", "--lam-lai"]);
        assert_eq!(l.vao(), None);
        let s = Viec::Luu { id: "a".into(), o: O::Timeline, chu: "00:00 A\n01:00 \"B\"".into() };
        assert_eq!(serde_json::from_str::<Value>(&s.vao().unwrap()).unwrap(), json!({"timeline_chu": "00:00 A\n01:00 \"B\""}));
        assert!(!s.nang() && l.nang());
        let p = Viec::PhuDe { hang: "aBcDeFgHi_1".into(), yid: "aBcDeFgHi_1".into(), file: "D:\\a.srt".into(), ngay: Some("5/6/2025".into()), loai: Some("Livestream".into()), dai: Some(1866) };
        assert_eq!(p.lenh(None), ["lam", "D:\\a.srt", "--ngay", "5/6/2025", "--loai", "Livestream", "--dai", "1866"]);
        assert!(p.nang() && p.id() == Some("aBcDeFgHi_1"));
        assert_eq!(Viec::GanLink { id: "SRT-1".into(), yid: "aBcDeFgHi_1".into() }.lenh(None), ["gan-link", "SRT-1", "https://www.youtube.com/watch?v=aBcDeFgHi_1"]);
    }
    #[test]
    fn file_cong() {
        assert_eq!(conf_of("\u{feff}{\"phien_ban\":1,\"ten\":\"x\",\"chay\":[\"py\",\"-X\",\"utf8\"],\"la\":0}"), Conf::Ok(vec!["py".into(), "-X".into(), "utf8".into()]));
        assert_eq!(conf_of("{\"phien_ban\":2,\"chay\":[\"py\"]}"), Conf::NewVer);
        for t in ["", "{", "{}", "{\"phien_ban\":1}", "{\"phien_ban\":1,\"chay\":[]}"] { assert_eq!(conf_of(t), Conf::None, "{t}"); }
        assert_eq!(conf(""), Conf::None);
    }
}
