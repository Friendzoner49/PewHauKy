//! Tab Timeline & tiêu đề: đưa link hoặc phụ đề cho bộ máy cài riêng trên máy (bomay.rs), rồi xem, sửa và duyệt kết quả.
//! The app is only the interface here. It never talks to an AI service by itself.
use crate::app::*;
use crate::bomay::{conf, moc, videos, BoMay, Conf, Hong, Nut, St, Video, Viec, O};
use crate::dialogs::{btn, main_btn, win};
use crate::lang::Tip;
use crate::noi::{self, Gui, Noi, Ra, So, Tt as Tk, Xin};
use crate::project::file_name;
use crate::theme::th;
use crate::util::{data_dir, hms, save_atomic};
use crate::view::*;
use eframe::egui::{self, *};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Một ô sửa được. `goc` là bản bộ máy đang giữ, khác `chu` tức là còn chỗ chưa lưu.
#[derive(Default)]
struct Truong { chu: String, goc: String, luc: Option<Instant>, gui: Option<String>, loi: Option<Hong>, focus: bool }
impl Truong {
    fn sua(&self) -> bool { self.chu != self.goc }
    fn yen(&self) -> bool { !self.sua() && self.gui.is_none() }
    fn go(&mut self) { self.luc = Some(Instant::now()); self.loi = None; }
    /// nhận chữ mới của bộ máy, trừ khi đang gõ hoặc còn chỗ chưa lưu
    fn nhan(&mut self, s: &str) { if self.yen() && !self.focus && self.chu != s { self.chu = s.into(); self.goc = s.into(); } }
    fn luu(&mut self, ngay: bool) -> Option<String> {
        if !self.sua() || self.gui.is_some() || self.loi.is_some() { return None; }
        if !ngay && self.luc.map(|t| t.elapsed() < Duration::from_secs(2)).unwrap_or(false) { return None; }
        self.gui = Some(self.chu.clone());
        self.gui.clone()
    }
    fn xong(&mut self, chu: String, r: Result<(), Hong>) {
        self.gui = None;
        match r {
            Ok(()) => self.goc = chu,
            Err(h) if h.ma == "dang-ban" => self.luc = Some(Instant::now() + Duration::from_secs(3)),
            Err(h) => if self.chu == chu { self.loi = Some(h) },
        }
    }
}
#[derive(Default)]
struct Sua { tieu_de: Truong, timeline: Truong }
impl Sua {
    fn o(&mut self, o: O) -> &mut Truong { match o { O::TieuDe => &mut self.tieu_de, O::Timeline => &mut self.timeline } }
    fn yen(&self) -> bool { self.tieu_de.yen() && self.timeline.yen() }
    fn hong(&self) -> bool { self.tieu_de.loi.is_some() || self.timeline.loi.is_some() }
}
type Nhap = (String, O, String, String);

pub struct Tt {
    bm: BoMay,
    conf: Conf,
    conf_at: Instant,
    pub link: String,
    /// file video đã xuất, để bộ máy biết phụ đề có khớp bản đã cắt không
    pub video: Option<String>,
    /// việc cần hỏi lại trước khi chạy, vì tốn thêm một lượt Claude
    pub hoi: Option<Viec>,
    ds: Option<Vec<Video>>,
    ds_loi: Option<Hong>,
    thieu: Option<Vec<String>>,
    view: Option<String>,
    sua: HashMap<String, Sua>,
    /// lỗi gần nhất theo mã video, hoặc theo nguồn khi video chưa có trong danh sách
    hong: HashMap<String, (Viec, Hong)>,
    sau: Option<(String, Viec)>,
    ten: HashMap<(String, String), String>,
    ten_cho: HashSet<(String, String)>,
    ngay: String,
    dir_edit: Option<String>,
    nhap: Vec<Nhap>,
    /// app PewPew Tracker: tải phụ đề, thay tiêu đề và mô tả trên YouTube
    noi: Noi,
    so: So,
    /// lúc hỏi lại phụ đề của từng video YouTube, và lỗi lần hỏi trước
    pd_hen: HashMap<String, u64>,
    pd_loi: HashMap<String, String>,
    /// các việc nối sổ với bộ máy, mỗi việc chỉ tự thử một lần trong một lần mở app
    da_thu: HashSet<String>,
    hoi_luc: Instant,
    link_yt: String,
    khong_mo: bool,
}
pub fn la_phu_de(p: &Path) -> bool { p.extension().map(|e| e.eq_ignore_ascii_case("srt") || e.eq_ignore_ascii_case("vtt")).unwrap_or(false) }
fn so_file() -> PathBuf { data_dir().join("timeline-nhap.json") }
impl Tt {
    pub fn new(ctx: &egui::Context, dir: &str) -> Tt {
        let (c, c2) = (ctx.clone(), ctx.clone());
        let mut t = Tt { bm: BoMay::new(move || c.request_repaint()), conf: Conf::None, conf_at: Instant::now(), link: String::new(), video: None, hoi: None, ds: None, ds_loi: None, thieu: None, view: None, sua: HashMap::new(), hong: HashMap::new(), sau: None, ten: HashMap::new(), ten_cho: HashSet::new(), ngay: String::new(), dir_edit: None, nhap: vec![], noi: Noi::new(move || c2.request_repaint()), so: So::doc(), pd_hen: HashMap::new(), pd_loi: HashMap::new(), da_thu: HashSet::new(), hoi_luc: Instant::now(), link_yt: String::new(), khong_mo: false };
        if let Some((n, v)) = std::fs::read_to_string(so_file()).ok().and_then(|s| serde_json::from_str::<(Vec<Nhap>, Vec<Viec>)>(&s).ok()) {
            t.nhap = n;
            for v in v { if let Some(k) = v.id().map(String::from) { t.hong.insert(k, (v, Hong { ma: "dut".into(), loi: String::new() })); } }
        }
        t.noi(dir);
        t
    }
    fn noi(&mut self, dir: &str) {
        self.bm.dir(dir);
        self.conf = conf(dir);
        self.conf_at = Instant::now();
        if let Conf::Ok(_) = self.conf { self.bm.gui(Viec::KiemTra); self.bm.gui(Viec::Ds); self.bm.gui(Viec::LamTiep { tu_dong: true }); }
    }
    /// đổi sang thư mục bộ máy khác
    pub fn doi(&mut self, dir: &str) {
        self.ds = None; self.ds_loi = None; self.thieu = None; self.view = None; self.sau = None; self.dir_edit = None;
        self.sua.clear(); self.hong.clear(); self.ten.clear(); self.ten_cho.clear(); self.da_thu.clear();
        self.noi(dir);
    }
    pub fn reload(&mut self) { if let Conf::Ok(_) = self.conf { self.bm.gui(Viec::Ds); } }
    pub fn nguon(&mut self, f: String) { self.link = f; }
    fn thay(&mut self, v: Video) {
        let l = self.ds.get_or_insert_with(Vec::new);
        match l.iter_mut().find(|x| x.id == v.id) { Some(x) => *x = v, None => l.insert(0, v) }
        l.retain(|v| v.st != St::BoQua);
    }
    fn co(&self, id: &str) -> bool { self.ds.as_ref().map(|l| l.iter().any(|v| v.id == id)).unwrap_or(false) }
    /// gửi các chỗ chưa lưu của một video
    fn luu(&mut self, id: &str, ngay: bool) {
        let Some(s) = self.sua.get_mut(id) else { return };
        for o in [O::TieuDe, O::Timeline] { if let Some(chu) = s.o(o).luu(ngay) { self.bm.gui(Viec::Luu { id: id.into(), o, chu }); } }
    }
    fn gui(&mut self, v: Viec) { if let Some(i) = v.id() { self.hong.remove(i); } self.bm.gui(v); }
    pub fn dong(&mut self) {
        self.noi.dong();
        for id in self.sua.keys().cloned().collect::<Vec<_>>() { self.luu(&id, true); }
        let dang_do: Vec<Viec> = self.bm.het().into_iter().chain(self.hong.values().filter(|h| h.1.ma == "dut").map(|h| h.0.clone())).filter(|v| matches!(v, Viec::Lam { nguon, .. } if !self.co(nguon))).collect();
        self.bm.dong(Duration::from_secs(6));
        for (v, r) in self.bm.lay() { if let Viec::Luu { id, o, chu } = v { if let Some(s) = self.sua.get_mut(&id) { s.o(o).xong(chu, r.map(|_| ())); } } }
        // chữ bộ máy chưa nhận thì giữ lại cho lần mở sau
        let nhap: Vec<Nhap> = self.sua.iter().flat_map(|(id, s)| [(O::TieuDe, &s.tieu_de), (O::Timeline, &s.timeline)].into_iter().filter(|x| x.1.sua()).map(|(o, f)| (id.clone(), o, f.goc.clone(), f.chu.clone())).collect::<Vec<_>>()).chain(self.nhap.drain(..)).collect();
        if nhap.is_empty() && dang_do.is_empty() { let _ = std::fs::remove_file(so_file()); } else { let _ = save_atomic(&so_file(), &serde_json::to_string(&(nhap, dang_do)).unwrap_or_default()); }
    }
}

/// mã YouTube của một video: bộ máy ghi, hoặc app nhớ. Dòng đang chờ phụ đề YouTube thì id chính là mã YouTube.
fn ma_yt(so: &So, v: &Video) -> Option<String> {
    v.youtube_id.clone().filter(|y| noi::ma_dung(y)).or_else(|| so.yid.get(&v.id).cloned()).or_else(|| Some(v.id.clone()).filter(|i| v.st == St::ChoPhuDe && !i.starts_with("SRT-") && noi::ma_dung(i)))
}

/// bản đã đẩy có đúng là chữ hiện giờ không
fn dung_ban(g: &Gui, v: &Video) -> bool { v.tieu_de.trim() == g.td && v.timeline.trim() == g.tl }

// ------------------------------------------------------------ nối với Tracker
impl Tt {
    fn da(&mut self, k: String) -> bool { !self.da_thu.insert(k) }
    /// đẩy bản đã duyệt sang Tracker. Tracker chưa mở thì mở nó.
    fn day(&mut self, id: &str) {
        let Some((v, yid)) = self.ds.iter().flatten().find(|v| v.id == id).and_then(|v| Some((v.clone(), ma_yt(&self.so, v)?))) else { return };
        let g = Gui { r: noi::ma_moi(id), id: id.into(), yid, td: v.tieu_de.trim().into(), tl: v.timeline.trim().into(), s: "gui".into(), ..Default::default() };
        self.so.gui.insert(id.into(), g.clone());
        self.so.ghi();
        self.khong_mo = false;
        self.noi.xin(if matches!(self.noi.tt(), Tk::Mo { .. }) { Xin::Gui(g) } else { Xin::Hien });
    }
    /// mỗi khung hình: nhận trả lời của Tracker rồi làm bước kế. Trả về các câu cần báo.
    fn noi_tick(&mut self) -> Vec<String> {
        let (mut bao, mut ghi) = (vec![], false);
        for r in self.noi.lay() {
            match r {
                Ra::PhuDe(y, p) => { self.pd_loi.remove(&y); self.pd_hen.remove(&y); self.da_thu.remove(&format!("lam {y}")); self.so.phu_de.insert(y, p); ghi = true; }
                Ra::ChuaCo(y, t) => { self.pd_loi.remove(&y); self.pd_hen.insert(y, t); }
                Ra::PhuDeLoi(y, ma, e) => { self.pd_hen.insert(y.clone(), noi::gio() + if ma == "notMine" { 86400 } else { 1800 }); self.pd_loi.insert(y, e); }
                Ra::DaGui(r, k) => if let Some(g) = self.so.gui.values_mut().find(|g| g.r == r && g.s == "gui") { match k { Ok(()) => g.s = "new".into(), Err(e) => { g.s = "loi".into(); g.loi = e; } } ghi = true; },
                Ra::Kq(m) => for g in self.so.gui.values_mut().filter(|g| g.cho() || g.s == "done") {
                    let Some(s) = m.get(&g.r) else { continue };
                    let s = if s == "unknown" && g.rut { "withdrawn" } else { s };
                    if *s == g.s || s == "unknown" && g.s == "gui" || g.s == "done" && s != "undone" { continue; }
                    g.s = s.into();
                    ghi = true;
                    if s == "done" { bao.push(t!("Đã lên YouTube: {}", short(&g.td, 60))); }
                },
                Ra::DaRut(_) => {}
                Ra::KhongMo => self.khong_mo = true,
            }
        }
        let tk = self.noi.tt();
        let mo = matches!(tk, Tk::Mo { .. });
        if mo { self.khong_mo = false; }
        let ds = self.ds.clone().unwrap_or_default();
        // sửa tiếp sau khi đẩy: bản đang chờ trong Tracker đã cũ, tự rút lại
        for g in self.so.gui.values_mut().filter(|g| g.cho() && !g.rut) {
            if let Some(v) = ds.iter().find(|v| v.id == g.id) { if !matches!(v.st, St::DaDuyet | St::DaDang) || !dung_ban(g, v) { g.rut = true; ghi = true; } }
        }
        if mo && self.hoi_luc.elapsed() > Duration::from_secs(if self.so.gui.values().any(|g| g.cho()) { 2 } else { 10 }) {
            self.hoi_luc = Instant::now();
            for g in self.so.gui.values().filter(|g| g.cho()) { if g.rut { self.noi.xin(Xin::Rut(g.r.clone())); } else if g.s == "gui" { self.noi.xin(Xin::Gui(g.clone())); } }
            let l: Vec<String> = self.so.gui.values().filter(|g| g.s == "new" || g.cho() && g.rut || g.s == "done" && ds.iter().any(|v| v.id == g.id)).map(|g| g.r.clone()).collect();
            if !l.is_empty() { self.noi.xin(Xin::Hoi(l)); }
        }
        // YouTube đã đổi: báo bộ máy, trừ khi chữ đã sửa tiếp
        for g in self.so.gui.values().filter(|g| g.s == "done" && !g.bao).cloned().collect::<Vec<_>>() {
            let Some(v) = ds.iter().find(|v| v.id == g.id) else { continue };
            if v.st == St::DaDang || !dung_ban(&g, v) { if let Some(g) = self.so.gui.get_mut(&g.id) { g.bao = true; ghi = true; } }
            else if v.st == St::DaDuyet && !self.da(format!("dang {}", g.r)) { self.bm.gui(Viec::DaDang(g.id.clone())); }
        }
        // video đang chờ phụ đề: lấy qua Tracker. Bộ máy đang tự thử lại thì chờ nó xong, vì cách đó không tốn hạn mức.
        let tu_thu = self.bm.het().iter().any(|v| matches!(v, Viec::LamTiep { .. }));
        for v in ds.iter().filter(|v| matches!(v.st, St::ChoPhuDe | St::Loi)) {
            let Some(y) = ma_yt(&self.so, v) else { continue };
            if self.so.phu_de.get(&y).and_then(|p| p.id.as_ref()) == Some(&v.id) { continue; }
            match self.so.phu_de.get(&y).cloned() {
                Some(p) if p.id.is_some() => {
                    // đã có dòng mới làm từ phụ đề: ẩn dòng chờ cũ của cùng video
                    let moi = ds.iter().any(|x| Some(&x.id) == p.id.as_ref() && x.st != St::Loi);
                    if moi && !self.da(format!("bo {}", v.id)) { self.bm.gui(Viec::BoQua(v.id.clone())); }
                }
                Some(p) if Path::new(&p.file).is_file() => if !self.bm.ban(&v.id) && !self.hong.contains_key(&v.id) && !self.da(format!("lam {y}")) {
                    self.bm.gui(Viec::PhuDe { hang: v.id.clone(), yid: y, file: p.file, ngay: p.ngay, loai: p.loai, dai: p.dai });
                },
                _ => if v.st == St::ChoPhuDe && tk == (Tk::Mo { noi: true, sua: true }) && !tu_thu && !self.bm.ban(&v.id) && noi::gio() >= self.pd_hen.get(&y).copied().unwrap_or(0) {
                    self.pd_hen.insert(y.clone(), noi::gio() + 60);
                    self.noi.xin(Xin::PhuDe { yid: y, ngay: false });
                },
            }
        }
        // ghi link vào bộ máy cho các dòng làm từ phụ đề, sau khi dòng chờ cũ đã được ẩn
        for v in ds.iter().filter(|v| self.so.yid.contains_key(&v.id)).cloned().collect::<Vec<_>>() {
            let y = self.so.yid[&v.id].clone();
            if v.youtube_id.is_some() { self.so.yid.remove(&v.id); ghi = true; continue; }
            if ds.iter().any(|x| x.id != v.id && ma_yt(&self.so, x).as_ref() == Some(&y)) || self.bm.ban(&v.id) || self.da(format!("gan {}", v.id)) { continue; }
            self.bm.gui(Viec::GanLink { id: v.id.clone(), yid: y });
        }
        if ghi { self.so.ghi(); }
        bao
    }
    /// bộ máy đổi mã của một video (sau khi gắn link): đổi theo trong sổ
    fn doi_ma(&mut self, cu: &str, moi: &str) {
        if cu == moi { return; }
        if let Some(y) = self.so.yid.remove(cu) { self.so.yid.insert(moi.into(), y); }
        if let Some(mut g) = self.so.gui.remove(cu) { g.id = moi.into(); self.so.gui.insert(moi.into(), g); }
        for p in self.so.phu_de.values_mut() { if p.id.as_deref() == Some(cu) { p.id = Some(moi.into()); } }
        if let Some(l) = &mut self.ds { l.retain(|v| v.id != cu); }
        if let Some(s) = self.sua.remove(cu) { self.sua.insert(moi.into(), s); }
        if self.view.as_deref() == Some(cu) { self.view = Some(moi.into()); }
        self.so.ghi();
    }
}

// ------------------------------------------------------------ chữ cho người dùng
fn noi_loi(h: &Hong) -> String {
    if crate::lang::code() == "vi" && !h.loi.trim().is_empty() && h.ma != "khong-chay" { return h.loi.clone(); }
    match h.ma.as_str() {
        "dut" => t!("Bộ máy dừng giữa chừng, bấm Thử lại.").into(),
        "qua-lau" => t!("Bộ máy chạy quá lâu nên app đã dừng nó, bấm Thử lại.").into(),
        "chua-cai" => t!("Chưa cài bộ máy làm timeline trên máy này").into(),
        "can-cap-nhat" => t!("Bộ máy này mới hơn app. Hãy cập nhật PewHauKy.").into(),
        "khong-chay" => t!("Không mở được bộ máy: {}", h.loi),
        "link-sai" => t!("Link này không phải link video YouTube.").into(),
        "nguon-sai" => t!("Chỉ nhận link YouTube, hoặc file .srt, .vtt.").into(),
        "khong-thay-file" => t!("Không thấy file này nữa.").into(),
        "khong-thay" => t!("Không thấy video này trong danh sách.").into(),
        "ngay-sai" => t!("Ngày chưa đúng, hãy gõ dạng ngày/tháng/năm.").into(),
        "da-co-chuong" => t!("Video này đã có timeline rồi.").into(),
        "dang-ban" => t!("Bộ máy đang bận việc khác, thử lại sau ít phút.").into(),
        "chua-xong" => t!("Video này chưa làm xong.").into(),
        "timeline-sai" => t!("Timeline chưa đúng: mỗi dòng cần mốc giờ rồi tới chữ, mốc đầu là 00:00, mốc sau lớn hơn mốc trước.").into(),
        "tieu-de-sai" => t!("Tiêu đề phải từ 1 đến 100 ký tự và không có dấu < >.").into(),
        "trung" => t!("Video này đã có trong danh sách.").into(),
        "thieu-cong-cu" => t!("Máy còn thiếu công cụ mà bộ máy cần.").into(),
        "mat-mang" => t!("Không có mạng, thử lại sau.").into(),
        _ if !h.loi.trim().is_empty() => h.loi.clone(),
        m => t!("Bộ máy báo lỗi ({}).", m),
    }
}
fn trang_thai(v: &Video) -> (String, Color32) {
    let (s, c) = match v.st {
        St::ChoLam => (t!("Đang chờ tới lượt"), th().dim),
        St::CanNgay => (t!("Cho biết ngày livestream thật"), th().warn),
        St::ChoPhuDe => (t!("YouTube chưa có phụ đề, sẽ thử lại"), th().warn),
        St::ChoClaude => (t!("Claude hết lượt hoặc mất mạng, sẽ thử lại"), th().warn),
        St::Loi => (t!("Chưa làm được"), th().bad),
        St::CanXem => (t!("Xong nhưng cần xem lại"), th().warn),
        St::SanSang => (t!("Xong, chờ bạn duyệt"), th().acc),
        St::DaDuyet => (t!("Đã duyệt"), th().good),
        St::DaDang => (t!("Đã lên YouTube"), th().good),
        St::BoQua | St::La => (v.st_chu.as_str(), th().dim),
    };
    (s.into(), c)
}
fn nguon_sach(s: &str) -> String { s.trim().trim_matches('"').trim().into() }
fn ten_nguon(s: &str) -> String { if s.contains("://") { s.into() } else { file_name(s) } }
fn chu_dang(d: &crate::bomay::Dang) -> String {
    if d.chu.is_empty() { t!("Đang mở bộ máy…").into() } else { d.chu.clone() }
}

// ------------------------------------------------------------ mỗi khung hình: nhận kết quả, tự lưu
pub fn tick(a: &mut App, ctx: &egui::Context) {
    for (v, r) in a.tt.bm.lay() { xong(a, v, r); }
    let (here, modal) = (a.tab == Tab::Timeline, a.modal());
    for s in a.tt.noi_tick() { a.say(s); }
    let tt = &mut a.tt;
    if tt.ds.iter().flatten().any(|v| v.st == St::ChoPhuDe) || tt.so.gui.values().any(|g| g.cho()) { ctx.request_repaint_after(Duration::from_secs(if tt.so.gui.values().any(|g| g.cho()) { 3 } else { 30 })); }
    if let Some(l) = &tt.ds {
        for (id, o, goc, chu) in std::mem::take(&mut tt.nhap) {
            // chữ gõ dở ở lần trước, chỉ dùng khi bộ máy vẫn giữ đúng bản mà bạn đã sửa
            let Some(v) = l.iter().find(|v| v.id == id) else { continue };
            if *(if o == O::TieuDe { &v.tieu_de } else { &v.timeline }) == goc { let f = tt.sua.entry(id).or_default().o(o); f.goc = goc; f.chu = chu; f.go(); }
        }
        for v in l { if let Some(s) = tt.sua.get_mut(&v.id) { s.tieu_de.nhan(&v.tieu_de); s.timeline.nhan(&v.timeline); } }
    }
    let mut cho = false;
    for id in tt.sua.keys().cloned().collect::<Vec<_>>() {
        let xem = here && !modal && tt.view.as_deref() == Some(&id);
        let s = tt.sua.get_mut(&id).unwrap();
        if !xem { s.tieu_de.focus = false; s.timeline.focus = false; if s.yen() { tt.sua.remove(&id); continue; } }
        cho |= !s.yen();
        tt.luu(&id, false);
    }
    // duyệt hay làm lại chỉ chạy khi mọi chỗ sửa của video đó đã lưu
    if let Some((id, v)) = tt.sau.take() {
        let s = tt.sua.get(&id);
        if s.map(|s| s.hong()).unwrap_or(false) { a.say(t!("Hãy sửa chỗ đang báo đỏ trước.")); }
        else if s.map(|s| s.yen()).unwrap_or(true) { tt.gui(v); }
        else { tt.luu(&id, true); tt.sau = Some((id, v)); cho = true; }
    }
    if cho { ctx.request_repaint_after(Duration::from_millis(300)); }
}
fn xong(a: &mut App, viec: Viec, r: Result<Value, Hong>) {
    let tt = &mut a.tt;
    let mut noi = None;
    match (viec, r) {
        (Viec::KiemTra, Ok(d)) => tt.thieu = if d["lam_timeline_duoc"].as_bool() == Some(false) { Some(d["co"].as_object().map(|m| m.iter().filter(|x| x.1.as_bool() == Some(false)).map(|x| x.0.clone()).collect()).unwrap_or_default()) } else { None },
        (Viec::KiemTra, Err(_)) => {}
        (Viec::Ds, Ok(d)) => {
            tt.ds = Some(videos(&d).into_iter().filter(|v| v.st != St::BoQua).collect());
            tt.ds_loi = None;
            if let Some(v) = &tt.view { if !tt.co(v) { tt.view = None; } }
        }
        (Viec::Ds, Err(h)) => tt.ds_loi = Some(h),
        (Viec::Luu { id, o, chu }, r) => {
            let r = r.map(|d| if let Some(v) = Video::of(&d) { tt.thay(v); });
            if let Some(s) = tt.sua.get_mut(&id) { s.o(o).xong(chu, r); }
        }
        (Viec::TenHoi { id, nghe, dung }, r) => {
            tt.ten_cho.remove(&(id.clone(), nghe.clone()));
            match r {
                Ok(d) => { tt.ten.remove(&(id, nghe)); if let Some(v) = Video::of(&d) { tt.thay(v); } }
                Err(h) => { tt.hong.insert(id.clone(), (Viec::TenHoi { id, nghe, dung }, h)); }
            }
        }
        (Viec::LamTiep { .. }, r) => {
            let n = r.map(|d| d["da_chay"].as_array().map(|l| l.iter().filter(|x| matches!(St::of(x["trang_thai"].as_str().unwrap_or("")), St::SanSang | St::CanXem)).count()).unwrap_or(0)).unwrap_or(0);
            if n > 0 { noi = Some(t!("Đã làm xong {} video đang chờ, mời bạn xem ở tab Timeline & tiêu đề.", n)); }
        }
        (Viec::Quet, Ok(d)) => {
            let n = d["moi"].as_array().map(|l| l.len()).unwrap_or(0);
            noi = Some(if d["lan_dau"].as_bool() == Some(true) { t!("Đã ghi nhận các video cũ trên kênh. Từ lần sau, video mới sẽ vào danh sách.").into() } else if n == 0 { t!("Kênh chưa có video mới.").into() } else { t!("Thấy {} video mới, đã đưa vào danh sách.", n) });
        }
        (Viec::Quet, Err(h)) => { tt.hong.insert(String::new(), (Viec::Quet, h)); }
        (Viec::Lam { nguon, ngay, video, lam_lai: false }, Err(h)) if h.ma == "da-co-chuong" => tt.hoi = Some(Viec::Lam { nguon, ngay, video, lam_lai: true }),
        (Viec::PhuDe { hang, yid, .. }, Ok(d)) if Video::of(&d).is_some() => {
            let m = Video::of(&d).unwrap();
            if let Some(p) = tt.so.phu_de.get_mut(&yid) { p.id = Some(m.id.clone()); }
            if m.id != hang && m.youtube_id.is_none() { tt.so.yid.insert(m.id.clone(), yid); }
            tt.so.ghi();
            if tt.view.as_deref() == Some(&hang) { tt.view = Some(m.id.clone()); }
            noi = Some(format!("{}: {}", short(m.ten_hien(), 50), trang_thai(&m).0));
            tt.thay(m);
        }
        (Viec::GanLink { id, .. }, Ok(d)) => { if let Some(m) = Video::of(&d) { tt.doi_ma(&id, &m.id); tt.thay(m); } }
        // bộ máy chưa ghi được link thì app vẫn nhớ, không cần báo
        (Viec::GanLink { .. }, Err(_)) => {}
        (Viec::DaDang(id), Ok(d)) => { if let Some(g) = tt.so.gui.get_mut(&id) { g.bao = true; } tt.so.ghi(); if let Some(m) = Video::of(&d) { tt.thay(m); } }
        (Viec::DaDang(id), Err(h)) => if h.ma == "dang-ban" { if let Some(r) = tt.so.gui.get(&id).map(|g| g.r.clone()) { tt.da_thu.remove(&format!("dang {r}")); } },
        (v @ Viec::PhuDe { .. }, r) => { tt.hong.insert(v.id().unwrap_or("").into(), (v, r.err().unwrap_or(Hong { ma: "dut".into(), loi: String::new() }))); }
        (v @ (Viec::Lam { .. } | Viec::Duyet(_) | Viec::BoQua(_)), Err(h)) => { tt.hong.insert(v.id().unwrap_or("").into(), (v, h)); }
        (v @ (Viec::Lam { .. } | Viec::Duyet(_) | Viec::BoQua(_)), Ok(d)) => {
            let nguon = v.id().unwrap_or("").to_string();
            let Some(m) = Video::of(&d) else { tt.hong.insert(nguon, (v, Hong { ma: "dut".into(), loi: String::new() })); return };
            if let Viec::Lam { video, .. } = &v {
                if m.id != nguon || !tt.co(&m.id) {
                    tt.view = Some(m.id.clone());
                    if nguon_sach(&tt.link) == nguon { tt.link.clear(); }
                    if video.is_some() && tt.video == *video { tt.video = None; }
                }
                noi = Some(format!("{}: {}", short(m.ten_hien(), 50), trang_thai(&m).0));
            }
            if let Viec::Duyet(_) = v { noi = Some(t!("Đã duyệt.").into()); }
            tt.thay(m);
        }
    }
    if let Some(s) = noi { a.say(s); }
}

// ------------------------------------------------------------ vẽ
enum Lam { Day(String), Rut(String), MoTracker, LayPhuDe(String), GanLink(String, String), Chay(Viec), Sau(String, Viec), Hoi(Viec), Chep(String), Nhay(i64), Pick(Pick), Mo(String), Doi(String) }
pub fn dialog(a: &mut App, ctx: &egui::Context) {
    let Some(v) = a.tt.hoi.clone() else { return };
    let (mut ok, mut dong) = (false, ctx.input(|i| i.key_pressed(Key::Escape)));
    win(ctx, t!("Làm lại từ đầu?"), 430.0, |ui| {
        ui.label(t!("Video này đã có timeline và tiêu đề. Làm lại tốn thêm một lượt Claude, bản cũ vẫn được bộ máy giữ."));
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ok = ui.add(main_btn(chu_lam_lai())).tip(t!("Làm timeline và tiêu đề mới cho video này")).clicked();
            dong |= ui.add(btn(t!("Giữ bản cũ"))).tip(t!("Đóng bảng này, không làm gì")).clicked();
        });
    });
    if ok || dong { a.tt.hoi = None; }
    if ok { if let Some(id) = v.id().map(String::from) { a.tt.sau = Some((id, v)); } }
}
// tiếng Nga dùng chữ khác, vì "Làm lại" ở menu Sửa là lệnh ngược với hoàn tác
fn chu_lam_lai() -> &'static str { if crate::lang::code() == "ru" { "Сделать заново" } else { t!("Làm lại") } }
fn khung(ui: &mut Ui, f: impl FnOnce(&mut Ui)) {
    egui::Frame::new().fill(th().card).corner_radius(12).stroke(Stroke::new(1.0_f32, th().line)).inner_margin(Margin::symmetric(14, 12)).show(ui, |ui| { ui.set_min_width(ui.available_width()); f(ui) });
    ui.add_space(8.0);
}
fn nho(s: impl Into<String>) -> RichText { RichText::new(s).small().color(th().dim) }
fn chinh(s: &str) -> Button<'static> { Button::new(bold(s).color(Color32::WHITE)).fill(th().acc) }

pub fn draw(a: &mut App, ctx: &egui::Context) {
    // tự nhận ra khi bộ máy vừa được cài hoặc cập nhật
    if a.tt.conf_at.elapsed() > Duration::from_secs(3) { a.tt.conf_at = Instant::now(); if conf(&a.set.tt_dir) != a.tt.conf { let d = a.set.tt_dir.clone(); a.tt.doi(&d); } }
    ctx.request_repaint_after(Duration::from_secs(if a.tt.bm.dang().is_some() { 1 } else { 4 }));
    let mut lam = vec![];
    let dai = a.pr.out_dur();
    let dir = a.set.tt_dir.clone();
    let tt = &mut a.tt;
    CentralPanel::default().frame(egui::Frame::new().fill(th().bg).inner_margin(Margin::symmetric(16, 12))).show(ctx, |ui| {
        if !matches!(tt.conf, Conf::Ok(_)) { return chua_cai(tt, ui, &dir, &mut lam); }
        khung(ui, |ui| nhap(tt, ui, &mut lam));
        let h = ui.available_height() - 30.0;
        ui.horizontal_top(|ui| {
            let w = ui.available_width();
            let lw = (w * 0.34).clamp(250.0, 440.0);
            let f = || egui::Frame::new().fill(th().card).corner_radius(12).stroke(Stroke::new(1.0_f32, th().line)).inner_margin(Margin::symmetric(10, 10));
            ui.allocate_ui_with_layout(vec2(lw, h), Layout::top_down(Align::Min), |ui| f().show(ui, |ui| { ui.set_min_size(vec2(lw - 22.0, h - 22.0)); danh_sach(tt, ui); }));
            ui.allocate_ui_with_layout(vec2(ui.available_width(), h), Layout::top_down(Align::Min), |ui| f().show(ui, |ui| { ui.set_min_size(vec2(ui.available_width(), h - 22.0)); chi_tiet(tt, ui, dai, &mut lam); }));
        });
        ui.horizontal(|ui| {
            ui.label(nho(t!("Bộ máy: {}", short(&dir, 70))));
            if ui.button(t!("Đổi thư mục")).tip(t!("Chọn thư mục bộ máy khác")).clicked() { lam.push(Lam::Pick(Pick::TtDir)); }
        });
    });
    for l in lam {
        match l {
            Lam::Chay(v) => a.tt.gui(v),
            Lam::Day(id) => a.tt.day(&id),
            Lam::Rut(id) => if let Some(g) = a.tt.so.gui.get_mut(&id) { g.rut = true; a.tt.so.ghi(); },
            Lam::MoTracker => { a.tt.khong_mo = false; a.tt.noi.xin(Xin::Hien); }
            Lam::LayPhuDe(y) => { a.tt.so.phu_de.remove(&y); a.tt.so.ghi(); a.tt.pd_loi.remove(&y); a.tt.da_thu.remove(&format!("lam {y}")); a.tt.noi.xin(Xin::PhuDe { yid: y, ngay: true }); }
            Lam::GanLink(id, y) => { a.tt.link_yt.clear(); a.tt.so.yid.insert(id.clone(), y); a.tt.so.ghi(); a.tt.da_thu.remove(&format!("gan {id}")); }
            Lam::Sau(id, v) => a.tt.sau = Some((id, v)),
            Lam::Hoi(v) => a.tt.hoi = Some(v),
            Lam::Chep(s) => { ctx.copy_text(s); a.say(t!("Đã chép.")); }
            Lam::Nhay(t) => if let Some((i, t)) = a.pr.at_out(t) { a.activate(i); a.tab = Tab::Edit; a.seek(t, false); },
            Lam::Pick(p) => a.pick(p),
            Lam::Mo(id) => ctx.open_url(OpenUrl::new_tab(format!("https://www.youtube.com/watch?v={id}"))),
            Lam::Doi(d) => { a.set.tt_dir = d; a.save_settings(); let d = a.set.tt_dir.clone(); a.tt.doi(&d); }
        }
    }
}
fn chua_cai(tt: &mut Tt, ui: &mut Ui, dir: &str, lam: &mut Vec<Lam>) {
    khung(ui, |ui| {
        if tt.conf == Conf::NewVer {
            ui.label(bold(t!("Bộ máy này mới hơn app. Hãy cập nhật PewHauKy.")).size(16.0));
            ui.label(t!("Vào Trợ giúp, bấm Kiểm tra bản mới."));
        } else {
            ui.label(bold(t!("Chưa cài bộ máy làm timeline trên máy này")).size(16.0));
            ui.label(t!("Tab này cần một bộ máy riêng, không đi kèm app. Đã có thì chọn thư mục của nó, là thư mục chứa file cong-app.json."));
            ui.label(nho(t!("Các phần cắt ghép và xuất video vẫn chạy bình thường khi không có bộ máy.")));
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let mut s = tt.dir_edit.clone().unwrap_or_else(|| dir.into());
            let e = ui.add(TextEdit::singleline(&mut s).margin(vec2(8.0, 5.0)).desired_width(420.0).hint_text(t!("Thư mục bộ máy")));
            if e.changed() { tt.dir_edit = Some(s.clone()); }
            if ui.add(chinh(t!("Chọn thư mục…"))).tip(t!("Mở hộp thoại để chọn chỗ")).clicked() { lam.push(Lam::Pick(Pick::TtDir)); }
            if tt.dir_edit.is_some() && (ui.button(t!("Lưu")).tip(t!("Lưu thư mục này")).clicked() || e.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))) { lam.push(Lam::Doi(s.trim().trim_matches('"').into())); }
        });
        if tt.conf == Conf::None && !dir.trim().is_empty() { ui.label(nho(t!("Thư mục đang chọn chưa có file cong-app.json."))); }
    });
}
fn nhap(tt: &mut Tt, ui: &mut Ui, lam: &mut Vec<Lam>) {
    let nguon = nguon_sach(&tt.link);
    let dang = tt.bm.dang();
    let ban = tt.bm.ban(&nguon);
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let ok = !nguon.is_empty() && !ban;
            let b = ui.add_enabled(ok, if ok { chinh(t!("Làm timeline")) } else { Button::new(bold(t!("Làm timeline"))) }).tip(t!("Làm timeline và tiêu đề từ link hoặc phụ đề này"));
            if ui.button(t!("Chọn file .srt…")).tip(t!("Chọn file phụ đề .srt hoặc .vtt, hoặc kéo thả file vào cửa sổ")).clicked() { lam.push(Lam::Pick(Pick::Srt)); }
            let e = ui.add(TextEdit::singleline(&mut tt.link).margin(vec2(8.0, 5.0)).desired_width(ui.available_width() - 16.0).hint_text(t!("Dán link YouTube, hoặc thả file phụ đề .srt, .vtt vào đây")));
            // dán rồi bấm Enter thật nhanh: lấy chữ sau khi ô đã nhận hết
            let nguon = nguon_sach(&tt.link);
            if !nguon.is_empty() && !tt.bm.ban(&nguon) && (b.clicked() || e.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))) { lam.push(Lam::Chay(Viec::Lam { nguon, ngay: None, video: tt.video.clone(), lam_lai: false })); }
        });
    });
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let q = tt.bm.het().contains(&Viec::Quet);
            if ui.add_enabled(!q, Button::new(t!("Tìm video mới trên kênh"))).tip(t!("Xem kênh có video nào chưa làm timeline, rồi đưa vào danh sách")).clicked() { lam.push(Lam::Chay(Viec::Quet)); }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.label(RichText::new(t!("Video đã xuất:")).color(th().dim)).tip(t!("Bộ máy so độ dài video với phụ đề, để báo khi phụ đề là của bản chưa cắt"));
                match tt.video.clone() {
                    Some(v) => {
                        let w = ((ui.available_width() - 190.0) / 7.5).clamp(12.0, 60.0) as usize;
                        ui.label(short(&file_name(&v), w)).tip(&v);
                        if ui.button(t!("Đổi…")).tip(t!("Chọn file video khác")).clicked() { lam.push(Lam::Pick(Pick::TtVideo)); }
                        if ui.button(t!("Bỏ")).tip(t!("Không kèm file video")).clicked() { tt.video = None; }
                    }
                    None => { ui.label(nho(t!("không kèm"))); if ui.button(t!("Chọn…")).tip(t!("Chọn file video đã xuất, để bộ máy so độ dài với phụ đề")).clicked() { lam.push(Lam::Pick(Pick::TtVideo)); } }
                }
            });
        });
    });
    if let Some(d) = &dang {
        if !matches!(d.viec, Viec::LamTiep { tu_dong: true }) || !d.chu.is_empty() {
            ui.horizontal(|ui| {
                ui.add(Spinner::new().size(15.0).color(th().acc));
                let ten = match &d.viec {
                    Viec::Lam { nguon, .. } | Viec::Duyet(nguon) | Viec::PhuDe { hang: nguon, .. } => tt.ds.iter().flatten().find(|v| v.id == *nguon).map(|v| v.ten_hien().to_string()).unwrap_or_else(|| ten_nguon(nguon)),
                    Viec::Quet => t!("Tìm video mới trên kênh").into(),
                    _ => t!("Các video đang chờ").into(),
                };
                ui.label(bold(short(&ten, 46)));
                ui.label(chu_dang(d));
                ui.label(nho(hms(d.luc.elapsed().as_secs() as i64 * 1_000_000)));
                let n = tt.bm.cho();
                if n > 0 { ui.label(nho(t!("Còn {} việc chờ tới lượt.", n))); }
            });
        }
    }
    let ds: HashSet<&str> = tt.ds.iter().flatten().map(|v| v.id.as_str()).collect();
    let mut bo = None;
    let mut l: Vec<_> = tt.hong.iter().filter(|x| !ds.contains(x.0.as_str())).collect();
    l.sort_by_key(|x| x.0);
    for (k, (v, h)) in l {
        ui.horizontal_wrapped(|ui| {
            if !k.is_empty() { ui.label(bold(short(&ten_nguon(k), 46))).tip(k); }
            ui.colored_label(th().bad, noi_loi(h));
            if ui.button(t!("Thử lại")).tip(t!("Chạy lại việc này, phần đã xong không làm lại")).clicked() { lam.push(Lam::Chay(v.clone())); }
            if ui.button(t!("Bỏ")).tip(t!("Ẩn dòng báo lỗi này")).clicked() { bo = Some(k.clone()); }
        });
    }
    if let Some(k) = bo { tt.hong.remove(&k); }
    if let Some(l) = &tt.thieu { ui.colored_label(th().warn, format!("{} {}", t!("Máy còn thiếu công cụ mà bộ máy cần."), l.join(", "))); }
}
fn danh_sach(tt: &mut Tt, ui: &mut Ui) {
    ui.horizontal(|ui| { ui.label(bold(t!("Danh sách video"))); if let Some(l) = &tt.ds { ui.label(nho(l.len().to_string())); } });
    if let Some(h) = &tt.ds_loi {
        ui.colored_label(th().bad, noi_loi(h));
        if ui.button(t!("Thử lại")).tip(t!("Đọc lại danh sách")).clicked() { tt.bm.gui(Viec::Ds); }
    }
    ScrollArea::vertical().id_salt("ds").auto_shrink([false, false]).show(ui, |ui| {
        let Some(l) = &tt.ds else { if tt.ds_loi.is_none() { ui.label(nho(t!("Đang đọc danh sách…"))); } return };
        if l.is_empty() { ui.label(RichText::new(t!("Chưa có video nào.")).color(th().dim)); }
        for v in l {
            let on = tt.view.as_deref() == Some(&v.id);
            let (r, e) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::click());
            if !ui.is_rect_visible(r) { continue; }
            if on || e.hovered() { ui.painter().rect_filled(r, 8.0, if on { th().soft } else { th().hover }); }
            let (s, c) = if tt.bm.ban(&v.id) { (t!("Đang làm…").to_string(), th().acc) } else if tt.sua.get(&v.id).map(|s| s.hong()).unwrap_or(false) { (t!("Có chỗ chưa lưu được").to_string(), th().bad) } else { trang_thai(v) };
            let p = ui.painter().with_clip_rect(r.shrink2(vec2(8.0, 0.0)));
            p.text(pos2(r.left() + 8.0, r.top() + 15.0), Align2::LEFT_CENTER, short(v.ten_hien(), (r.width() / 6.6) as usize), FontId::proportional(13.0), th().ink);
            let d = if v.do_dai > 0.0 { hms((v.do_dai * 1e6) as i64) } else { String::new() };
            let g = p.layout_no_wrap(d, FontId::proportional(11.5), th().dim);
            let x = r.right() - 8.0 - g.size().x;
            p.galley(pos2(x, r.top() + 32.0 - g.size().y / 2.0), g, th().dim);
            p.with_clip_rect(Rect::from_min_max(r.min + vec2(8.0, 0.0), pos2(x - 6.0, r.bottom()))).text(pos2(r.left() + 8.0, r.top() + 32.0), Align2::LEFT_CENTER, s, FontId::proportional(11.5), c);
            if e.tip(v.ten_hien()).clicked() && !on { tt.view = Some(v.id.clone()); tt.ngay.clear(); tt.link_yt.clear(); }
        }
    });
}
fn chi_tiet(tt: &mut Tt, ui: &mut Ui, dai: i64, lam: &mut Vec<Lam>) {
    let Some(v) = tt.view.as_ref().and_then(|id| tt.ds.iter().flatten().find(|v| v.id == *id)).cloned() else {
        ui.label(RichText::new(t!("Chọn một video bên trái để xem tiêu đề và timeline.")).color(th().dim));
        return;
    };
    let id = v.id.clone();
    let ban = tt.bm.ban(&id) || tt.sau.as_ref().map(|s| s.0 == id).unwrap_or(false);
    let s = tt.sua.entry(id.clone()).or_insert_with(|| Sua { tieu_de: Truong { chu: v.tieu_de.clone(), goc: v.tieu_de.clone(), ..Default::default() }, timeline: Truong { chu: v.timeline.clone(), goc: v.timeline.clone(), ..Default::default() } });
    let lai = |lam_lai: bool| Viec::Lam { nguon: id.clone(), ngay: None, video: None, lam_lai };
    ScrollArea::vertical().id_salt(("nd", &id)).auto_shrink([false, false]).show(ui, |ui| {
        ui.set_max_width(ui.available_width() - 8.0);
        ui.add(Label::new(bold(if v.goc.trim().is_empty() { v.ten_hien() } else { &v.goc }).size(15.0)).wrap());
        let (st, c) = trang_thai(&v);
        ui.horizontal_wrapped(|ui| {
            if tt.bm.ban(&id) { ui.add(Spinner::new().size(13.0).color(th().acc)); ui.colored_label(th().acc, t!("Đang làm…")); } else { ui.label(bold(st).color(c)); }
            if v.do_dai > 0.0 { ui.label(nho(hms((v.do_dai * 1e6) as i64))); }
            if !v.loai.is_empty() { ui.label(nho(&v.loai)); }
        });
        if v.st == St::Loi && !v.loi.is_empty() { ui.colored_label(th().bad, &v.loi); }
        if v.st == St::CanXem { for c in &v.canh_bao { ui.horizontal_wrapped(|ui| { ui.colored_label(th().warn, "•"); ui.label(c); }); } }
        if let Some((w, h)) = tt.hong.get(&id) {
            let mut bo = false;
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(th().bad, noi_loi(h));
                if h.ma == "dut" || h.ma == "qua-lau" || h.ma == "dang-ban" || h.ma == "mat-mang" { if ui.button(t!("Thử lại")).tip(t!("Chạy lại việc này, phần đã xong không làm lại")).clicked() { lam.push(Lam::Chay(w.clone())); } }
                bo = ui.button(t!("Bỏ")).tip(t!("Ẩn dòng báo lỗi này")).clicked();
            });
            if bo { tt.hong.remove(&id); }
        }
        ui.add_space(2.0);
        ui.add_enabled_ui(!ban, |ui| ui.horizontal_wrapped(|ui| for n in v.st.nut() { match n {
            Nut::LamNgay => if ui.add(chinh(t!("Làm ngay"))).tip(t!("Làm timeline và tiêu đề cho video này")).clicked() { lam.push(Lam::Chay(lai(false))); },
            Nut::BoQua => if ui.button(t!("Bỏ qua")).tip(t!("Không làm video này, ẩn khỏi danh sách")).clicked() { lam.push(Lam::Chay(Viec::BoQua(id.clone()))); },
            Nut::Ngay => {
                let e = ui.add(TextEdit::singleline(&mut tt.ngay).margin(vec2(8.0, 5.0)).desired_width(130.0).hint_text(t!("ngày/tháng/năm")));
                let ok = !tt.ngay.trim().is_empty();
                if (ui.add_enabled(ok, if ok { chinh(t!("Làm tiếp")) } else { Button::new(t!("Làm tiếp")) }).tip(t!("Làm timeline và tiêu đề với ngày này")).clicked() || e.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))) && ok { lam.push(Lam::Chay(Viec::Lam { nguon: id.clone(), ngay: Some(tt.ngay.trim().into()), video: None, lam_lai: false })); }
            }
            Nut::ThuLai => if ui.add(chinh(t!("Thử lại"))).tip(t!("Chạy lại việc này, phần đã xong không làm lại")).clicked() { lam.push(Lam::Chay(lai(false))); },
            Nut::DungFile => if ui.button(t!("Dùng file phụ đề")).tip(t!("Chọn file .srt hoặc .vtt để làm, không chờ YouTube nữa")).clicked() { lam.push(Lam::Pick(Pick::Srt)); },
            Nut::Duyet => {
                let ok = !s.hong();
                if ui.add_enabled(ok, if ok { chinh(t!("Duyệt")) } else { Button::new(t!("Duyệt")) }).tip(if ok { t!("Đồng ý với tiêu đề và timeline này") } else { t!("Hãy sửa chỗ đang báo đỏ trước.") }).clicked() { lam.push(Lam::Sau(id.clone(), Viec::Duyet(id.clone()))); }
            }
            Nut::LamLai => if ui.button(chu_lam_lai()).tip(t!("Làm timeline và tiêu đề mới, tốn thêm một lượt Claude")).clicked() { lam.push(Lam::Hoi(lai(true))); },
            Nut::Day => {
                let co = ma_yt(&tt.so, &v).is_some();
                let g = tt.so.gui.get(&id);
                let ok = co && s.yen() && !g.map(|g| g.cho() || g.s == "done" && dung_ban(g, &v)).unwrap_or(false);
                if ui.add_enabled(ok, if ok { chinh(t!("Đẩy sang Tracker")) } else { Button::new(t!("Đẩy sang Tracker")) }).tip(if co { t!("Tracker hiện bản cũ và bản mới, bạn bấm ở đó thì YouTube mới đổi") } else { t!("Gắn link YouTube của video này trước") }).clicked() { lam.push(Lam::Day(id.clone())); }
            }
            Nut::Chep => if ui.button(t!("Chép cả hai")).tip(t!("Chép tiêu đề và timeline để dán vào YouTube")).clicked() { lam.push(Lam::Chep(format!("{}\n\n{}", s.tieu_de.chu.trim(), s.timeline.chu.trim()))); },
            Nut::MoVideo => if let Some(y) = v.youtube_id.as_ref().filter(|y| y.len() == 11 && y.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')) { if ui.add(chinh(t!("Mở video"))).tip(t!("Mở video trên YouTube trong trình duyệt")).clicked() { lam.push(Lam::Mo(y.clone())); } },
        } }));
        khoi_tracker(&tt.noi, &tt.so, &tt.pd_hen, &tt.pd_loi, &mut tt.link_yt, tt.khong_mo, ui, &v, ban, lam);
        if !matches!(v.st, St::CanXem | St::SanSang | St::DaDuyet | St::DaDang) && v.tieu_de.is_empty() && v.timeline.is_empty() { return; }
        ui.add_space(6.0);
        if !v.ten.is_empty() { ten_hoi(&mut tt.ten, &mut tt.ten_cho, ui, &v, ban, lam); }
        ui.add_enabled_ui(!ban, |ui| {
            tieu_de(&mut s.tieu_de, ui, &v, lam);
            ui.add_space(8.0);
            timeline(&mut s.timeline, ui, dai, lam);
        });
        if !v.y.is_empty() {
            ui.add_space(8.0);
            ui.label(bold(t!("Ý nổi bật"))).tip(t!("Để nghĩ chữ cho ảnh bìa"));
            for y in &v.y {
                ui.horizontal_wrapped(|ui| {
                    if !y.moc.is_empty() { nut_moc(ui, &y.moc, y.giay as i64, dai, lam); }
                    ui.label(&y.chu);
                    if !y.goi_y.is_empty() { ui.label(bold(&y.goi_y).color(th().acc2)).tip(t!("Gợi ý chữ cho ảnh bìa")); }
                });
            }
        }
        ui.add_space(6.0);
    });
    let luu = ui.data_mut(|d| d.remove_temp::<bool>(Id::new("tt-luu"))).unwrap_or(false);
    if luu { tt.luu(&id, true); }
}
/// phần nói chuyện với Tracker trong chi tiết của một video: phụ đề, link, và lần đẩy gần nhất
#[allow(clippy::too_many_arguments)]
fn khoi_tracker(noi: &Noi, so: &So, hen: &HashMap<String, u64>, loi: &HashMap<String, String>, link: &mut String, khong_mo: bool, ui: &mut Ui, v: &Video, ban: bool, lam: &mut Vec<Lam>) {
    let (tk, yid) = (noi.tt(), ma_yt(so, v));
    // Tracker chưa sẵn sàng: nói lý do và cho mở nó
    let chua = |ui: &mut Ui, lam: &mut Vec<Lam>, can_sua: bool| -> bool {
        let s = match &tk {
            _ if noi.dang_mo() => { ui.add(Spinner::new().size(13.0).color(th().acc)); ui.label(t!("Đang mở Tracker…")); return true; }
            Tk::ChuaCo | Tk::ChuaBiet => { ui.label(RichText::new(t!("Chưa thấy PewPew Tracker bản 0.3.0 trở lên. Cập nhật Tracker rồi mở nó một lần.")).color(th().dim)); return true; }
            Tk::KhacBan => { ui.colored_label(th().warn, t!("PewHauKy và Tracker đang khác bản. Hãy cập nhật cả hai app.")); return true; }
            Tk::Tat if khong_mo => t!("Không tự mở được Tracker, bạn mở nó bằng tay nhé."),
            Tk::Tat => t!("PewPew Tracker đang đóng."),
            Tk::Mo { noi: false, .. } => t!("Tracker chưa nối YouTube. Nối trong Cài đặt của Tracker."),
            Tk::Mo { sua: false, .. } if can_sua => t!("Tracker cần nối lại YouTube một lần, trong Cài đặt của Tracker."),
            Tk::Mo { .. } => return false,
        };
        ui.colored_label(th().warn, s);
        if ui.button(t!("Mở Tracker")).tip(t!("Mở app PewPew Tracker hoặc đưa nó lên trước")).clicked() { lam.push(Lam::MoTracker); }
        true
    };
    if v.st == St::ChoPhuDe || v.st == St::Loi && so.phu_de.get(yid.as_deref().unwrap_or("")).map(|p| p.id.as_ref() != Some(&v.id)).unwrap_or(yid.is_some()) {
        let Some(y) = yid.clone() else { return };
        ui.horizontal_wrapped(|ui| {
            if ban { return; }
            if noi.dang_lay(&y) { ui.add(Spinner::new().size(13.0).color(th().acc)); ui.label(t!("Tracker đang lấy phụ đề từ YouTube…")); return; }
            if chua(ui, lam, true) { return; }
            if let Some(e) = loi.get(&y) { ui.colored_label(th().bad, e); }
            else if let Some(t) = hen.get(&y).filter(|t| v.st == St::ChoPhuDe && **t > noi::gio()) {
                let m = (t - noi::gio()).div_ceil(60);
                ui.label(RichText::new(if m < 90 { t!("YouTube chưa có phụ đề tự động. Tracker hỏi lại sau {} phút.", m) } else { t!("YouTube chưa có phụ đề tự động. Tracker hỏi lại sau {} giờ.", (m + 30) / 60) }).color(th().dim));
            }
            if ui.button(t!("Lấy phụ đề ngay")).tip(t!("Nhờ Tracker tải phụ đề của video này qua tài khoản YouTube đã nối")).clicked() { lam.push(Lam::LayPhuDe(y.clone())); }
        });
        return;
    }
    if !matches!(v.st, St::DaDuyet | St::DaDang) { return; }
    if yid.is_none() && v.st == St::DaDuyet {
        ui.horizontal_wrapped(|ui| {
            ui.label(t!("Link YouTube của video này:"));
            let e = ui.add(TextEdit::singleline(link).margin(vec2(8.0, 5.0)).desired_width(300.0).hint_text("https://youtu.be/…"));
            let m = noi::ma_link(link);
            let b = ui.add_enabled(m.is_some(), Button::new(t!("Gắn link"))).tip(t!("Nhớ link này để đẩy tiêu đề và timeline đúng video"));
            if let Some(m) = m { if b.clicked() || e.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) { lam.push(Lam::GanLink(v.id.clone(), m)); } }
            else if !link.trim().is_empty() { ui.colored_label(th().bad, t!("Link này không phải link video YouTube.")); }
        });
    }
    let Some(g) = so.gui.get(&v.id) else {
        // chưa đẩy lần nào: chỉ nói khi Tracker đang mở mà thiếu quyền, vì bấm Đẩy thì app tự mở Tracker
        if v.st == St::DaDuyet && matches!(tk, Tk::Mo { sua: false, .. } | Tk::KhacBan | Tk::ChuaCo) { ui.horizontal_wrapped(|ui| { chua(ui, lam, true); }); }
        return;
    };
    if g.s == "done" && (v.st == St::DaDang || !dung_ban(g, v)) { return; }
    ui.horizontal_wrapped(|ui| {
        let lai = match g.s.as_str() {
            _ if g.cho() && g.rut => { ui.label(RichText::new(t!("Đang rút lại bản đã đẩy…")).color(th().dim)); return; }
            "gui" => { if !chua(ui, lam, false) { ui.add(Spinner::new().size(13.0).color(th().acc)); ui.label(t!("Đang gửi sang Tracker…")); } if ui.button(t!("Rút lại")).tip(t!("Không đưa bản này lên YouTube nữa")).clicked() { lam.push(Lam::Rut(v.id.clone())); } return; }
            "new" => {
                ui.colored_label(th().acc, t!("Đang chờ bạn bấm Thay trên YouTube trong Tracker."));
                if !chua(ui, lam, true) && ui.button(t!("Mở Tracker")).tip(t!("Mở app PewPew Tracker hoặc đưa nó lên trước")).clicked() { lam.push(Lam::MoTracker); }
                if ui.button(t!("Rút lại")).tip(t!("Không đưa bản này lên YouTube nữa")).clicked() { lam.push(Lam::Rut(v.id.clone())); }
                return;
            }
            "done" => { ui.colored_label(th().good, t!("Tracker đã thay trên YouTube.")); return; }
            "loi" => { ui.colored_label(th().bad, &g.loi); false }
            "undone" => { ui.colored_label(th().warn, t!("Bạn đã hoàn tác trên YouTube trong Tracker.")); true }
            "rejected" => { ui.label(RichText::new(t!("Bạn đã bỏ bản này trong Tracker.")).color(th().dim)); false }
            _ => { ui.label(RichText::new(t!("Bản đã đẩy không còn chờ trong Tracker.")).color(th().dim)); false }
        };
        // ở trạng thái đã đăng không có nút Đẩy, nên sau khi hoàn tác thì đẩy lại từ đây
        if lai && v.st == St::DaDang && yid.is_some() && ui.button(t!("Đẩy lại sang Tracker")).tip(t!("Tracker hiện bản cũ và bản mới, bạn bấm ở đó thì YouTube mới đổi")).clicked() { lam.push(Lam::Day(v.id.clone())); }
    });
}
fn luu_ngay(ui: &Ui) { ui.data_mut(|d| d.insert_temp(Id::new("tt-luu"), true)); }
fn tinh_trang(f: &Truong, ui: &mut Ui) { if f.loi.is_none() && !f.yen() { ui.label(nho(if f.gui.is_some() { t!("Đang lưu…") } else { t!("Chưa lưu") })); } else if f.yen() && f.luc.is_some() { ui.label(nho(t!("Đã lưu"))); } }
fn bao_loi(f: &mut Truong, ui: &mut Ui) {
    let Some(h) = f.loi.clone() else { return };
    ui.horizontal_wrapped(|ui| {
        ui.colored_label(th().bad, noi_loi(&h));
        ui.label(nho(t!("Chữ bạn gõ vẫn còn, chưa lưu.")));
        if ui.button(t!("Lưu lại")).tip(t!("Thử lưu chữ này lần nữa")).clicked() { f.loi = None; luu_ngay(ui); }
    });
}
fn go(f: &mut Truong, e: &Response, ui: &Ui) {
    if e.changed() { f.go(); }
    f.focus = e.has_focus();
    if e.lost_focus() { luu_ngay(ui); }
}
fn ten_hoi(ten: &mut HashMap<(String, String), String>, cho: &mut HashSet<(String, String)>, ui: &mut Ui, v: &Video, ban: bool, lam: &mut Vec<Lam>) {
    egui::Frame::new().fill(th().soft).corner_radius(10).inner_margin(Margin::symmetric(12, 10)).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.label(bold(t!("Tên này viết đúng chưa?")));
        for t in &v.ten {
            let k = (v.id.clone(), t.nghe.clone());
            let doi = cho.contains(&k);
            ui.push_id(&t.nghe, |ui| ui.add_enabled_ui(!doi && !ban, |ui| ui.horizontal(|ui| {
                ui.label(if t.moc.is_empty() { t.nghe.clone() } else { format!("{} ({})", t.nghe, t.moc) });
                let b = ten.entry(k.clone()).or_insert_with(|| t.dung.clone());
                ui.add(TextEdit::singleline(b).margin(vec2(8.0, 5.0)).desired_width(190.0).hint_text(t!("Tên viết đúng")));
                let g = |dung: &str| Lam::Chay(Viec::TenHoi { id: v.id.clone(), nghe: t.nghe.clone(), dung: dung.into() });
                let ok = !b.trim().is_empty();
                let mut gui = None;
                if ui.add_enabled(ok, Button::new(t!("Đúng"))).tip(t!("Sửa tên này trong tiêu đề, timeline, và nhớ cho video sau")).clicked() { gui = Some(g(b.trim())); }
                if ui.button(t!("Bỏ qua")).tip(t!("Giữ nguyên, không hỏi lại tên này")).clicked() { gui = Some(g("")); }
                // chữ đang sửa phải lưu trước, vì bộ máy sẽ thay tên trong tiêu đề và timeline
                if let Some(x) = gui { luu_ngay(ui); cho.insert(k.clone()); lam.push(x); }
            })));
        }
    });
    ui.add_space(8.0);
}
fn tieu_de(f: &mut Truong, ui: &mut Ui, v: &Video, lam: &mut Vec<Lam>) {
    ui.horizontal(|ui| {
        ui.label(bold(t!("Tiêu đề")));
        let n = f.chu.chars().count();
        ui.label(RichText::new(format!("{n}/100")).small().color(if n > 100 || n == 0 { th().bad } else { th().dim })).tip(t!("YouTube nhận tối đa 100 ký tự"));
        tinh_trang(f, ui);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| if ui.button(t!("Chép tiêu đề")).tip(t!("Chép tiêu đề để dán chỗ khác")).clicked() { lam.push(Lam::Chep(f.chu.clone())); });
    });
    for g in &v.goi_y {
        let on = f.chu == *g;
        let w = ui.available_width();
        let e = ui.add(Button::new(RichText::new(g).color(th().ink)).wrap().min_size(vec2(w, 28.0)).fill(if on { th().soft } else { th().btn }).stroke(Stroke::new(1.0_f32, if on { th().acc } else { th().line }))).tip(t!("Dùng gợi ý này"));
        if e.clicked() && !on { f.chu = g.clone(); f.go(); luu_ngay(ui); }
    }
    let e = ui.add(TextEdit::singleline(&mut f.chu).id_salt(("td", &v.id)).margin(vec2(8.0, 6.0)).desired_width(ui.available_width() - 16.0));
    go(f, &e, ui);
    bao_loi(f, ui);
}
fn nut_moc(ui: &mut Ui, chu: &str, giay: i64, dai: i64, lam: &mut Vec<Lam>) {
    let t = giay * 1_000_000;
    if giay >= 0 && t < dai { if ui.add(Button::new(RichText::new(chu).color(th().acc2)).small()).tip(t!("Nhảy tới {} trong video đang mở", chu)).clicked() { lam.push(Lam::Nhay(t)); } } else { ui.label(RichText::new(chu).color(th().dim)); }
}
fn timeline(f: &mut Truong, ui: &mut Ui, dai: i64, lam: &mut Vec<Lam>) {
    ui.horizontal(|ui| {
        ui.label(bold(if crate::lang::code() == "ru" { "Таймлайн" } else { "Timeline" }));
        ui.label(nho(if dai > 0 { t!("Bấm mũi tên cạnh một mốc để nhảy tới đó trong video đang mở") } else { t!("Mở video trong app thì bấm được vào mốc để nhảy tới đó") }));
        tinh_trang(f, ui);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| if ui.button(t!("Chép timeline")).tip(t!("Chép timeline để dán chỗ khác")).clicked() { lam.push(Lam::Chep(f.chu.clone())); });
    });
    let x = ui.cursor().left();
    let o = ui.horizontal_top(|ui| {
        if dai > 0 { ui.add_space(26.0); }
        TextEdit::multiline(&mut f.chu).id_salt("tl").margin(vec2(8.0, 6.0)).desired_rows(8).desired_width(ui.available_width() - 16.0).show(ui)
    }).inner;
    go(f, &o.response, ui);
    let mut dau = true;
    for (i, r) in o.galley.rows.iter().enumerate() {
        if dau {
            let l: String = r.glyphs.iter().map(|g| g.chr).collect();
            if let Some(m) = moc(&l).filter(|m| m * 1_000_000 < dai) {
                let y = o.galley_pos.y + r.rect.center().y;
                let q = Rect::from_center_size(pos2(x + 12.0, y), vec2(22.0, r.rect.height().max(18.0)));
                let e = ui.interact(q, ui.id().with(("moc", i)), Sense::click());
                if e.hovered() { ui.painter().rect_filled(q, 5.0, th().hover); }
                icon(ui.painter(), Rect::from_center_size(q.center(), vec2(15.0, 15.0)), Ic::Play, if e.hovered() { th().acc } else { th().dim });
                if e.tip(t!("Nhảy tới {} trong video đang mở", hms(m * 1_000_000))).clicked() { lam.push(Lam::Nhay(m * 1_000_000)); }
            }
        }
        dau = r.ends_with_newline;
    }
    bao_loi(f, ui);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tu_luu() {
        let mut f = Truong { chu: "a".into(), goc: "a".into(), ..Default::default() };
        assert_eq!(f.luu(true), None);
        f.chu = "ab".into(); f.go();
        assert_eq!(f.luu(false), None); // vừa gõ xong, chưa lưu
        f.nhan("khác"); assert_eq!(f.chu, "ab"); // còn chỗ chưa lưu thì không bị chép đè
        assert_eq!(f.luu(true).as_deref(), Some("ab"));
        assert_eq!(f.luu(true), None); // đang gửi
        // gõ tiếp trong lúc đang lưu: bản cũ bị từ chối cũng không báo, chờ lưu bản mới
        f.chu = "abc".into(); f.go();
        f.xong("ab".into(), Err(Hong { ma: "tieu-de-sai".into(), loi: "x".into() }));
        assert!(f.loi.is_none() && f.luu(true).as_deref() == Some("abc"));
        f.xong("abc".into(), Err(Hong { ma: "tieu-de-sai".into(), loi: "x".into() }));
        assert!(f.loi.is_some() && f.luu(true).is_none() && f.chu == "abc"); // giữ nguyên chữ, không gửi lại mãi
        f.chu = "ac".into(); f.go();
        let g = f.luu(true).unwrap();
        f.xong(g, Ok(()));
        assert!(f.yen());
        f.nhan("AC"); assert_eq!((f.chu.as_str(), f.goc.as_str()), ("AC", "AC"));
        f.focus = true; f.nhan("đổi"); assert_eq!(f.chu, "AC"); // đang đặt con trỏ thì không đổi chữ
    }
}
