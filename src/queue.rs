//! Hàng đợi xuất: mỗi mục giữ bản chụp riêng của dự án và cài đặt lúc bấm xuất, nên sửa tiếp không ảnh hưởng.
//! Mỗi lúc chỉ xuất một video, vì một video đã dùng hết sức của card và CPU.
use crate::app::*;
use crate::encoder::*;
use crate::export::*;
use crate::nhatky::log;
use crate::project::*;
use crate::util::*;
use eframe::egui::{UserAttentionType, ViewportCommand};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub enum St { Wait, Run, Done, Fail, Stop }
#[derive(Serialize, Deserialize, Clone)]
pub struct Item {
    pub id: u64,
    pub st: St,
    pub job: Job,
    /// dự án lúc bấm xuất, để mở lại sửa
    pub project: Project,
    pub est: f64,
    pub dur: i64,
    /// người dùng đã đồng ý ghi đè file có sẵn
    pub overwrite: bool,
    /// lần chạy lại sau lỗi: giải mã bằng CPU cho chắc
    pub soft: bool,
    pub prog: Progress,
    pub err: Option<String>,
}
impl Item { pub fn live(&self) -> bool { matches!(self.st, St::Wait | St::Run) } }
/// giữ stdin của tiến trình xuất: app chính sập thì ống này đóng và tiến trình xuất tự dừng theo
pub struct Running { pub id: u64, pub child: Arc<Mutex<Option<Child>>>, _stdin: Option<ChildStdin> }
#[derive(Default)]
pub struct Queue {
    pub items: Vec<Item>,
    pub run: Option<Running>,
    /// đang tạm ngưng: không tự chạy mục kế tiếp
    pub hold: bool,
    pub lock: Option<std::fs::File>,
    next: u64,
    saved: String,
}
#[derive(Serialize, Deserialize, Default)]
struct Disk { next: u64, items: Vec<Item> }

fn part(out: &str) -> String { format!("{out}.dang-xuat") }
/// tên ổ đĩa của một đường dẫn, chữ thường: "d:"
pub fn volume(p: &str) -> String {
    let q = p.replace('/', "\\").to_lowercase();
    let q = q.strip_prefix("\\\\?\\").unwrap_or(&q);
    if q.as_bytes().get(1) == Some(&b':') { return q[..2].into(); }
    if let Some(n) = q.strip_prefix("\\\\") { return format!("\\\\{}", n.split('\\').take(2).collect::<Vec<_>>().join("\\")); }
    String::new()
}
/// lỗi do ổ đĩa, tên file hay thiếu file: chạy lại y như cũ cũng vô ích
fn hopeless(e: &str) -> bool {
    use crate::lang::is;
    ["No space", "Permission", "denied", "No such file"].iter().any(|k| e.contains(k))
        || is(e, "Không thấy file {}") || is(e, "Không thấy file chat {}") || is(e, "Không thấy thư mục {}") || is(e, "Ổ đĩa không đủ chỗ trống: cần khoảng {}, còn {}.") || is(e, "Ổ đĩa đầy giữa chừng, không ghi tiếp được.")
        || is(e, "Không đổi tên được file xuất: {}") || is(e, "File cũ đang được mở ở app khác, không thay được") || is(e, "Không còn đoạn nào để xuất") || is(e, "tạo file xuất")
}

/// phần chữ mô tả một việc xuất, ghi vào log
fn describe(i: &Item) -> String {
    let (j, e) = (&i.job, &i.job.enc);
    let mut s = format!("Output: {}\nSettings: {} {}×{} {}/{} fps, {} kbps (max {}), speed {}, smart copy {}, {}\nLength {}, estimated {}", j.out, e.name, e.w, e.h, e.fps.0, e.fps.1, e.kbps, e.max_kbps, e.quality, if j.smart { "on" } else { "off" }, j.container, hms(i.dur), gb(i.est));
    for (n, c) in j.clips.iter().enumerate() {
        let m = &c.info;
        s += &format!("\nVideo {}: {}\n  {} {}×{} {}/{} fps {} {} kbps, length {}, {}, audio {} {} Hz {} ch, even frames: {}", n + 1, c.path, m.vcodec, m.w, m.h, m.fps_num, m.fps_den, m.pix, m.vkbps, hms(m.dur), gb(m.size as f64), m.acodec, m.arate, m.ach, m.cfr);
        s += &format!("\n  Keep {} parts (seconds): {}{}", c.keeps.len(), c.keeps.iter().take(40).map(|k| format!("{:.3}-{:.3}", k.0 as f64 / 1e6, k.1 as f64 / 1e6)).collect::<Vec<_>>().join(", "), if c.keeps.len() > 40 { ", …" } else { "" });
        for h in &c.chats { s += &format!("\n  Chat: {}\n    {} {}×{} {}/{} fps {}, length {}, offset {:.3} s, x {:.4} y {:.4} width {:.4}, opacity {:.2}, {}", h.path, h.info.vcodec, h.info.w, h.info.h, h.info.fps_num, h.info.fps_den, h.info.pix, hms(h.info.dur), h.offset as f64 / 1e6, h.x, h.y, h.w, h.opacity, if h.on { "on" } else { "off" }); }
    }
    s
}

impl App {
    fn qfile() -> PathBuf { data_dir().join("hang-doi.json") }
    pub fn queue_load(&mut self) {
        // hai cửa sổ app cùng mở: chỉ cửa sổ đầu giữ hàng đợi trên ổ đĩa, tránh xuất trùng một video hai lần
        let f = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(data_dir().join("hang-doi.khoa"));
        self.q.lock = f.ok().filter(|f| f.try_lock().is_ok());
        if self.q.lock.is_none() { log("Another PewHauKy window is open, this one uses a temporary queue."); return; }
        crate::nhatky::mark();
        let Ok(t) = std::fs::read_to_string(Self::qfile()) else { return };
        let d: Disk = match serde_json::from_str(&t) { Ok(d) => d, Err(e) => { log(&format!("Cannot read the saved queue: {e}")); let _ = std::fs::rename(Self::qfile(), Self::qfile().with_extension("hong.json")); return; } };
        self.q.next = d.next;
        self.q.items = d.items;
        for i in &mut self.q.items { if i.st == St::Run { let _ = std::fs::remove_file(part(&i.job.out)); i.st = St::Wait; i.prog = Progress::default(); } }
        // dự án mở lại từ lần trước đã nằm trong hàng đợi thì không hỏi lưu nữa
        let s = self.sig();
        if self.q.items.iter().any(|i| Self::sig_of(&i.project) == s) { self.queued_sig = s; }
        let n = self.q.items.iter().filter(|i| i.live()).count();
        if n > 0 { self.q.hold = true; self.show_queue = true; log(&format!("{n} videos still waiting from last time.")); }
    }
    pub fn queue_save(&mut self) {
        if self.q.lock.is_none() { return; }
        // tiến độ đổi liên tục nên không tính vào, tránh ghi ổ đĩa mỗi nửa giây
        let items = self.q.items.iter().cloned().map(|mut i| { if i.live() { i.prog = Progress::default(); } i }).collect();
        let s = serde_json::to_string(&Disk { next: self.q.next, items }).unwrap_or_default();
        if s != self.q.saved { match save_atomic(&Self::qfile(), &s) { Ok(()) => self.q.saved = s, Err(e) => log(&e) } }
    }
    pub fn queue_live(&self) -> usize { self.q.items.iter().filter(|i| i.live()).count() }
    /// chỗ mà các video đang chờ còn cần trên cùng ổ đĩa
    pub fn reserved(&self, path: &str) -> f64 {
        let v = volume(path);
        self.q.items.iter().filter(|i| i.live() && volume(&i.job.out) == v).map(|i| i.est * 1.08 * (1.0 - i.prog.p.clamp(0.0, 1.0))).sum()
    }
    pub fn name_queued(&self, p: &Path) -> bool { self.q.items.iter().any(|i| i.live() && same_file(p, Path::new(&i.job.out))) }

    /// Kiểm tra rồi thêm việc đang cài trong bảng xuất vào hàng đợi.
    pub fn enqueue(&mut self) {
        let j = match self.job() { Ok(j) => j, Err(e) => { self.alert(t!("Chưa xuất được"), e); return; } };
        let out = PathBuf::from(&j.out);
        for c in &j.clips {
            if same_file(&out, Path::new(&c.path)) || c.chats.iter().any(|x| same_file(&out, Path::new(&x.path))) { self.alert(t!("Trùng tên file gốc"), t!("Tên file xuất đang trùng với file gốc. Hãy đổi tên khác để không ghi đè lên video gốc.")); return; }
        }
        if self.name_queued(&out) { self.alert(t!("Trùng tên trong hàng đợi"), t!("Một video đang chờ xuất cũng dùng tên file này. Hãy đổi tên khác.")); return; }
        if self.q.items.iter().any(|i| i.live() && i.job.clips.iter().any(|c| same_file(&out, Path::new(&c.path)) || c.chats.iter().any(|x| same_file(&out, Path::new(&x.path))))) { self.alert(t!("Trùng file gốc"), t!("File này đang là video gốc của một video chờ xuất. Hãy đổi tên khác.")); return; }
        let overwrite = self.overwrite_ok.as_deref() == Some(j.out.as_str());
        if out.exists() && !overwrite { self.alert(t!("File đã có sẵn"), t!("Đã có file trùng tên ở chỗ này. Bấm Chọn… để xác nhận ghi đè, hoặc đổi tên khác.")); return; }
        let est = self.est_bytes();
        let Some(d) = out.parent().filter(|d| d.is_dir()).map(|d| d.to_path_buf()) else { self.alert(t!("Không thấy thư mục"), out.parent().map(|d| d.display().to_string()).unwrap_or_default()); return; };
        if let Some(f) = free_space(&d) {
            let (f, r, need) = (f as f64, self.reserved(&j.out), est * 1.08);
            if f < r + need {
                let s = if r > 0.0 { t!("Ổ này còn trống {}. Các video trong hàng đợi còn cần khoảng {}, video này cần thêm {}.", gb(f), gb(r), gb(need)) } else { t!("Video cần khoảng {}, ổ này còn trống {}.", gb(need), gb(f)) };
                self.alert(t!("Ổ đĩa không đủ chỗ"), s);
                return;
            }
        }
        self.set.out_dir = Some(d);
        self.save_settings();
        self.pr.last_out = Some(self.out_path.clone());
        self.autosave(true);
        self.q.next += 1;
        let it = Item { id: self.q.next, st: St::Wait, project: self.pr.clone(), est, dur: self.export_out_dur(), overwrite, soft: false, prog: Default::default(), err: None, job: j };
        log(&format!("Added to queue #{}\n{}", it.id, describe(&it)));
        if self.queue_live() == 0 { self.q.hold = false; }
        self.added = Some((file_name(&it.job.out), self.queue_live()));
        self.q.items.push(it);
        self.queued_sig = self.sig();
        self.player.pause();
        self.show_export = false;
        self.queue_save();
    }
    /// Gọi mỗi khung vẽ: đang rảnh thì chạy mục chờ đầu tiên.
    pub fn queue_tick(&mut self) {
        while self.q.run.is_none() && !self.q.hold && !self.closing {
            let Some(k) = self.q.items.iter().position(|i| i.st == St::Wait) else { return };
            if let Err(e) = self.launch(k) { self.finish_item(k, Some(e)); }
        }
    }
    fn launch(&mut self, k: usize) -> Result<(), String> {
        let id = self.q.items[k].id;
        let (o, over) = (PathBuf::from(&self.q.items[k].job.out), self.q.items[k].overwrite);
        // trong lúc chờ có file khác lấy mất tên: đổi tên, không ghi đè khi chưa được đồng ý
        if o.exists() && !over {
            let ext = o.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
            let base = stem(&o.to_string_lossy());
            let n = (2..).map(|n| o.with_file_name(format!("{base}_{n}.{ext}"))).find(|p| !p.exists() && !self.name_queued(p)).unwrap();
            log(&format!("#{id}: {} already exists, using {}", o.display(), n.display()));
            self.q.items[k].job.out = n.to_string_lossy().into_owned();
        }
        let need = self.q.items[k].est * 1.08;
        let i = &mut self.q.items[k];
        for c in &i.job.clips {
            if !Path::new(&c.path).is_file() { return Err(t!("Không thấy file {}", c.path)); }
            for x in c.chats.iter().filter(|x| x.on) { if !Path::new(&x.path).is_file() { return Err(t!("Không thấy file chat {}", x.path)); } }
        }
        let d = Path::new(&i.job.out).parent().map(|p| p.to_path_buf()).unwrap_or_default();
        if !d.is_dir() { return Err(t!("Không thấy thư mục {}", d.display())); }
        if let Some(f) = free_space(&d) { if (f as f64) < need { return Err(t!("Ổ đĩa không đủ chỗ trống: cần khoảng {}, còn {}.", gb(need), gb(f as f64))); } }
        let jp = data_dir().join("viec-xuat.json");
        save_atomic(&jp, &serde_json::to_string(&i.job).unwrap())?;
        let mut cmd = Command::new(std::env::current_exe().map_err(|e| e.to_string())?);
        cmd.arg("--export").arg(&jp).arg("--theo-app").arg(id.to_string()).stdout(Stdio::piped()).stderr(Stdio::null()).stdin(Stdio::piped());
        cmd.env("PEW_LANG", crate::lang::code());
        if i.soft { cmd.env("PEW_NO_HW", "1"); }
        let mut child = background(&mut cmd).spawn().map_err(|e| t!("Không chạy được phần xuất: {}", e))?;
        let (so, si) = (child.stdout.take().unwrap(), child.stdin.take());
        let child = Arc::new(Mutex::new(Some(child)));
        let (tx, ctx, ch) = (self.tx.clone(), self.ctx.clone(), child.clone());
        std::thread::spawn(move || {
            use std::io::BufRead;
            let mut last: Option<Progress> = None;
            for l in std::io::BufReader::new(so).lines().map_while(Result::ok) {
                if let Ok(p) = serde_json::from_str::<Progress>(&l) { last = Some(p.clone()); if p.err.is_none() && !p.done { crate::taskbar::set(crate::taskbar::State::Run, p.p); } let _ = tx.send(Ev::Progress(id, p)); ctx.request_repaint(); }
            }
            let code = ch.lock().unwrap().take().and_then(|mut c| c.wait().ok()).and_then(|s| s.code());
            let e = match last { Some(p) if p.done => None, Some(Progress { err: Some(e), .. }) => Some(e), _ => Some(t!("Phần xuất dừng đột ngột (mã thoát {}).", code.map(|c| format!("0x{:08X}", c as u32)).unwrap_or(t!("không rõ").into()))) };
            let _ = tx.send(Ev::ExportEnd(id, e));
            ctx.request_repaint();
        });
        log(&format!("Export started #{id}: {}{}", i.job.out, if i.soft { " (retry, CPU decoding)" } else { "" }));
        i.st = St::Run;
        i.err = None;
        i.prog = Progress { eta: -1.0, ..Default::default() };
        self.q.run = Some(Running { id, child, _stdin: si });
        self.queue_save();
        Ok(())
    }
    pub fn on_progress(&mut self, id: u64, p: Progress) { if let Some(i) = self.q.items.iter_mut().find(|i| i.id == id && i.st == St::Run) { if p.err.is_none() { i.prog = p; } } }
    pub fn on_export_end(&mut self, id: u64, e: Option<String>) {
        if self.q.run.as_ref().map(|r| r.id) == Some(id) { self.q.run = None; }
        let Some(k) = self.q.items.iter().position(|i| i.id == id) else { return };
        if self.q.items[k].st != St::Run { let _ = std::fs::remove_file(part(&self.q.items[k].job.out)); return; }
        self.finish_item(k, e);
    }
    fn finish_item(&mut self, k: usize, e: Option<String>) {
        let i = &mut self.q.items[k];
        let p = &i.prog;
        let name = file_name(&i.job.out);
        let how = format!("encoder {}, decoder {}, {:.1}% done, {:.0} fps, ran {}, {}, copied {:.0}%\n{}", if p.encoder.is_empty() { "not opened" } else { &p.encoder }, if p.decode.is_empty() { "not opened" } else { &p.decode }, p.p * 100.0, p.fps, hms((p.secs * 1e6) as i64), gb(p.mb * 1e6), p.copied * 100.0, p.note);
        match e {
            None => {
                log(&format!("EXPORT DONE #{}: {}\n{how}", i.id, i.job.out));
                i.st = St::Done;
                self.tt.video = Some(i.job.out.clone());
            }
            Some(e) => {
                let _ = std::fs::remove_file(part(&i.job.out));
                log(&format!("EXPORT FAILED #{}: {e}\nFile: {}\n{how}\n{}", i.id, i.job.out, serde_json::to_string(&i.job).unwrap_or_default()));
                if !i.soft && !hopeless(&e) && p.decode != "CPU" {
                    log(&format!("#{}: retrying once with CPU decoding.", i.id));
                    i.soft = true;
                    i.st = St::Wait;
                    i.prog = Progress::default();
                    self.queue_save();
                    return;
                }
                i.st = St::Fail;
                i.err = Some(e);
                self.fail_new = true;
            }
        }
        let bad = self.q.items[k].st == St::Fail;
        let left = self.queue_live();
        self.say(match (bad, left) { (true, 0) => t!("{} xuất bị lỗi, đã ghi vào file log.", name), (true, n) => t!("{} xuất bị lỗi, đã ghi vào file log. Còn {} video đang xuất tiếp.", name, n), (false, 0) => t!("Đã xuất xong {}.", name), (false, n) => t!("Đã xuất xong {}, còn {} video.", name, n) });
        if bad || left == 0 { self.ctx.send_viewport_cmd(ViewportCommand::RequestUserAttention(UserAttentionType::Informational)); }
        self.queue_save();
    }
    fn kill(&mut self) { if let Some(r) = &self.q.run { if let Some(c) = r.child.lock().unwrap().as_mut() { let _ = c.kill(); } } }
    /// dừng video đang xuất; mục kế tiếp chạy khi tiến trình cũ đã tắt hẳn
    pub fn stop_item(&mut self, id: u64) {
        if let Some(i) = self.q.items.iter_mut().find(|i| i.id == id && i.st == St::Run) { i.st = St::Stop; log(&format!("Stopped by the user #{id}")); self.kill(); self.queue_save(); }
    }
    pub fn retry_item(&mut self, id: u64) {
        let Some(k) = self.q.items.iter().position(|i| i.id == id && !i.live()) else { return };
        let mut i = self.q.items.remove(k);
        if self.name_queued(Path::new(&i.job.out)) { self.alert(t!("Trùng tên trong hàng đợi"), t!("Một video khác đang chờ cũng dùng tên file này.")); self.q.items.insert(k, i); return; }
        i.st = St::Wait;
        i.soft = false;
        i.err = None;
        i.prog = Progress::default();
        // dò lại card giữa chừng thì dùng kết quả mới
        if let Some(h) = &self.hw { i.job.fallback = h.encoders.clone(); i.job.enc.ffmpeg = h.ffmpeg.clone(); if let Some(n) = choose(h, if i.job.enc.name.contains("hevc") { "hevc" } else { "h264" }) { i.job.enc.name = n; } }
        self.q.items.push(i);
        self.queue_save();
    }
    pub fn move_item(&mut self, id: u64, up: bool) {
        let w: Vec<usize> = (0..self.q.items.len()).filter(|k| self.q.items[*k].st == St::Wait).collect();
        let Some(n) = w.iter().position(|k| self.q.items[*k].id == id) else { return };
        let m = if up { n.checked_sub(1) } else { Some(n + 1).filter(|m| *m < w.len()) };
        if let Some(m) = m { self.q.items.swap(w[n], w[m]); self.queue_save(); }
    }
    pub fn remove_item(&mut self, id: u64) { self.q.items.retain(|i| i.id != id || i.st == St::Run); self.queue_save(); }
    pub fn clear_done(&mut self) { self.q.items.retain(|i| i.st != St::Done); self.queue_save(); }
    /// Mở lại dự án của một mục. Mục đang chờ thì lấy ra khỏi hàng đợi, để không xuất nhầm bản chưa sửa.
    pub fn reopen(&mut self, id: u64) {
        let Some(i) = self.q.items.iter().find(|i| i.id == id).cloned() else { return };
        if i.st == St::Wait { self.remove_item(id); }
        self.set_project(i.project);
        self.show_queue = false;
        self.say(if i.st == St::Wait { t!("Đã lấy ra khỏi hàng đợi để sửa. Sửa xong thì bấm Xuất video lại.") } else { t!("Đã mở lại dự án này.") });
    }
    /// lúc đóng app: dừng hẳn, giữ mục đang làm dở ở hàng đợi cho lần mở sau
    pub fn queue_close(&mut self) {
        if let Some(r) = self.q.run.take() {
            let c = r.child.lock().unwrap().take();
            if let Some(mut c) = c { let _ = c.kill(); let _ = c.wait(); }
            if let Some(i) = self.q.items.iter_mut().find(|i| i.id == r.id && i.st == St::Run) { let _ = std::fs::remove_file(part(&i.job.out)); i.st = St::Wait; i.prog = Progress::default(); log(&format!("App closed while exporting #{}, kept in the queue.", i.id)); }
        }
        self.queue_save();
    }
}
/// chạy nền, nhường CPU cho cửa sổ đang cắt
fn background(c: &mut Command) -> &mut Command {
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000 | 0x0000_4000); }
    c
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn o_dia() {
        assert_eq!(volume("D:\\Video\\a.mp4"), "d:");
        assert_eq!(volume("d:/x.mp4"), volume("D:\\y\\z.mp4"));
        assert_eq!(volume("\\\\may\\chung\\a.mp4"), "\\\\may\\chung");
        assert_ne!(volume("C:\\a"), volume("D:\\a"));
    }
}
