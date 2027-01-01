//! Trạng thái và thao tác của app; phần vẽ nằm ở view.rs và dialogs.rs
use crate::lang::Dec;
use crate::audio::AudioOut;
use crate::chatview::ChatView;
use crate::encoder::*;
use crate::export::*;
use crate::gl::YuvGl;
use crate::keys::Act;
use crate::player::{Pic, Player};
use crate::project::*;
use crate::thumbs::Thumbs;
use crate::util::*;
use crate::wave::Wave;
use eframe::egui::{self, *};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Settings {
    /// vi, en hoặc ru; trống là chưa chọn
    pub lang: String,
    /// nền sáng thay cho nền tối
    pub light: bool,
    /// tự đổi sáng lúc 6 giờ, tối lúc 18 giờ
    pub auto_theme: bool,
    /// buổi đã đổi màu gần nhất, để màu bấm tay được giữ tới mốc 6 giờ kế tiếp
    pub theme_slot: i64,
    /// cỡ chữ và nút, phần trăm so với bản 0.3
    pub scale: u32,
    /// tự xem có bản mới lúc mở app
    pub check_update: bool,
    pub volume: f32,
    pub muted: bool,
    pub ffmpeg: String,
    pub tt_dir: String,
    pub chat_dirs: Vec<PathBuf>,
    pub video_dir: Option<PathBuf>,
    pub out_dir: Option<PathBuf>,
    pub step: usize,
    pub skip_cuts: bool,
    pub recent: Vec<String>,
    /// vị trí chat đã nhớ, theo độ phân giải video và kiểu file chat
    pub places: BTreeMap<String, Place>,
    /// phím người dùng đã đổi: tên thao tác -> phím
    pub keys: BTreeMap<String, String>,
}
impl Default for Settings {
    fn default() -> Self { Settings { lang: String::new(), light: false, auto_theme: true, theme_slot: 0, scale: 115, check_update: true, volume: 0.8, muted: false, ffmpeg: String::new(), tt_dir: String::new(), chat_dirs: vec![], video_dir: None, out_dir: None, step: 0, skip_cuts: true, recent: vec![], places: BTreeMap::new(), keys: BTreeMap::new() } }
}
impl Settings {
    /// đọc cài đặt và bật đúng ngôn ngữ; cài đặt của bản cũ (chưa có mục ngôn ngữ) là tiếng Việt
    pub fn load() -> Settings {
        let old = std::fs::read_to_string(data_dir().join("cai-dat.json")).ok().and_then(|t| serde_json::from_str::<Settings>(&t).ok());
        let had = old.is_some();
        let mut s = old.unwrap_or_default();
        if s.lang.is_empty() { s.lang = if had { "vi" } else { crate::lang::guess() }.into(); }
        crate::lang::set(&s.lang);
        s.follow_clock();
        crate::theme::set(s.light);
        s.scale = s.scale.clamp(100, 150);
        s
    }
    /// qua mốc 6 giờ thì đổi màu theo buổi; trả về true khi vừa sang buổi mới
    pub fn follow_clock(&mut self) -> bool {
        let n = crate::theme::slot();
        if !self.auto_theme || n == self.theme_slot { return false; }
        self.theme_slot = n;
        self.light = crate::theme::day(n);
        true
    }
}
/// Chỗ đặt chat: mép trái, mép trên và dưới, bề ngang (tỉ lệ khung hình), độ đậm
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Place { pub x: f64, pub top: f64, pub bottom: f64, pub w: f64, pub opacity: f32 }
pub const SPEEDS: [f64; 7] = [0.5, 1.0, 1.25, 1.5, 2.0, 3.0, 4.0];
#[derive(PartialEq, Clone, Copy)]
pub enum Tab { Edit, Timeline }
#[derive(PartialEq, Clone, Copy)]
pub enum Side { Cuts, Clips, Chat }

pub struct Found { pub path: String, pub info: Result<MediaInfo, String>, pub chats: Vec<(String, MediaInfo, i64, bool)> }
pub enum Ev {
    Found(Vec<Found>, Add),
    Chat { path: String, info: Result<MediaInfo, String> },
    Hw(Hardware),
    OpenDlg(Pick, Vec<PathBuf>),
    Progress(u64, Progress),
    ExportEnd(u64, Option<String>),
}
#[derive(Clone, Copy, PartialEq)]
pub enum Pick { Video, Join, Chat, Project, SaveProject, Out, Ffmpeg, TtDir, Srt, TtVideo, Relink }

/// Video mới thêm vào đâu: ghép vào dự án đang mở, mở thành dự án mới, hay hỏi (khi kéo thả)
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Add { Join, New, Ask }
/// việc làm tiếp sau khi hỏi về dự án chưa lưu
#[derive(Clone, PartialEq)]
pub enum Next { New, Video, Reopen(u64), Project(Option<String>) }

pub struct App {
    pub ctx: egui::Context,
    pub pr: Project,
    pub undo: Vec<(Vec<Clip>, usize)>,
    pub redo: Vec<(Vec<Clip>, usize)>,
    pub set: Settings,
    pub player: Player,
    pub out: Arc<AudioOut>,
    pub thumbs: Thumbs,
    /// ảnh xem trước khi rê chuột trên thanh thời gian
    pub peek: Thumbs,
    pub peek_tex: Option<(i64, u64, TextureHandle)>,
    pub wave: Wave,
    pub gl: Arc<Mutex<YuvGl>>,
    pub chatviews: HashMap<String, ChatView>,
    pub chat_tex: HashMap<String, (u64, TextureHandle)>,
    pub thumb_tex: HashMap<i64, (u64, TextureHandle, u64)>,
    pub frame_no: u64,
    pub loaded: Option<String>,
    /// vị trí con trỏ (khung đang xem)
    pub cur: i64,
    pub pic: Option<Arc<Pic>>,
    pub speed: f64,
    pub tab: Tab,
    pub side: Side,
    pub sel_cut: Option<usize>,
    pub sel_chat: Option<usize>,
    pub zoom: Option<(f64, f64)>,
    pub jog: Option<(i64, f32)>,
    /// đang phát thì bị kéo hoặc lăn chuột tạm dừng, xong sẽ phát tiếp
    pub resume: bool,
    /// mốc vừa kéo xong, chờ khung hình ở đó hiện ra để đặt mốc vào đúng đầu khung
    pub snap: Option<u8>,
    /// lần lăn chuột gần nhất, ngừng lăn một chút thì mới tua đúng khung và phát tiếp
    pub settle: Option<Instant>,
    /// con trỏ ở lần vẽ thanh thời gian trước, để khung nhìn theo khi con trỏ nhảy đi nơi khác
    pub view_at: i64,
    /// hai mốc do app đặt khi bỏ một vết cắt, không tính là người dùng đã chọn
    pub auto_sel: Option<(i64, i64)>,
    /// đang hỏi vì xuất cả video trong khi hai mốc đã đặt
    pub ask_sel: bool,
    pub place_dirty: Option<usize>,
    pub drag_chat: Option<(u8, Chat, Pos2)>,
    pub tx: Sender<Ev>,
    pub rx: Receiver<Ev>,
    pub picking: bool,
    pub loading: usize,
    pub found: Vec<(Found, bool, Vec<bool>)>,
    pub msg: Option<(String, String)>,
    pub toast: Option<(String, Instant)>,
    pub hw: Option<Hardware>,
    pub show_export: bool,
    pub drives: Vec<(String, String, u64)>,
    pub pick_at: Option<PathBuf>,
    pub out_path: String,
    pub overwrite_ok: Option<String>,
    pub q: crate::queue::Queue,
    pub show_queue: bool,
    /// vừa thêm vào hàng đợi: (tên file, số video xếp trước)
    pub added: Option<(String, usize)>,
    pub queued_sig: String,
    pub add: Add,
    pub ask_add: bool,
    pub show_settings: bool,
    pub show_help: bool,
    pub show_update: bool,
    /// có video xuất lỗi mà người dùng chưa mở hàng đợi ra xem
    pub fail_new: bool,
    pub title: String,
    pub logo: Option<TextureHandle>,
    pub key_wait: Option<String>,
    pub key_note: Option<String>,
    pub tc_edit: Option<String>,
    pub off_edit: Option<String>,
    pub saved_sig: String,
    pub last_auto: Instant,
    pub file_sig: String,
    pub confirm_close: bool,
    pub confirm_new: Option<Next>,
    pub closing: bool,
    pub tt: crate::tt::Tt,
    pub relink: Option<(usize, Option<usize>)>,
}

pub const STEPS: [(i64, &str); 9] = [(0, "từng khung"), (500_000, "0,5 giây"), (1_000_000, "1 giây"), (5_000_000, "5 giây"), (10_000_000, "10 giây"), (30_000_000, "30 giây"), (60_000_000, "1 phút"), (300_000_000, "5 phút"), (900_000_000, "15 phút")];
/// ngừng lăn chuột chừng này thì coi là lăn xong
const ROLL_MS: u64 = 220;
const VIDEO_EXT: [&str; 10] = ["mp4", "mov", "mkv", "webm", "avi", "ts", "m4v", "flv", "mts", "m2ts"];

impl App {
    pub fn new(cc: &eframe::CreationContext, files: Vec<PathBuf>) -> App {
        let ctx = cc.egui_ctx.clone();
        let set = Settings::load();
        crate::view::style(&ctx);
        let c = ctx.clone();
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(move || c.request_repaint());
        let out = AudioOut::open();
        out.set_volume(if set.muted { 0.0 } else { set.volume });
        let (tx, rx) = channel();
        let tt = crate::tt::Tt::new(&ctx, &set.tt_dir);
        let mut a = App {
            player: Player::new(wake.clone(), out.clone()), out, thumbs: Thumbs::new(wake.clone(), crate::thumbs::TH, 900), peek: Thumbs::new(wake.clone(), crate::thumbs::TH_BIG, 150), peek_tex: None, wave: Wave::new(wake), gl: Default::default(), ctx, pr: Project::default(), undo: vec![], redo: vec![], set,
            chatviews: HashMap::new(), chat_tex: HashMap::new(), thumb_tex: HashMap::new(), frame_no: 0, loaded: None, cur: 0, pic: None, speed: 1.0, tab: Tab::Edit, side: Side::Cuts, sel_cut: None, sel_chat: None, zoom: None, jog: None, resume: false, snap: None, settle: None, view_at: 0, auto_sel: None, ask_sel: false, place_dirty: None, drag_chat: None,
            tx, rx, picking: false, loading: 0, found: vec![], msg: None, toast: None, hw: None, show_export: false, drives: vec![], pick_at: None, out_path: String::new(), overwrite_ok: None, q: Default::default(), show_queue: false, added: None, queued_sig: String::new(), add: Add::Join, ask_add: false, show_settings: false, show_help: false, show_update: false, fail_new: false, title: String::new(), logo: None, key_wait: None, key_note: None, tc_edit: None, off_edit: None,
            saved_sig: String::new(), last_auto: Instant::now(), file_sig: String::new(), confirm_close: false, confirm_new: None, closing: false, tt, relink: None,
        };
        a.probe_hw();
        if files.iter().any(|p| !crate::tt::la_phu_de(p)) {
            a.tha(files, Add::New);
        } else if let Some(p) = std::fs::read_to_string(data_dir().join("phien-truoc.json")).ok().and_then(|t| serde_json::from_str::<Project>(&t).ok()).filter(|p| !p.clips.is_empty()) {
            a.pr = p;
            a.file_sig = a.pr.file.clone().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
            a.sync_active();
            if files.is_empty() { a.say(t!("Đã mở lại phiên làm việc trước.")); } else { a.tha(files, Add::New); }
        } else if !files.is_empty() { a.tha(files, Add::New); }
        a.queue_load();
        crate::update::cleanup();
        if a.set.check_update { a.check_update(true); }
        a
    }
    pub fn say(&mut self, s: impl Into<String>) { self.toast = Some((s.into(), Instant::now())); self.ctx.request_repaint(); }
    pub fn alert(&mut self, t: impl Into<String>, s: impl Into<String>) { let (t, s) = (t.into(), s.into()); log(&format!("Message shown: {t}. {s}")); self.msg = Some((t, s)); }
    pub fn save_settings(&self) { let _ = save_atomic(&data_dir().join("cai-dat.json"), &serde_json::to_string_pretty(&self.set).unwrap()); }
    /// đổi nền sáng hoặc tối, giữ tới mốc 6 giờ kế tiếp
    pub fn set_light(&mut self, light: bool, ctx: &egui::Context) {
        self.set.light = light;
        self.set.theme_slot = crate::theme::slot();
        crate::theme::set(light);
        crate::view::colors(ctx);
        ctx.request_repaint();
        self.save_settings();
    }
    pub fn check_update(&self, quiet: bool) { let c = self.ctx.clone(); crate::update::check(quiet, move || c.request_repaint()); }
    /// Tiến độ trên icon ở thanh taskbar và trên tiêu đề cửa sổ.
    fn show_progress(&mut self, ctx: &egui::Context) {
        use crate::queue::St;
        use crate::taskbar::{set, State};
        if self.show_queue { self.fail_new = false; }
        let run = self.q.run.as_ref().and_then(|r| self.q.items.iter().find(|i| i.id == r.id && i.st == St::Run)).map(|i| i.prog.p);
        match run {
            Some(p) => set(State::Run, p),
            None if self.q.hold && self.queue_live() > 0 => set(State::Paused, 1.0),
            None if self.fail_new => set(State::Failed, 1.0),
            None => set(State::Off, 0.0),
        }
        let t = match run { Some(p) => format!("{:.0}% · PewHauKy", (p * 100.0).floor()), None => "PewHauKy".into() };
        if t != self.title { ctx.send_viewport_cmd(ViewportCommand::Title(t.clone())); self.title = t; }
    }
    pub fn set_lang(&mut self, code: &str) {
        self.set.lang = code.into();
        crate::lang::set(code);
        self.save_settings();
        self.toast = None;
        // tên bộ mã hóa và lời giải thích do tiến trình dò trả về cũng cần đổi theo
        if self.hw.is_some() { self.probe_hw(); }
        self.ctx.request_repaint();
    }
    pub fn probe_hw(&mut self) {
        // thử trong tiến trình riêng: driver lỗi cũng không kéo app sập theo
        let (tx, c, ff) = (self.tx.clone(), self.ctx.clone(), self.set.ffmpeg.clone());
        self.hw = None;
        std::thread::spawn(move || {
            let h = std::env::current_exe().ok().and_then(|e| no_window(std::process::Command::new(e).arg("--probe").env("PEW_LANG", crate::lang::code()).arg(ff)).output().ok()).and_then(|o| serde_json::from_slice::<Hardware>(&o.stdout).ok()).unwrap_or_default();
            log(&format!("GPU check: encoders {:?}, decoder {}, ffmpeg on this PC: {}\n{}", h.encoders, h.decode, h.ffmpeg.as_deref().unwrap_or("not found"), h.notes.join("\n")));
            let _ = tx.send(Ev::Hw(h));
            c.request_repaint();
        });
    }

    // ------------------------------------------------------------ mở file
    pub fn pick(&mut self, k: Pick) {
        if self.picking { return; }
        self.picking = true;
        let (tx, c) = (self.tx.clone(), self.ctx.clone());
        let vdir = self.set.video_dir.clone();
        let cdir = self.pr.clip().and_then(|c| Path::new(&c.path).parent().map(|p| p.to_path_buf()));
        let odir = self.set.out_dir.clone();
        let at = self.pick_at.take();
        let name = self.pr.file.clone().map(|f| file_name(&f)).unwrap_or_else(|| self.pr.clip().map(|c| format!("{}.pewhauky", stem(&c.path))).unwrap_or(if crate::lang::code() == "vi" { "du-an.pewhauky" } else { "project.pewhauky" }.into()));
        let (op, ext) = (self.out_path.clone(), self.pr.export.container.clone());
        std::thread::spawn(move || {
            let mut d = rfd::FileDialog::new();
            let set = |d: rfd::FileDialog, p: Option<PathBuf>| match p.filter(|p| p.is_dir()) { Some(p) => d.set_directory(p), None => d };
            let r: Vec<PathBuf> = match k {
                Pick::Video | Pick::Join | Pick::Relink => { d = set(d, vdir).add_filter("Video", &VIDEO_EXT).add_filter(t!("Mọi file"), &["*"]); d.set_title(t!("Chọn video")).pick_files().unwrap_or_default() }
                Pick::Chat => { d = set(d, cdir).add_filter(t!("Chat trong suốt"), &["mov", "mkv", "webm", "avi"]).add_filter(t!("Mọi file"), &["*"]); d.set_title(t!("Chọn file chat")).pick_file().into_iter().collect() }
                Pick::Project => set(d, cdir.or(vdir)).add_filter(t!("Dự án PewHauKy"), &["pewhauky"]).pick_file().into_iter().collect(),
                Pick::SaveProject => set(d, cdir.or(vdir)).add_filter(t!("Dự án PewHauKy"), &["pewhauky"]).set_file_name(name).save_file().into_iter().collect(),
                Pick::Out => {
                    let p = PathBuf::from(&op);
                    set(d, at.or(p.parent().map(|p| p.to_path_buf())).or(odir)).add_filter("Video", &[ext.as_str()]).set_file_name(file_name(&op)).save_file().into_iter().collect()
                }
                Pick::Ffmpeg => d.add_filter("ffmpeg", &["exe"]).pick_file().into_iter().collect(),
                Pick::TtDir => d.pick_folder().into_iter().collect(),
                Pick::Srt => set(d, cdir).add_filter(t!("Phụ đề"), &["srt", "vtt"]).pick_file().into_iter().collect(),
                Pick::TtVideo => set(d, cdir).add_filter(t!("Video"), &VIDEO_EXT).pick_file().into_iter().collect(),
            };
            let _ = tx.send(Ev::OpenDlg(k, r));
            c.request_repaint();
        });
    }
    fn picked(&mut self, k: Pick, v: Vec<PathBuf>) {
        self.picking = false;
        let Some(f) = v.first().map(|p| p.to_string_lossy().into_owned()) else { return };
        match k {
            Pick::Video => self.import(v, Add::New),
            Pick::Join => self.import(v, Add::Join),
            Pick::Chat => self.add_chat_file(f),
            Pick::Project => self.open_project(&f),
            Pick::SaveProject => { self.pr.file = Some(if f.to_lowercase().ends_with(".pewhauky") { f } else { format!("{f}.pewhauky") }); self.save_project(); }
            Pick::Out => { self.out_path = f; self.overwrite_ok = Some(self.out_path.clone()); }
            Pick::Ffmpeg => { self.set.ffmpeg = f; self.save_settings(); self.probe_hw(); }
            Pick::TtDir => { self.set.tt_dir = f; self.save_settings(); self.tt.doi(&self.set.tt_dir); }
            Pick::Srt => self.tt.nguon(f),
            Pick::TtVideo => self.tt.video = Some(f),
            Pick::Relink => {
                if let Some((i, ch)) = self.relink.take() {
                    match (probe(&f), ch) {
                        (Ok(m), None) => {
                            self.push_undo();
                            let c = &mut self.pr.clips[i];
                            if (m.dur - c.info.dur).abs() > 1_000_000 { self.toast = Some((t!("Video vừa chọn dài khác bản cũ, hãy xem lại các chỗ cắt.").into(), Instant::now())); }
                            c.path = f;
                            c.info = m;
                            self.loaded = None;
                            self.sync_active();
                        }
                        (Ok(m), Some(j)) => if let Some(e) = mismatch(&self.pr.clips[i].info, &m) { self.alert(t!("Chat không khớp thời lượng video"), e) } else { self.push_undo(); let c = &mut self.pr.clips[i].chats[j]; c.path = f; c.info = m; }
                        (Err(e), _) => self.alert(t!("Không mở được file"), e),
                    }
                }
            }
        }
    }
    /// Đọc thông tin và tìm chat cùng tên ở luồng phụ, vì file 8 tiếng mất một hai giây để mở.
    pub fn import(&mut self, files: Vec<PathBuf>, add: Add) {
        if files.is_empty() { return; }
        if let Some(d) = files[0].parent() { self.set.video_dir = Some(d.into()); self.save_settings(); }
        self.loading += 1;
        let (tx, c, more) = (self.tx.clone(), self.ctx.clone(), self.set.chat_dirs.clone());
        std::thread::spawn(move || {
            let mut out = vec![];
            for f in &files {
                let p = f.to_string_lossy().into_owned();
                let info = probe(&p);
                let mut chats = vec![];
                if matches!(&info, Ok(i) if !i.alpha) {
                    let mut hits = find_chats(f, &more);
                    // thả cùng lúc một video và một file chat khác tên: vẫn ghép với nhau
                    if hits.is_empty() && files.len() == 2 { hits.extend(files.iter().filter(|x| *x != f).map(|x| ChatHit { path: x.clone(), offset: 0, exact: true })); }
                    for h in hits.into_iter().take(12) {
                        let cp = h.path.to_string_lossy().into_owned();
                        if let Ok(ci) = probe(&cp) { if ci.alpha { chats.push((cp, ci, h.offset, h.exact)); } }
                    }
                }
                out.push(Found { path: p, info, chats });
            }
            let _ = tx.send(Ev::Found(out, add));
            c.request_repaint();
        });
    }
    fn on_found(&mut self, v: Vec<Found>, add: Add) {
        self.add = if self.pr.clips.is_empty() { Add::New } else { add };
        self.loading = self.loading.saturating_sub(1);
        let chat_paths: Vec<String> = v.iter().flat_map(|f| f.chats.iter().map(|c| c.0.clone())).collect();
        let many = v.len();
        for f in v {
            match &f.info {
                Err(e) => self.alert(t!("Không mở được file"), format!("{}\n{e}", file_name(&f.path))),
                Ok(i) if i.alpha => {
                    if chat_paths.contains(&f.path) { continue; }
                    if self.pr.clip().is_some() { let (p, i) = (f.path.clone(), i.clone()); self.put_chat(p, i, 0); } else if many == 1 { self.alert(t!("Đây là file chat"), t!("File này có nền trong suốt. Hãy mở video trước rồi thêm file chat vào.")); }
                }
                Ok(_) => {
                    // mặc định không thêm chat, vì có clip đã sẵn chat trong hình
                    let ticks = vec![false; f.chats.len()];
                    self.found.push((f, true, ticks));
                }
            }
        }
        // không có chat nào để hỏi thì thêm luôn
        if self.add != Add::Ask && self.found.iter().all(|f| f.0.chats.is_empty()) { self.accept_found(true); }
    }
    pub fn accept_found(&mut self, with_chat: bool) {
        let v = std::mem::take(&mut self.found);
        if v.iter().all(|f| !f.1) { return; }
        if self.add == Add::New { self.new_project(); }
        if !self.pr.clips.is_empty() { self.push_undo(); }
        let first = self.pr.clips.len();
        let mut n_chat = 0;
        for (f, on, ticks) in v {
            if !on { continue; }
            let Ok(info) = f.info else { continue };
            let mut c = Clip::new(f.path, info);
            if with_chat {
                for ((p, i, off, _), t) in f.chats.into_iter().zip(ticks) { if t && mismatch(&c.info, &i).is_none() { let mut ch = Chat::new(p, i, off, &c.info); self.use_place(&mut ch, &c.info); c.chats.push(ch); n_chat += 1; } }
            }
            self.pr.clips.push(c);
        }
        self.pr.active = first;
        if self.pr.clips.len() > 1 { self.side = Side::Clips; }
        self.sync_active();
        if n_chat > 0 { self.say(if n_chat == 1 { t!("Đã thêm video cùng chat.").to_string() } else { t!("Đã thêm video cùng {} file chat.", n_chat) }); }
    }
    fn place_key(v: &MediaInfo, c: &MediaInfo) -> String {
        // file cả màn hình và file chỉ có khung chat có gốc toạ độ khác nhau, nên nhớ riêng
        let full = (c.w as f64 / c.h as f64 - v.w as f64 / v.h as f64).abs() < 0.02;
        format!("{}x{}{}", v.w, v.h, if full { "/ca-man-hinh" } else { "" })
    }
    /// đặt chat vào đúng chỗ đã chỉnh lần trước cho video cùng độ phân giải
    pub fn use_place(&self, ch: &mut Chat, v: &MediaInfo) -> bool {
        let Some(p) = self.set.places.get(&Self::place_key(v, &ch.info)) else { return false };
        (ch.x, ch.w, ch.opacity) = (p.x, p.w, p.opacity);
        // chiều cao khung chat đổi theo từng buổi: khung nằm nửa dưới thì giữ mép dưới, nửa trên thì giữ mép trên
        ch.y = if (p.top + p.bottom) / 2.0 > 0.5 { p.bottom - ch.h(v.w as f64, v.h as f64) } else { p.top };
        true
    }
    pub fn remember_place(&mut self, i: usize) {
        let Some(c) = self.pr.clip() else { return };
        let Some(h) = c.chats.get(i) else { return };
        let p = Place { x: h.x, top: h.y, bottom: h.y + h.h(c.info.w as f64, c.info.h as f64), w: h.w, opacity: h.opacity };
        let k = Self::place_key(&c.info, &h.info);
        if self.set.places.get(&k) != Some(&p) { self.set.places.insert(k, p); self.save_settings(); }
    }
    pub fn add_chat_file(&mut self, p: String) {
        if self.pr.clip().is_none() { self.alert(t!("Chưa có video"), t!("Hãy mở video trước rồi thêm chat.")); return; }
        self.loading += 1;
        let (tx, c) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || { let info = probe(&p); let _ = tx.send(Ev::Chat { path: p, info }); c.request_repaint(); });
    }
    fn put_chat(&mut self, p: String, i: MediaInfo, off: i64) {
        if let Some(e) = self.pr.clip().and_then(|c| mismatch(&c.info, &i)) { self.alert(t!("Chat không khớp thời lượng video"), t!("{}\n{}\n\nChat chưa được thêm. Hãy xuất lại chat từ ChatOverlay cho đúng video này.", file_name(&p), e)); return; }
        self.push_undo();
        if let Some(d) = Path::new(&p).parent().map(|d| d.to_path_buf()) { if !self.set.chat_dirs.contains(&d) { self.set.chat_dirs.insert(0, d); self.set.chat_dirs.truncate(4); self.save_settings(); } }
        let alpha = i.alpha;
        let Some(c) = self.pr.clip() else { return };
        let mut ch = Chat::new(p, i, off, &c.info);
        self.use_place(&mut ch, &c.info);
        let c = self.pr.clip_mut().unwrap();
        c.chats.push(ch);
        self.sel_chat = Some(c.chats.len() - 1);
        self.side = Side::Chat;
        if !alpha { self.alert(t!("File chat không có nền trong suốt"), t!("Khung chat vẫn được đè lên nhưng sẽ che mất hình phía sau. Trong ChatOverlay, hãy xuất dạng MOV trong suốt (ProRes 4444).")); }
    }

    // ------------------------------------------------------------ dự án
    pub fn sig(&self) -> String { Self::sig_of(&self.pr) }
    pub fn sig_of(p: &Project) -> String { serde_json::to_string(&Project { active: 0, clips: p.clips.iter().cloned().map(|mut c| { c.cursor = 0; c }).collect(), ..p.clone() }).unwrap_or_default() }
    /// có thay đổi chưa lưu; bản đã nằm trong hàng đợi thì mở lại được từ đó nên coi như đã lưu
    pub fn dirty(&self) -> bool { if self.pr.clips.is_empty() { return false; } let s = self.sig(); s != self.file_sig && s != self.queued_sig }
    /// hỏi trước nếu dự án đang mở chưa lưu, rồi mới làm
    pub fn ask_next(&mut self, n: Next) { if self.dirty() { self.confirm_new = Some(n); } else { self.go_next(n); } }
    pub fn go_next(&mut self, n: Next) {
        match n { Next::New => self.new_project(), Next::Video => self.pick(Pick::Video), Next::Reopen(id) => self.reopen(id), Next::Project(None) => self.pick(Pick::Project), Next::Project(Some(f)) => self.open_project(&f) }
    }
    pub fn set_project(&mut self, p: Project) {
        self.pr = p;
        self.undo.clear();
        self.redo.clear();
        self.loaded = None;
        self.file_sig = self.pr.file.as_ref().and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| serde_json::from_str::<Project>(&t).ok()).map(|p| Self::sig_of(&p)).unwrap_or_default();
        self.queued_sig = self.sig();
        self.sync_active();
    }
    pub fn save_project(&mut self) {
        let Some(f) = self.pr.file.clone() else { self.pick(Pick::SaveProject); return };
        match save_atomic(Path::new(&f), &serde_json::to_string_pretty(&self.pr).unwrap()) {
            Ok(()) => {
                self.file_sig = self.sig();
                self.set.recent.retain(|x| *x != f);
                self.set.recent.insert(0, f.clone());
                self.set.recent.truncate(8);
                self.save_settings();
                self.say(t!("Đã lưu {}", file_name(&f)));
            }
            Err(e) => self.alert(t!("Chưa lưu được"), e),
        }
    }
    pub fn open_project(&mut self, f: &str) {
        match std::fs::read_to_string(f).map_err(|e| e.to_string()).and_then(|t| serde_json::from_str::<Project>(&t).map_err(|_| t!("File này không phải dự án PewHauKy.").to_string())) {
            Ok(mut p) => {
                p.file = Some(f.into());
                p.active = p.active.min(p.clips.len().saturating_sub(1));
                self.pr = p;
                self.undo.clear();
                self.redo.clear();
                self.loaded = None;
                self.file_sig = self.sig();
                self.set.recent.retain(|x| x != f);
                self.set.recent.insert(0, f.into());
                self.set.recent.truncate(8);
                self.save_settings();
                self.sync_active();
            }
            Err(e) => self.alert(t!("Không mở được dự án"), e),
        }
    }
    pub fn new_project(&mut self) {
        self.pr = Project { export: self.pr.export.clone(), ..Default::default() };
        self.undo.clear();
        self.redo.clear();
        self.file_sig.clear();
        self.sync_active();
    }
    pub fn push_undo(&mut self) {
        self.undo.push((self.pr.clips.clone(), self.pr.active));
        if self.undo.len() > 200 { self.undo.remove(0); }
        self.redo.clear();
    }
    pub fn do_undo(&mut self, back: bool) {
        let (from, to) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
        if let Some((c, a)) = from.pop() {
            to.push((std::mem::take(&mut self.pr.clips), self.pr.active));
            self.pr.clips = c;
            self.pr.active = a.min(self.pr.clips.len().saturating_sub(1));
            self.sel_cut = None;
            self.sync_active();
            self.replan();
        }
    }

    // ------------------------------------------------------------ xem
    pub fn sync_active(&mut self) {
        let want = self.pr.clip().map(|c| c.path.clone());
        if self.loaded == want && want.is_some() { return; }
        self.loaded = want.clone();
        self.thumb_tex.clear();
        self.zoom = None;
        self.sel_cut = None;
        self.sel_chat = self.pr.clip().and_then(|c| if c.chats.is_empty() { None } else { Some(0) });
        self.tc_edit = None;
        self.off_edit = None;
        let (cur, info) = self.pr.clip().map(|c| (c.cursor, Some(c.info.clone()))).unwrap_or((0, None));
        self.cur = cur;
        (self.resume, self.settle, self.snap, self.view_at) = (false, None, None, cur);
        self.pic = None;
        self.player.load(want.clone(), info.as_ref().map(|i| i.ach > 0).unwrap_or(false), cur);
        self.thumbs.load(want.clone());
        self.peek.load(want.clone());
        self.peek_tex = None;
        self.wave.load(want.as_deref(), info.as_ref(), Some(data_dir().join("song-am")));
    }
    pub fn activate(&mut self, i: usize) { if i < self.pr.clips.len() && i != self.pr.active { self.stash(); self.pr.active = i; self.loaded = None; self.sync_active(); } }
    fn stash(&mut self) { let c = self.cur; if let Some(k) = self.pr.clip_mut() { k.cursor = c; } }
    pub fn fps(&self) -> f64 { self.pr.clip().map(|c| c.info.fps()).unwrap_or(30.0) }
    pub fn dur(&self) -> i64 { self.pr.clip().map(|c| c.dur()).unwrap_or(0) }
    pub fn fus(&self) -> f64 { 1e6 / self.fps() }
    pub fn seek(&mut self, t: i64, scrub: bool) {
        if self.pr.clip().is_none() { return; }
        let t = t.clamp(0, (self.dur() - (self.fus() * 0.5) as i64).max(0));
        self.cur = t;
        if !scrub { (self.resume, self.settle) = (false, None); }
        self.player.seek(t, scrub);
    }
    /// đang phát, tính cả lúc tạm dừng để kéo hoặc lăn chuột
    pub fn playing(&self) -> bool { self.resume || self.player.playing() }
    pub fn pause(&mut self) { (self.resume, self.settle) = (false, None); self.player.pause(); }
    fn start(&mut self) { let p = self.play_plan(self.cur); self.player.play(p, self.speed); }
    /// bấm vào một chỗ trên timeline: đang phát thì phát tiếp từ đó, đang dừng thì vẫn dừng
    pub fn go(&mut self, t: i64) { let on = self.playing(); self.seek(t, false); if on { self.start(); } }
    /// kéo hoặc lăn chuột: hình chạy theo tay, gọi land() khi xong
    pub fn glide(&mut self, t: i64) { self.resume = self.playing(); self.seek(t, true); }
    pub fn land(&mut self) { let t = self.cur; self.go(t); }
    /// lăn chuột: tiến hoặc lùi một khoảng, ngừng lăn thì tự land()
    pub fn roll(&mut self, by: f64) {
        let f = self.fus();
        let by = if by.abs() < f { f * by.signum() } else { by };
        self.glide(self.cur + by.round() as i64);
        self.settle = Some(Instant::now());
        self.ctx.request_repaint_after(std::time::Duration::from_millis(ROLL_MS));
    }
    pub fn step(&mut self, n: i64) {
        let t = match &self.pic {
            Some(p) if n == 1 && !self.player.busy() => p.us + p.dur,
            Some(p) if n == -1 && !self.player.busy() => p.us - 1500,
            _ => self.cur + (n as f64 * self.fus()).round() as i64,
        };
        self.seek(t, false);
    }
    pub fn play_plan(&self, from: i64) -> Vec<(i64, i64)> {
        let Some(c) = self.pr.clip() else { return vec![] };
        if !self.set.skip_cuts || c.cut_at(from).is_some() {
            // đang đứng trong vùng cắt: phát hết vùng đó để còn nghe, rồi theo các đoạn giữ
            if !self.set.skip_cuts { return vec![(from, c.dur())]; }
            let k = c.cuts[c.cut_at(from).unwrap()];
            let mut v = vec![(from, k.1)];
            v.extend(c.keeps().into_iter().filter(|x| x.0 >= k.1 - 1000));
            return v;
        }
        c.keeps().into_iter().filter(|k| k.1 > from + 1000).map(|k| (k.0.max(from), k.1)).collect()
    }
    pub fn toggle_play(&mut self) {
        if self.playing() { self.pause(); return; }
        if self.pr.clip().is_none() { return; }
        if self.cur >= self.dur() - 2 * self.fus() as i64 { self.seek(0, false); }
        self.start();
    }
    /// danh sách cắt đổi khi đang phát: phát tiếp theo danh sách mới
    pub fn replan(&mut self) { if self.player.playing() { self.start(); } }

    // ------------------------------------------------------------ cắt
    pub fn mark(&mut self, start: bool) {
        // khung đầu tiên của file có thể không bắt đầu đúng ở 0
        let (cur, end) = (if self.cur < self.fus() as i64 { 0 } else { self.cur }, self.cur + self.fus() as i64 >= self.dur());
        let d = self.dur();
        let Some(c) = self.pr.clip_mut() else { return };
        if start {
            c.sel.0 = Some(cur);
            if c.sel.1.map(|b| b <= cur).unwrap_or(false) { c.sel.1 = None; }
        } else {
            c.sel.1 = Some(if end { d } else { cur });
            if c.sel.0.map(|a| a >= cur).unwrap_or(false) { c.sel.0 = None; }
        }
    }
    pub fn cut_selection(&mut self) {
        let Some((a, b)) = self.pr.clip().and_then(|c| c.selection()) else { self.say(t!("Hãy đánh dấu đầu (phím {}) và cuối (phím {}) đoạn cần cắt trước.", crate::keys::hint(self, Act::MarkIn), crate::keys::hint(self, Act::MarkOut))); return };
        self.push_undo();
        let c = self.pr.clip_mut().unwrap();
        c.add_cut(a, b);
        c.sel = (None, None);
        self.side = Side::Cuts;
        self.replan();
    }
    pub fn trim_unselected(&mut self) {
        let Some((a, b)) = self.pr.clip().and_then(|c| c.selection()) else { self.say(t!("Hãy đánh dấu đầu (phím {}) và cuối (phím {}) đoạn muốn giữ trước.", crate::keys::hint(self, Act::MarkIn), crate::keys::hint(self, Act::MarkOut))); return };
        self.push_undo();
        let c = self.pr.clip_mut().unwrap();
        c.trim_outside(a, b);
        c.sel = (None, None);
        self.replan();
    }
    pub fn remove_cut(&mut self, i: usize) {
        self.push_undo();
        if let Some(c) = self.pr.clip_mut() { if i < c.cuts.len() { let k = c.cuts.remove(i); c.sel = (Some(k.0), Some(k.1)); self.auto_sel = Some(k); } }
        self.sel_cut = None;
        self.replan();
    }
    pub fn invert(&mut self) { if self.pr.clip().is_some() { self.push_undo(); self.pr.clip_mut().unwrap().invert(); self.sel_cut = None; self.replan(); } }
    /// mép đoạn cắt kế trước / kế sau
    pub fn jump_edge(&mut self, fwd: bool) {
        let Some(c) = self.pr.clip() else { return };
        let mut v: Vec<i64> = c.cuts.iter().flat_map(|k| [k.0, k.1]).chain([c.marks().0, c.marks().1, 0, c.dur()]).collect();
        v.sort_unstable();
        let t = if fwd { v.into_iter().find(|t| *t > self.cur + 1500) } else { v.into_iter().rev().find(|t| *t < self.cur - 1500) };
        if let Some(t) = t { self.seek(t, false); }
    }

    // ------------------------------------------------------------ xuất
    pub fn canvas(&self) -> (i32, i32, i32, i32) {
        let c = self.pr.clips.iter().max_by_key(|c| c.out_dur());
        let Some(i) = c.map(|c| &c.info) else { return (1920, 1080, 30, 1) };
        let (mut w, mut h) = (i.w as f64, i.h as f64);
        if let Ok(k) = self.pr.export.size.parse::<f64>() { let s = k / w.min(h); w *= s; h *= s; }
        let (n, d) = crate::project::out_fps(i.fps_num, i.fps_den);
        (((w / 2.0).round() * 2.0) as i32, ((h / 2.0).round() * 2.0) as i32, n, d)
    }
    pub fn auto_kbps(&self) -> u32 {
        let (w, h, n, d) = self.canvas();
        let src: Vec<_> = self.pr.clips.iter().map(|c| (c.info.vcodec.clone(), c.info.vkbps, c.info.w, c.info.h)).collect();
        target_kbps(&self.pr.export.codec, w as u32, h as u32, n as f64 / d as f64, &src)
    }
    pub fn kbps(&self) -> u32 {
        let a = self.auto_kbps();
        match self.pr.export.rate_mode.as_str() { "small" => a * 7 / 10, "high" => a * 3 / 2, "custom" => self.pr.export.custom_kbps.clamp(300, 200_000), _ => a }
    }
    pub fn export_out_dur(&self) -> i64 { if self.pr.export.only_sel { self.pr.clip().map(|c| c.chosen().iter().map(|k| k.1 - k.0).sum()).unwrap_or(0) } else { self.pr.out_dur() } }
    /// Dung lượng file xuất ước tính (byte), có tính phần được giữ nguyên hình gốc.
    pub fn est_bytes(&self) -> f64 {
        let e = &self.pr.export;
        let (w, h, n, d) = self.canvas();
        let k = self.kbps() as f64;
        let mut b = 0.0;
        for (i, c) in self.pr.clips.iter().enumerate() {
            let keeps = if e.only_sel { if i != self.pr.active { continue; } c.chosen() } else { c.keeps() };
            let m = &c.info;
            let same = e.smart && m.turn == 0 && m.vcodec == e.codec && m.pix == "yuv420p" && m.cfr && (m.w as i32, m.h as i32) == (w, h) && (m.fps() - n as f64 / d as f64).abs() < 0.002;
            for (x, y) in keeps {
                let t = (y - x) as f64 / 1e6;
                let cov = if !same { t } else { c.chats.iter().filter(|q| q.on && q.opacity > 0.0).map(|q| (y.min(q.offset + q.info.dur) - x.max(q.offset)).max(0) as f64 / 1e6).fold(0.0, f64::max).min(t) };
                b += (cov * k + (t - cov) * m.vkbps as f64 + t * 384.0) * 125.0;
            }
        }
        b * 1.003
    }
    pub fn open_export(&mut self) {
        self.drives = drives();
        if self.pr.clips.is_empty() { self.say(t!("Hãy mở video trước.")); return; }
        self.pause();
        let c = &self.pr.clips[0];
        let ext = self.pr.export.container.clone();
        let dir = self.set.out_dir.clone().filter(|d| d.is_dir()).or_else(|| Path::new(&c.path).parent().map(|p| p.to_path_buf())).unwrap_or_default();
        let base = format!("{}_{}", stem(&c.path).trim_end_matches("_final"), if crate::lang::code() == "vi" { "cat" } else { "cut" });
        let mut p = dir.join(format!("{base}.{ext}"));
        let mut i = 2;
        while p.exists() || self.name_queued(&p) { p = dir.join(format!("{base}_{i}.{ext}")); i += 1; }
        self.out_path = p.to_string_lossy().into_owned();
        self.overwrite_ok = None;
        if self.pr.clip().and_then(|c| c.selection()).is_none() { self.pr.export.only_sel = false; }
        self.show_export = true;
        self.ask_sel = false;
    }
    /// các video có hai mốc đã đặt mà lần xuất này không dùng tới
    pub fn unused_marks(&self) -> Vec<usize> {
        if self.pr.export.only_sel { return vec![]; }
        self.pr.clips.iter().enumerate().filter(|(_, c)| c.marks_unused() && c.selection() != self.auto_sel).map(|x| x.0).collect()
    }
    /// chỉ xuất phần giữa hai mốc: một video thì tick giúp, ghép nhiều video thì cắt bỏ phần ngoài mốc của từng video
    pub fn use_marks(&mut self) {
        if self.pr.clips.len() == 1 { self.pr.export.only_sel = true; return; }
        let v = self.unused_marks();
        self.push_undo();
        for i in v { let c = &mut self.pr.clips[i]; if let Some((a, b)) = c.selection() { c.trim_outside(a, b); c.sel = (None, None); } }
    }
    pub fn encoder_name(&self) -> Option<String> {
        let h = self.hw.as_ref()?;
        let c = &self.pr.export;
        if c.encoder != "auto" && c.encoder.contains(if c.codec == "hevc" { "hevc" } else { "264" }) && h.encoders.contains(&c.encoder) { return Some(c.encoder.clone()); }
        choose(h, &c.codec)
    }
    pub fn job(&self) -> Result<Job, String> {
        let h = self.hw.as_ref().ok_or(t!("Đang dò card đồ họa, chờ một chút rồi bấm lại."))?;
        let name = self.encoder_name().ok_or(t!("Máy này không mã hóa được H.265 bằng card đồ họa. Hãy chọn H.264."))?;
        let (w, hh, n, d) = self.canvas();
        let mut clips = vec![];
        let e = &self.pr.export;
        for (i, c) in self.pr.clips.iter().enumerate() {
            let keeps = if e.only_sel { if i != self.pr.active { continue; } c.chosen() } else { c.keeps() };
            if keeps.is_empty() { continue; }
            if !Path::new(&c.path).is_file() { return Err(t!("Không thấy file {}", c.path)); }
            for x in c.chats.iter().filter(|x| x.on) { if !Path::new(&x.path).is_file() { return Err(t!("Không thấy file chat {}", x.path)); } }
            clips.push(JobClip { path: c.path.clone(), info: c.info.clone(), keeps, chats: c.chats.clone() });
        }
        if clips.is_empty() { return Err(t!("Không còn đoạn nào để xuất, mọi thứ đã bị cắt.").into()); }
        let k = self.kbps();
        let max = if e.rate_mode == "custom" || e.rate_mode == "youtube" || e.rate_mode == "high" { k * 3 / 2 } else { k * 2 };
        let m709 = hh.min(w) >= 720;
        Ok(Job {
            clips, out: self.out_path.clone(), container: e.container.clone(), smart: e.smart, audio_kbps: 384, fallback: h.encoders.clone(),
            enc: EncCfg { name, w, h: hh, fps: (n, d), kbps: k, max_kbps: max, quality: e.quality.clone(), ffmpeg: h.ffmpeg.clone(), m709 },
        })
    }
    pub fn autosave(&mut self, force: bool) {
        if !force && self.last_auto.elapsed().as_secs_f32() < 3.0 { return; }
        self.last_auto = Instant::now();
        self.stash();
        let s = serde_json::to_string(&self.pr).unwrap_or_default();
        if s != self.saved_sig { if save_atomic(&data_dir().join("phien-truoc.json"), &s).is_ok() { self.saved_sig = s; } }
    }

    pub fn events(&mut self) {
        while let Ok(e) = self.rx.try_recv() {
            match e {
                Ev::Found(v, m) => self.on_found(v, m),
                Ev::Chat { path, info } => {
                    self.loading = self.loading.saturating_sub(1);
                    match info { Ok(i) => { let off = chat_base(&stem(&path)).1; self.put_chat(path, i, off) } Err(e) => self.alert(t!("Không mở được file chat"), e) }
                }
                Ev::Hw(h) => self.hw = Some(h),
                Ev::OpenDlg(k, v) => self.picked(k, v),
                Ev::Progress(id, p) => self.on_progress(id, p),
                Ev::ExportEnd(id, e) => self.on_export_end(id, e),
            }
        }
    }
    fn keys(&mut self, ctx: &egui::Context) {
        if ctx.wants_keyboard_input() || self.modal() || self.tab != Tab::Edit { return; }
        for k in crate::keys::pressed(self, ctx) { self.act(k); }
        // phím cách và mũi tên không được rơi vào nút đang có tiêu điểm
        ctx.memory_mut(|m| if let Some(f) = m.focused() { m.surrender_focus(f) });
    }
    pub fn act(&mut self, k: Act) {
        let s = |x: f64| (x * 1e6) as i64;
        match k {
            Act::Play => self.toggle_play(),
            Act::Prev1 => self.step(-1),
            Act::Next1 => self.step(1),
            Act::Back1s => self.seek(self.cur - s(1.0), false),
            Act::Fwd1s => self.seek(self.cur + s(1.0), false),
            Act::Back5s => self.seek(self.cur - s(5.0), false),
            Act::Fwd5s => self.seek(self.cur + s(5.0), false),
            Act::Back1m => self.seek(self.cur - s(60.0), false),
            Act::Fwd1m => self.seek(self.cur + s(60.0), false),
            Act::EdgePrev => self.jump_edge(false),
            Act::EdgeNext => self.jump_edge(true),
            Act::Home => self.seek(0, false),
            Act::End => { let d = self.dur(); self.seek(d, false) }
            Act::MarkIn => self.mark(true),
            Act::MarkOut => self.mark(false),
            Act::GoIn => if let Some(t) = self.pr.clip().map(|c| c.marks().0) { self.seek(t, false) },
            Act::GoOut => if let Some(t) = self.pr.clip().map(|c| c.marks().1) { self.seek(t, false) },
            Act::Clear => { if let Some(c) = self.pr.clip_mut() { c.sel = (None, None); } self.sel_cut = None; }
            Act::Cut => self.cut_selection(),
            Act::Trim => self.trim_unselected(),
            Act::Invert => self.invert(),
            Act::Uncut => match self.pr.clip().and_then(|c| c.cut_at(self.cur)) { Some(i) => self.remove_cut(i), None => self.say(t!("Con trỏ không nằm trong đoạn cắt nào.")) },
            Act::ZoomIn => self.zoom_by(0.6),
            Act::ZoomOut => self.zoom_by(1.0 / 0.6),
            Act::ZoomFit => self.zoom = None,
            Act::WheelZoom | Act::WheelMove => {}
            Act::ThumbIn => self.set.step = self.set.step.saturating_sub(1),
            Act::ThumbOut => self.set.step = (self.set.step + 1).min(STEPS.len() - 1),
            Act::Slower | Act::Faster => {
                let v = SPEEDS.iter().position(|x| *x == self.speed).unwrap_or(1);
                let n = if k == Act::Faster { (v + 1).min(SPEEDS.len() - 1) } else { v.saturating_sub(1) };
                if n != v { self.speed = SPEEDS[n]; self.say(t!("Tốc độ {}×", SPEEDS[n]).dec()); self.replan(); }
            }
            Act::Mute => self.set.muted = !self.set.muted,
            Act::ToggleChat => {
                let any = self.pr.clip().map(|c| c.chats.iter().any(|x| x.on)).unwrap_or(false);
                if self.pr.clip().map(|c| c.chats.is_empty()).unwrap_or(true) { self.say(t!("Video này chưa có chat.")); return; }
                self.push_undo();
                for x in &mut self.pr.clip_mut().unwrap().chats { x.on = !any; }
                self.say(if any { t!("Đã ẩn chat, file xuất cũng sẽ không có chat.") } else { t!("Đã hiện chat.") });
            }
            Act::Undo => self.do_undo(true),
            Act::Redo => self.do_undo(false),
            Act::Open => self.ask_next(Next::Video),
            Act::AddChat => if self.pr.clip().is_some() { self.pick(Pick::Chat) },
            Act::Save => if self.pr.clip().is_some() { self.save_project() },
            Act::Export => self.open_export(),
            Act::Join => if self.pr.clip().is_some() { self.pick(Pick::Join) } else { self.ask_next(Next::Video) },
            Act::Queue => self.show_queue = true,
        }
    }
    /// phóng to / thu nhỏ timeline quanh con trỏ
    pub fn zoom_by(&mut self, k: f64) {
        let d = self.dur() as f64;
        if d <= 0.0 { return; }
        let (z0, z1) = self.zoom.unwrap_or((0.0, d));
        let w = ((z1 - z0) * k).clamp(5e6f64.min(d), d);
        // giữ con trỏ ở nguyên chỗ trên màn hình; con trỏ ngoài khung nhìn thì đưa vào giữa
        let c = self.cur as f64;
        let f = if c >= z0 && c <= z1 { (c - z0) / (z1 - z0) } else { 0.5 };
        let s = (c - f * w).clamp(0.0, d - w);
        self.zoom = if w >= d * 0.999 { None } else { Some((s, s + w)) };
    }
    pub fn modal(&self) -> bool { self.show_export || self.ask_sel || self.msg.is_some() || !self.found.is_empty() || self.show_settings || self.show_help || self.confirm_close || self.confirm_new.is_some() || self.show_queue || self.show_update || self.added.is_some() || self.tt.hoi.is_some() }
    /// file thả vào cửa sổ, hoặc mở app cùng file. Phụ đề thả vào đâu trong app cũng thành nguồn làm timeline.
    fn tha(&mut self, mut f: Vec<PathBuf>, add: Add) {
        if let Some(i) = f.iter().position(|p| crate::tt::la_phu_de(p)) {
            self.tt.nguon(f[i].to_string_lossy().into_owned());
            f.retain(|p| !crate::tt::la_phu_de(p));
            if !self.modal() { self.open_tt(); }
        }
        if let Some(p) = f.iter().find(|p| p.extension().map(|e| e.eq_ignore_ascii_case("pewhauky")).unwrap_or(false)) { let p = p.to_string_lossy().into_owned(); self.open_project(&p); } else if !f.is_empty() { self.import(f, add); }
    }
    pub fn open_tt(&mut self) { self.tab = Tab::Timeline; self.pause(); self.tt.reload(); }
}
/// Chat phải dài bằng video (cho lệch 1 giây vì làm tròn), nếu không trả về lời giải thích
pub fn mismatch(v: &MediaInfo, c: &MediaInfo) -> Option<String> {
    let d = c.dur - v.dur;
    if d.abs() <= 1_000_000 { return None; }
    Some(t!("Chat dài {}, video dài {}, {} {}.", hms(c.dur), hms(v.dur), if d > 0 { t!("thừa") } else { t!("thiếu") }, if d.abs() < 60_000_000 { t!("{} giây", format!("{:.1}", d.abs() as f64 / 1e6)).dec() } else { hms(d.abs()) }))
}
pub fn stem(p: &str) -> String { Path::new(p).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default() }
pub fn same_file(a: &Path, b: &Path) -> bool { let n = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.into()).to_string_lossy().to_lowercase(); n(a) == n(b) }

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, f: &mut eframe::Frame) {
        crate::taskbar::start(f);
        crate::taskbar::beat();
        // cỡ chữ và nút theo cài đặt; cửa sổ nhỏ thì bớt lại để không mất nút
        let px = ctx.input(|i| i.screen_rect().size()) * ctx.zoom_factor();
        let fit = (px.x / 1180.0).min(px.y / 700.0).max((px.x / 980.0).min(px.y / 640.0).min(1.0));
        let z = (self.set.scale as f32 / 100.0).min(fit).max(0.8);
        if px.x > 50.0 && (z - ctx.zoom_factor()).abs() > 0.004 { ctx.set_zoom_factor(z); }
        self.frame_no += 1;
        if self.set.follow_clock() { self.set_light(self.set.light, ctx); }
        if self.set.auto_theme { ctx.request_repaint_after(std::time::Duration::from_secs(20)); }
        self.events();
        let drop: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        if !drop.is_empty() { self.tha(drop, Add::Ask); }
        self.keys(ctx);
        let (pic, ended) = self.player.tick();
        if self.settle.map(|t| t.elapsed().as_millis() as u64 >= ROLL_MS).unwrap_or(false) { self.land(); }
        if (self.player.playing() && self.player.started()) || ended { if let Some(p) = &pic { self.cur = p.us; } }
        if self.player.playing() || ended { ctx.request_repaint(); }
        // dừng lại thì con trỏ là đúng thời điểm của khung đang hiện, nên cắt trúng khung đang thấy
        if let Some(p) = pic.as_ref().filter(|_| !self.player.playing() && !self.player.busy() && self.jog.is_none()) { if (p.us - self.cur).abs() <= p.dur { self.cur = p.us; } }
        if let (Some(k), Some(p)) = (self.snap, &pic) {
            if let Some(c) = self.pr.clip_mut() {
                let m = if k == 0 { &mut c.sel.0 } else { &mut c.sel.1 };
                match m { Some(t) => if *t > p.us && *t < p.us + p.dur { *t = p.us; self.snap = None; }, None => self.snap = None }
            }
        }
        if pic.is_some() { self.pic = pic; }
        self.wave.near(self.cur);
        self.wave.pause(self.player.playing());
        self.queue_tick();
        crate::tt::tick(self, ctx);
        self.chatviews.retain(|k, _| self.pr.clips.get(self.pr.active).map(|c| c.chats.iter().any(|x| x.path == *k)).unwrap_or(false));
        crate::view::draw(self, ctx);
        crate::dialogs::draw(self, ctx);
        self.show_progress(ctx);
        self.autosave(false);
        if self.toast.is_some() || !self.pr.clips.is_empty() { ctx.request_repaint_after(std::time::Duration::from_millis(1500)); }
        if ctx.input(|i| i.viewport().close_requested()) && !self.closing {
            if self.q.run.is_some() {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.confirm_close = true;
            }
        }
    }
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.tt.dong();
        self.queue_close();
        self.autosave(true);
        self.save_settings();
        crate::nhatky::end();
    }
}
