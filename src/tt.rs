//! Tab Timeline & tiêu đề, chuyển từ PewPew Tracker sang: đọc thư mục cài skill timeline-tieude-pewpew
//! và production\timeline-tieu-de trong secondbrain. Việc duy nhất app ghi là chép phụ đề vào vao\<mã>.srt.
use crate::theme::th;
use crate::app::*;
use crate::lang::Tip;
use crate::view::*;
use eframe::egui::{self, *};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

const MAX_TEXT: u64 = 200 * 1024;
#[derive(Default, Clone)]
pub struct Vid { pub id: String, pub title: String, pub work: bool, pub draft: bool, pub transcript: bool, pub srt: Option<String>, pub saved: Option<String>, pub mtime: u64 }
#[derive(Default)]
pub struct Status { pub err: Option<String>, pub vids: Vec<Vid>, pub claude: Option<PathBuf> }
#[derive(Default)]
pub struct Tt { pub link: String, pub auto: String, pub st: Option<Status>, pub at: Option<Instant>, pub view: Option<String>, pub text: Vec<(String, String)>, pub dir_edit: Option<String> }
impl Tt {
    pub fn reload(&mut self) { self.at = None; }
    /// video đang mở có mã YouTube trong tên file: điền sẵn, trừ khi bạn đã gõ link khác
    pub fn suggest(&mut self, id: &str) { if self.link.is_empty() || self.link == self.auto { self.auto = id.into(); self.link = id.into(); } }
}
fn valid_id(s: &str) -> bool { s.len() == 11 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') }
pub fn video_id(s: &str) -> Option<String> {
    let s = s.trim();
    if valid_id(s) { return Some(s.into()); }
    for k in ["v=", "youtu.be/", "/shorts/", "/live/", "/embed/"] {
        if let Some(i) = s.find(k) { let id: String = s[i + k.len()..].chars().take(11).collect(); if valid_id(&id) { return Some(id); } }
    }
    None
}
fn root(dir: &str) -> Result<PathBuf, String> {
    if dir.trim().is_empty() { return Err(t!("Chưa chọn thư mục cài skill timeline.").into()); }
    let p = PathBuf::from(dir.trim());
    if !p.join("scripts").join("lay-transcript.mjs").is_file() { return Err(t!("Thư mục này không phải thư mục cài skill timeline (không thấy scripts\\lay-transcript.mjs).").into()); }
    Ok(p)
}
fn read_json(p: &Path) -> Value { fs::read_to_string(p).ok().and_then(|t| serde_json::from_str(t.trim_start_matches('\u{feff}')).ok()).unwrap_or(Value::Null) }
fn read_text(p: &Path) -> Option<String> {
    let m = fs::metadata(p).ok()?;
    if !m.is_file() || m.len() > MAX_TEXT { return None; }
    fs::read_to_string(p).ok().map(|t| t.trim_start_matches('\u{feff}').trim().to_string()).filter(|t| !t.is_empty())
}
fn prod_dir(r: &Path) -> Option<PathBuf> { read_json(&r.join("cau-hinh.json"))["secondbrain"].as_str().map(|s| PathBuf::from(s).join("production").join("timeline-tieu-de")) }
pub fn find_claude() -> Option<PathBuf> {
    let names: &[&str] = if cfg!(windows) { &["claude.exe", "claude.cmd", "claude.bat"] } else { &["claude"] };
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    for v in ["USERPROFILE", "HOME"] { if let Some(h) = std::env::var_os(v) { dirs.push(PathBuf::from(&h).join(".local").join("bin")); } }
    if let Some(a) = std::env::var_os("APPDATA") { dirs.push(PathBuf::from(a).join("npm")); }
    dirs.iter().flat_map(|d| names.iter().map(move |n| d.join(n))).find(|f| f.is_file())
}
/// (ngày, mã) từ tên thư mục bản chốt
fn saved_name(n: &str) -> Option<(&str, &str)> {
    if n.len() != 22 || !n.is_ascii() { return None; }
    let (d, id) = (&n[..10], &n[11..]);
    if valid_id(id) && d.chars().all(|c| c.is_ascii_digit() || c == '-') { Some((d, id)) } else { None }
}
pub fn status(dir: &str) -> Status {
    let claude = find_claude();
    let r = match root(dir) { Ok(r) => r, Err(e) => return Status { err: Some(e), claude, ..Default::default() } };
    let mut m: BTreeMap<String, Vid> = BTreeMap::new();
    let list = |p: PathBuf| fs::read_dir(p).into_iter().flatten().flatten().map(|e| (e.file_name().to_string_lossy().into_owned(), e.path())).collect::<Vec<_>>();
    for (n, p) in list(r.join("lam")) {
        if !valid_id(&n) || !p.is_dir() { continue; }
        let v = m.entry(n.clone()).or_default();
        v.id = n;
        v.work = true;
        v.title = read_json(&p.join("info.json"))["tieuDe"].as_str().unwrap_or("").into();
        v.draft = p.join("ban-nhap.md").is_file();
        v.transcript = p.join("transcript.txt").is_file();
        v.mtime = fs::metadata(&p).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    }
    for (n, _) in list(r.join("vao")) {
        let l = n.to_ascii_lowercase();
        if (l.ends_with(".srt") || l.ends_with(".vtt")) && valid_id(&n[..n.len() - 4]) { let id = n[..n.len() - 4].to_string(); let v = m.entry(id.clone()).or_default(); v.id = id; v.srt = Some(n); }
    }
    if let Some(pd) = prod_dir(&r) {
        for (n, p) in list(pd) {
            if let (Some((d, id)), true) = (saved_name(&n), p.is_dir()) { let v = m.entry(id.into()).or_default(); v.id = id.into(); if v.saved.as_deref().map(|o| o < d).unwrap_or(true) { v.saved = Some(d.into()); } }
        }
    }
    let mut vids: Vec<Vid> = m.into_values().collect();
    vids.sort_by_key(|v| (std::cmp::Reverse(v.mtime), std::cmp::Reverse(v.saved.clone())));
    Status { err: None, vids, claude }
}
/// (nhãn, nội dung): bản đã lưu trước, rồi tới bản nháp
pub fn read(dir: &str, id: &str) -> Result<Vec<(String, String)>, String> {
    let r = root(dir)?;
    let id = video_id(id).ok_or(t!("Mã video không hợp lệ."))?;
    let mut o = vec![];
    let mut add = |t: String, x: Option<String>| if let Some(x) = x { o.push((t, x)); };
    if let Some(pd) = prod_dir(&r) {
        let best = fs::read_dir(&pd).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| saved_name(n).map(|x| x.1 == id).unwrap_or(false)).max();
        if let Some(n) = best {
            add(t!("Tiêu đề đã lưu ({})", &n[..10]), read_text(&pd.join(&n).join("tieu-de.txt")));
            add(t!("Timeline đã lưu ({})", &n[..10]), read_text(&pd.join(&n).join("timeline.txt")));
        }
    }
    let w = r.join("lam").join(&id);
    add(t!("Bản nháp").into(), read_text(&w.join("ban-nhap.md")));
    add(t!("Tiêu đề nháp").into(), read_text(&w.join("tieu-de.txt")));
    add(t!("Timeline nháp").into(), read_text(&w.join("timeline.txt")));
    Ok(o)
}
/// tên dự phòng chưa ai dùng, để không ghi đè bản cũ hơn
fn keep_old(p: &Path) -> Result<(), String> {
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    for i in 1..1000 {
        let to = p.with_file_name(if i == 1 { format!("{name}.cu") } else { format!("{name}.cu{i}") });
        if !to.exists() { return fs::rename(p, &to).map_err(|e| t!("Không đổi tên được file cũ: {}", e)); }
    }
    Err(t!("Quá nhiều bản cũ trong thư mục vao.").into())
}
pub fn srt(dir: &str, link: &str, src: &Path) -> Result<String, String> {
    let r = root(dir)?;
    let id = video_id(link).ok_or(t!("Nhập link hoặc mã video trước."))?;
    let ext = src.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    if ext != "srt" && ext != "vtt" { return Err(t!("Chỉ nhận file .srt hoặc .vtt.").into()); }
    let m = fs::metadata(src).map_err(|_| t!("Không đọc được file đã chọn."))?;
    if !m.is_file() || m.len() > 20 * 1024 * 1024 { return Err(t!("File phụ đề không hợp lệ hoặc quá lớn.").into()); }
    let vao = r.join("vao");
    fs::create_dir_all(&vao).map_err(|e| e.to_string())?;
    let dst = vao.join(format!("{id}.{ext}"));
    let other = vao.join(format!("{id}.{}", if ext == "srt" { "vtt" } else { "srt" }));
    let old = dst.is_file();
    // chép vào file tạm trước, để bản cũ vẫn còn nếu chép lỗi
    let tmp = vao.join(format!("{id}.{ext}.tam"));
    fs::copy(src, &tmp).map_err(|e| t!("Không chép được file: {}", e))?;
    if other.is_file() { keep_old(&other)?; }
    if old { keep_old(&dst)?; }
    fs::rename(&tmp, &dst).map_err(|e| t!("Không chép được file: {}", e))?;
    Ok(if old { t!("Đã thay file phụ đề, bản cũ được đổi tên thành .cu").into() } else { t!("Đã chép file phụ đề cho video này.").into() })
}
/// chỉ chữ không dấu để cửa sổ lệnh nào cũng hiểu đúng
pub fn prompt(id: &str) -> String { format!("Dung skill timeline-tieude-pewpew: lam timeline, noi dung chinh va tieu de cho video https://www.youtube.com/watch?v={id}") }
pub fn open(dir: &str, link: &str) -> Result<(), String> {
    let r = root(dir)?;
    let id = video_id(link).ok_or(t!("Link hoặc mã video không hợp lệ."))?;
    let c = find_claude().ok_or(t!("Chưa thấy Claude Code trên máy này."))?;
    launch(&r, &c, &prompt(&id), &id)
}
#[cfg(windows)]
fn launch(dir: &Path, claude: &Path, prompt: &str, id: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let cl = claude.to_string_lossy();
    if cl.contains('"') || prompt.contains('"') { return Err(t!("Đường dẫn không hợp lệ.").into()); }
    // cửa sổ lệnh mới trong thư mục cài; cmd /k giữ cửa sổ khi Claude Code thoát
    std::process::Command::new("cmd").current_dir(dir).creation_flags(0x0000_0010)
        .raw_arg(format!("/k \"title Claude Code {id} & chcp 65001 >nul & \"{cl}\" \"{prompt}\"\"")).spawn().map_err(|e| t!("Không mở được cửa sổ lệnh: {}", e))?;
    Ok(())
}
#[cfg(not(windows))]
fn launch(dir: &Path, claude: &Path, prompt: &str, id: &str) -> Result<(), String> { crate::util::log(&format!("tt launch dir={} claude={} id={id} prompt={prompt}", dir.display(), claude.display())); Ok(()) }

fn state(v: &Vid) -> (&'static str, Color32) {
    if v.saved.is_some() { (t!("Đã lưu"), th().keep) } else if v.draft { (t!("Có bản nháp"), th().acc) } else if v.work { (t!("Đang làm"), th().warn) } else { (t!("Có phụ đề"), th().dim) }
}
pub fn draw(a: &mut App, ctx: &egui::Context) {
    let stale = a.tt.at.map(|t| t.elapsed().as_secs() >= 8).unwrap_or(true);
    if stale {
        a.tt.st = Some(status(&a.set.tt_dir));
        a.tt.at = Some(Instant::now());
        if let Some(id) = &a.tt.view { a.tt.text = read(&a.set.tt_dir, id).unwrap_or_default(); }
    }
    ctx.request_repaint_after(std::time::Duration::from_secs(8));
    CentralPanel::default().frame(egui::Frame::new().fill(th().bg).inner_margin(Margin::symmetric(16, 12))).show(ctx, |ui| {
        let block = |ui: &mut Ui, f: &mut dyn FnMut(&mut Ui)| { egui::Frame::new().fill(th().card).corner_radius(12).stroke(Stroke::new(1.0_f32, th().line)).inner_margin(Margin::symmetric(14, 12)).show(ui, |ui| { ui.set_min_width(ui.available_width()); f(ui) }); ui.add_space(8.0); };
        let (err, claude) = a.tt.st.as_ref().map(|s| (s.err.clone(), s.claude.is_some())).unwrap_or((None, false));
        if let Some(e) = err {
            block(ui, &mut |ui| {
                ui.label(bold(t!("Nối với skill timeline")));
                ui.label(t!("Chọn thư mục đã cài skill timeline-tieude-pewpew, ví dụ C:\\Timeline."));
                ui.horizontal(|ui| {
                    let mut s = a.tt.dir_edit.clone().unwrap_or_else(|| a.set.tt_dir.clone());
                    if ui.add(TextEdit::singleline(&mut s).margin(vec2(8.0, 5.0)).desired_width(420.0).hint_text("C:\\Timeline")).changed() { a.tt.dir_edit = Some(s.clone()); }
                    if ui.button(t!("Chọn…")).tip(t!("Mở hộp thoại để chọn chỗ")).clicked() { a.pick(Pick::TtDir); }
                    if ui.button(t!("Lưu")).tip(t!("Lưu thư mục này")).clicked() { a.set.tt_dir = s; a.tt.dir_edit = None; a.save_settings(); a.tt.reload(); }
                });
                if !a.set.tt_dir.is_empty() { ui.colored_label(th().bad, &e); }
            });
            return;
        }
        let vids = a.tt.st.as_ref().map(|s| s.vids.clone()).unwrap_or_default();
        block(ui, &mut |ui| {
            let id = video_id(&a.tt.link);
            ui.horizontal(|ui| {
                ui.label(bold("Video"));
                let w = (ui.available_width() - 270.0).max(160.0);
                ui.add(TextEdit::singleline(&mut a.tt.link).margin(vec2(8.0, 5.0)).desired_width(w - 16.0).hint_text(t!("Dán link hoặc mã video YouTube")));
                if ui.add_enabled(id.is_some(), Button::new(t!("Chọn file .srt…"))).tip(t!("Dùng phụ đề có sẵn thay vì để Claude lấy từ YouTube")).clicked() { a.pick(Pick::Srt); }
                if ui.add_enabled(id.is_some() && claude, Button::new(bold(t!("Mở Claude Code")).color(Color32::WHITE)).fill(th().acc)).tip(t!("Mở cửa sổ Claude Code và gõ sẵn yêu cầu cho video này")).clicked() { go(a, None); }
            });
            let v = id.as_ref().and_then(|i| vids.iter().find(|v| v.id == *i));
            let t = if a.tt.link.trim().is_empty() { t!("Có file .srt thì chọn trước, không có thì Claude lấy phụ đề YouTube.").to_string() } else { match &id {
                None => t!("Không nhận ra mã video trong link.").into(),
                Some(i) => t!("Mã {}{}. {}", i, if *i == a.tt.auto { t!(" lấy từ tên video đang mở") } else { "" }, match v.and_then(|v| v.srt.as_ref()) { Some(s) => t!("Dùng file {}.", s), None => t!("Chưa có .srt, Claude sẽ lấy phụ đề YouTube.").into() }),
            } };
            ui.label(RichText::new(t).small().color(th().dim));
            if !claude { ui.colored_label(th().warn, t!("Chưa thấy Claude Code trên máy này, nên chưa mở được từ đây.")); }
        });
        let h = ui.available_height() - 24.0;
        ui.horizontal_top(|ui| {
            let w = ui.available_width();
            ui.allocate_ui_with_layout(vec2(w * 0.42, h), Layout::top_down(Align::Min), |ui| egui::Frame::new().fill(th().card).corner_radius(12).stroke(Stroke::new(1.0_f32, th().line)).inner_margin(Margin::symmetric(8, 10)).show(ui, |ui| {
                ui.set_min_size(vec2(w * 0.42 - 24.0, h - 22.0));
                ui.label(bold(t!("Đã làm và đang làm")));
                ScrollArea::vertical().id_salt("ds").auto_shrink([false, false]).show(ui, |ui| {
                    if vids.is_empty() { ui.label(RichText::new(t!("Chưa có video nào.")).color(th().dim)); }
                    for v in vids.iter().take(80) {
                        let on = a.tt.view.as_deref() == Some(&v.id);
                        let (r, e) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
                        if on || e.hovered() { ui.painter().rect_filled(r, 7.0, if on { th().soft } else { th().hover }); }
                        let (s, c) = state(v);
                        let g = ui.painter().layout_no_wrap(s.into(), FontId::proportional(11.5), c);
                        let gx = r.right() - g.size().x - 8.0;
                        let t = if v.title.is_empty() { v.id.clone() } else { v.title.clone() };
                        ui.painter().with_clip_rect(Rect::from_min_max(r.min, pos2(gx - 8.0, r.bottom()))).text(pos2(r.left() + 8.0, r.center().y), Align2::LEFT_CENTER, t, FontId::proportional(13.0), th().ink);
                        ui.painter().galley(pos2(gx, r.center().y - g.size().y / 2.0), g, c);
                        let e = e.tip(&v.id);
                        if e.clicked() { a.tt.view = Some(v.id.clone()); a.tt.link = v.id.clone(); a.tt.text = read(&a.set.tt_dir, &v.id).unwrap_or_default(); }
                    }
                });
            }));
            ui.allocate_ui_with_layout(vec2(ui.available_width(), h), Layout::top_down(Align::Min), |ui| egui::Frame::new().fill(th().card).corner_radius(12).stroke(Stroke::new(1.0_f32, th().line)).inner_margin(Margin::symmetric(12, 10)).show(ui, |ui| {
                ui.set_min_size(vec2(ui.available_width(), h - 22.0));
                let Some(id) = a.tt.view.clone() else { ui.label(RichText::new(t!("Chọn một video bên trái để xem tiêu đề và timeline.")).color(th().dim)); return };
                ui.horizontal(|ui| {
                    ui.label(bold(vids.iter().find(|v| v.id == id).map(|v| v.title.clone()).filter(|t| !t.is_empty()).unwrap_or(id.clone())));
                    if ui.add_enabled(claude, Button::new(t!("Mở Claude Code"))).tip(t!("Mở cửa sổ Claude Code và gõ sẵn yêu cầu cho video này")).clicked() { go(a, Some(&id)); }
                });
                ScrollArea::vertical().id_salt("nd").auto_shrink([false, false]).show(ui, |ui| {
                    if a.tt.text.is_empty() { ui.label(RichText::new(t!("Chưa có kết quả nào cho video này.")).color(th().dim)); }
                    let mut done = None;
                    for (t, x) in &a.tt.text {
                        ui.horizontal(|ui| { ui.label(bold(t.clone()).color(th().dim)); if ui.button(t!("Chép")).tip(t!("Chép nội dung để dán chỗ khác")).clicked() { ui.ctx().copy_text(x.clone()); done = Some(()); } });
                        egui::Frame::new().fill(th().btn).corner_radius(8).inner_margin(Margin::symmetric(10, 8)).show(ui, |ui| { ui.set_min_width(ui.available_width()); ui.add(Label::new(x).selectable(true).wrap()); });
                        ui.add_space(6.0);
                    }
                    if done.is_some() { a.say(t!("Đã chép.")); }
                });
            }));
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("Skill: {}", a.set.tt_dir)).small().color(th().dim));
            if ui.button(t!("Đổi thư mục")).tip(t!("Chọn thư mục skill khác")).clicked() { a.pick(Pick::TtDir); }
        });
    });
}
fn go(a: &mut App, id: Option<&str>) {
    let l = id.map(|s| s.to_string()).unwrap_or(a.tt.link.clone());
    match open(&a.set.tt_dir, &l) { Ok(()) => { a.say(t!("Đã mở Claude Code ở cửa sổ riêng, gõ sẵn yêu cầu cho video này.")); a.tt.view = video_id(&l); a.tt.reload(); } Err(e) => a.alert(t!("Chưa mở được Claude Code"), e) }
}
