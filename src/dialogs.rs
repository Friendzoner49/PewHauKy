//! Hộp thoại: thêm video kèm chat, xuất, cài đặt, phím tắt, thông báo.
use crate::theme::th;
use crate::lang::Dec;
use crate::app::*;
use crate::encoder::*;
use crate::project::*;
use crate::queue::St;
use crate::util::*;
use crate::lang::Tip;
use crate::view::*;
use eframe::egui::{self, *};

pub fn win(ctx: &egui::Context, title: &str, w: f32, f: impl FnOnce(&mut Ui)) {
    let m = Modal::new(Id::new(title)).frame(egui::Frame::new().fill(th().card).corner_radius(14).stroke(Stroke::new(1.0_f32, th().line2)).shadow(egui::Shadow { offset: [0, 10], blur: 30, spread: 0, color: Color32::from_black_alpha(if th().dark { 160 } else { 60 }) }).inner_margin(Margin::symmetric(20, 16))).backdrop_color(th().veil);
    m.show(ctx, |ui| { ui.set_width(w.min(ctx.screen_rect().width() - 60.0)); ui.label(bold(title).size(18.0)); ui.add_space(6.0); f(ui); });
}
pub fn main_btn(t: &str) -> Button<'static> { Button::new(bold(t).color(Color32::WHITE)).fill(th().acc).stroke(Stroke::NONE).min_size(vec2(112.0, 31.0)) }
pub fn btn(t: &str) -> Button<'static> { Button::new(t.to_string()).min_size(vec2(84.0, 31.0)) }
fn mbps(k: u32) -> String { format!("{:.1}", k as f64 / 1000.0).trim_end_matches(".0").dec() }

pub fn draw(a: &mut App, ctx: &egui::Context) {
    if !a.found.is_empty() { found(a, ctx); }
    if a.ask_sel { unused(a, ctx); } else if a.show_export { export(a, ctx); }
    if a.show_settings { settings(a, ctx); }
    if a.show_help { crate::keys::dialog(a, ctx); }
    if a.show_queue { queue(a, ctx); }
    if a.show_update { update(a, ctx); }
    if let Some((name, before)) = a.added.clone() {
        let mut act = 0;
        win(ctx, t!("Đã đưa vào hàng đợi"), 460.0, |ui| {
            ui.label(short(&name, 58));
            ui.label(if a.q.hold { t!("Hàng đợi đang tạm dừng. Mở hàng đợi rồi bấm Chạy tiếp.").to_string() } else if before == 0 { t!("Đang xuất ở nền. Bạn có thể mở video khác để cắt tiếp.").into() } else { t!("Sẽ xuất sau {} video đang chờ. Bạn có thể mở video khác để cắt tiếp.", before) });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.add(main_btn(t!("Mở video khác"))).tip(t!("Mở video khác thành dự án mới, video vừa xong vẫn xuất ở nền")).clicked() { act = 1; }
                if ui.add(btn(t!("Ở lại video này"))).tip(t!("Đóng bảng này và cắt tiếp video đang mở (Esc)")).clicked() || ui.input(|i| i.key_pressed(Key::Escape)) { act = 2; }
                if ui.add(btn(t!("Xem hàng đợi"))).tip(t!("Xem tiến độ và thứ tự các video chờ xuất")).clicked() { act = 3; }
            });
        });
        if act > 0 { a.added = None; }
        match act { 1 => a.ask_next(Next::Video), 3 => a.show_queue = true, _ => {} }
    }
    if let Some(n) = a.confirm_new.clone() {
        win(ctx, t!("Dự án chưa lưu"), 400.0, |ui| {
            ui.label(t!("Dự án đang mở có thay đổi chưa lưu."));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.add(main_btn(t!("Lưu trước"))).tip(t!("Lưu dự án đang mở rồi mới làm tiếp")).clicked() {
                    a.confirm_new = None;
                    let had = a.pr.file.is_some();
                    a.save_project();
                    if had && !a.dirty() { a.go_next(n.clone()); }
                }
                if ui.add(btn(t!("Không lưu"))).tip(t!("Bỏ các thay đổi chưa lưu và làm tiếp")).clicked() { a.confirm_new = None; a.go_next(n.clone()); }
                if ui.add(btn(t!("Huỷ"))).tip(t!("Quay lại, không thay đổi gì")).clicked() { a.confirm_new = None; }
            });
        });
    }
    crate::tt::dialog(a, ctx);
    if a.confirm_close {
        let wait = a.queue_live().saturating_sub(1);
        win(ctx, t!("Đang xuất video"), 430.0, |ui| {
            ui.label(t!("Đóng app thì video đang xuất phải làm lại từ đầu ở lần mở sau."));
            if wait > 0 { ui.label(t!("{} video đang chờ vẫn được giữ trong hàng đợi.", wait)); }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.add(main_btn(t!("Xuất tiếp"))).tip(t!("Quay lại, để app xuất nốt")).clicked() { a.confirm_close = false; }
                if ui.add(btn(t!("Thu nhỏ app"))).tip(t!("Ẩn app xuống thanh tác vụ, vẫn xuất ở nền")).clicked() { a.confirm_close = false; ctx.send_viewport_cmd(ViewportCommand::Minimized(true)); }
                if ui.add(btn(t!("Dừng và đóng"))).tip(t!("Dừng video đang xuất và đóng app")).clicked() { a.closing = true; ctx.send_viewport_cmd(ViewportCommand::Close); }
            });
        });
    }
    if let Some((t, s)) = a.msg.clone() {
        win(ctx, &t, 420.0, |ui| {
            ui.label(s);
            ui.add_space(8.0);
            if ui.horizontal(|ui| ui.add(main_btn(t!("Đóng")))).inner.tip(t!("Đóng bảng này (Esc)")).clicked() || ui.input(|i| i.key_pressed(Key::Enter) || i.key_pressed(Key::Escape)) { a.msg = None; }
        });
    }
}

fn found(a: &mut App, ctx: &egui::Context) {
    let n = a.found.len();
    let chats: usize = a.found.iter().map(|f| f.0.chats.len()).sum();
    let title = if n > 1 { t!("Thêm {} video", n) } else { t!("Thêm video").into() };
    let mut act = 0;
    win(ctx, &title, 600.0, |ui| {
        if a.add == Add::Ask || a.ask_add {
            a.ask_add = true;
            if a.add == Add::Ask { a.add = Add::Join; }
            ui.horizontal(|ui| { ui.selectable_value(&mut a.add, Add::Join, t!("Ghép vào dự án đang mở")).tip(t!("Nối thêm video vào sau video đang cắt")); ui.selectable_value(&mut a.add, Add::New, t!("Mở thành dự án mới")).tip(t!("Đóng dự án đang mở và cắt riêng video này")); });
            if a.add == Add::New && a.dirty() { ui.colored_label(th().warn, t!("Dự án đang mở chưa lưu, cách này sẽ bỏ các thay đổi đó.")); }
            ui.add_space(4.0);
        }
        if chats > 0 { ui.label(if chats == 1 { t!("Tìm thấy file chat cùng tên với video:").to_string() } else { t!("Tìm thấy {} file chat cùng tên với video:", chats) }); }
        ui.add_space(4.0);
        ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
            for (f, on, ticks) in a.found.iter_mut() {
                let Ok(info) = &f.info else { continue };
                egui::Frame::new().fill(if th().dark { th().bg } else { th().btn }).corner_radius(10).stroke(Stroke::new(1.0_f32, th().line)).inner_margin(Margin::symmetric(10, 7)).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    check(ui, true, on, bold(short(&file_name(&f.path), 62)));
                    ui.label(RichText::new(format!("{}, {}×{}", hms(info.dur), info.w, info.h)).small().color(th().dim));
                    if f.chats.is_empty() && chats > 0 { ui.label(RichText::new(t!("Không thấy chat cùng tên")).small().color(th().dim)); }
                    for ((p, ci, _, exact), t) in f.chats.iter().zip(ticks.iter_mut()) {
                        let bad = mismatch(info, ci);
                        ui.horizontal(|ui| {
                            ui.add_space(20.0);
                            check(ui, *on && bad.is_none(), t, short(&file_name(p), 56)).tip(p.as_str());
                        });
                        let (s, c) = match bad { Some(e) => (t!("Lỗi: không khớp thời lượng. {}", e), th().bad), None => (if *exact { t!("Khớp thời lượng video").to_string() } else { t!("Khớp thời lượng, cùng mã YouTube nhưng tên khác").into() }, th().dim) };
                        ui.horizontal(|ui| { ui.add_space(44.0); ui.label(RichText::new(s).small().color(c)); });
                    }
                });
            }
        });
        ui.add_space(8.0);
        let any = a.found.iter().any(|f| f.1 && f.2.iter().any(|t| *t));
        // chat dùng được: mỗi video lấy file khớp đầu tiên
        let good: Vec<Option<usize>> = a.found.iter().map(|f| match &f.0.info { Ok(i) if f.1 => f.0.chats.iter().position(|c| mismatch(i, &c.1).is_none()), _ => None }).collect();
        let can = good.iter().flatten().count();
        ui.horizontal(|ui| {
            if chats == 0 { if ui.add(main_btn(t!("Thêm"))).tip(t!("Thêm các video đã chọn (Enter)")).clicked() || ui.input(|i| i.key_pressed(Key::Enter)) { act = 2; } if ui.add(btn(t!("Huỷ"))).tip(t!("Quay lại, không thay đổi gì")).clicked() || ui.input(|i| i.key_pressed(Key::Escape)) { act = 3; } return; }
            let (yes, no) = if any { (btn(t!("Không thêm chat")), main_btn(t!("Thêm cùng chat"))) } else { (main_btn(t!("Không thêm chat")), btn(t!("Thêm cùng chat"))) };
            let enter = ui.input(|i| i.key_pressed(Key::Enter));
            if ui.add(yes).tip(t!("Chỉ thêm video, bỏ qua file chat")).clicked() || (enter && !any) { act = 2; }
            if ui.add_enabled(any || can > 0, no).tip(t!("Thêm video và đè file chat khớp thời lượng lên trên")).clicked() || (enter && any) {
                if !any { for (f, g) in a.found.iter_mut().zip(&good) { if let Some(g) = g { f.2[*g] = true; } } }
                act = 1;
            }
            if ui.add(btn(t!("Huỷ"))).tip(t!("Quay lại, không thay đổi gì")).clicked() || ui.input(|i| i.key_pressed(Key::Escape)) { act = 3; }
        });
    });
    if act > 0 { a.ask_add = false; }
    match act { 1 => a.accept_found(true), 2 => a.accept_found(false), 3 => a.found.clear(), _ => {} }
}

fn row(ui: &mut Ui, t: &str, f: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(vec2(104.0, 28.0), Layout::left_to_right(Align::Center), |ui| { ui.set_min_width(104.0); ui.label(RichText::new(t).color(th().dim)); });
        ui.horizontal_wrapped(f);
    });
}
fn export(a: &mut App, ctx: &egui::Context) {
    let (mut go, mut close) = (false, false);
    win(ctx, t!("Xuất video"), 640.0, |ui| {
        let (w, h, n, d) = a.canvas();
        let fps = n as f64 / d as f64;
        row(ui, t!("Lưu vào"), |ui| {
            let w = ui.available_width() - 96.0;
            if ui.add(TextEdit::singleline(&mut a.out_path).margin(vec2(8.0, 5.0)).desired_width(w - 16.0)).changed() { a.overwrite_ok = None; }
            if ui.button(t!("Chọn…")).tip(t!("Mở hộp thoại để chọn chỗ")).clicked() { a.pick(Pick::Out); }
        });
        let e = &mut a.pr.export;
        let old = e.container.clone();
        row(ui, t!("Định dạng"), |ui| {
            ui.selectable_value(&mut e.container, "mp4".into(), "MP4").tip(t!("YouTube khuyên dùng"));
            ui.selectable_value(&mut e.container, "mov".into(), "MOV").tip(t!("Dạng của QuickTime, hợp khi còn đưa vào phần mềm dựng khác"));
            ui.separator();
            ui.selectable_value(&mut e.codec, "h264".into(), "H.264").tip(t!("YouTube khuyên dùng, mở được ở mọi nơi"));
            ui.selectable_value(&mut e.codec, "hevc".into(), "H.265").tip(t!("Nhẹ hơn khoảng 30% ở cùng chất lượng, YouTube cũng nhận"));
        });
        if old != e.container { let p = std::path::Path::new(&a.out_path).with_extension(&e.container); a.out_path = p.to_string_lossy().into_owned(); a.overwrite_ok = None; }
        let e = &mut a.pr.export;
        row(ui, t!("Tốc độ"), |ui| {
            ui.selectable_value(&mut e.quality, "fast".into(), t!("Nhanh nhất")).tip(t!("Xuất nhanh nhất, hình kém hơn một chút ở cùng dung lượng"));
            ui.selectable_value(&mut e.quality, "balanced".into(), t!("Cân bằng")).tip(t!("Đẹp gần bằng mức đẹp nhất mà nhanh hơn nhiều"));
            ui.selectable_value(&mut e.quality, "best".into(), t!("Đẹp nhất")).tip(t!("Hình đẹp nhất, xuất lâu hơn"));
        });
        row(ui, t!("Bitrate"), |ui| {
            ui.selectable_value(&mut e.rate_mode, "youtube".into(), t!("Chuẩn YouTube")).tip(t!("Theo mức YouTube khuyến nghị, nâng lên nếu video gốc nét hơn"));
            ui.selectable_value(&mut e.rate_mode, "high".into(), t!("Cao hơn 50%")).tip(t!("Nét hơn khi có nhiều chuyển động, file nặng hơn"));
            ui.selectable_value(&mut e.rate_mode, "small".into(), t!("Nhẹ hơn 30%")).tip(t!("File nhẹ hơn, hợp với cảnh ít chuyển động"));
            if ui.selectable_value(&mut e.rate_mode, "custom".into(), t!("Tự đặt")).tip(t!("Tự nhập bitrate theo Mbps")).clicked() && e.custom_kbps == 0 { e.custom_kbps = 16000; }
            if e.rate_mode == "custom" { let mut m = e.custom_kbps as f64 / 1000.0; if ui.add(DragValue::new(&mut m).range(0.3..=200.0).speed(0.1).suffix(" Mbps")).changed() { e.custom_kbps = (m * 1000.0) as u32; } }
        });
        row(ui, t!("Cỡ hình"), |ui| {
            for (k, t) in [("source", t!("Theo video gốc")), ("1080", "1080p"), ("1440", "1440p (2K)"), ("2160", "2160p (4K)")] { ui.selectable_value(&mut e.size, k.into(), t).tip(if k == "source" { t!("Giữ nguyên cỡ hình của video gốc") } else { t!("Phóng hoặc thu hình về cỡ này") }); }
        });
        // vì sao ra số bitrate này
        let k = a.kbps();
        let src = a.pr.clips.iter().map(|c| c.info.vkbps).max().unwrap_or(0);
        let rec = youtube_kbps(w as u32, h as u32, fps);
        let auto = a.auto_kbps();
        let hdr = a.pr.clips.iter().any(|c| c.info.hdr);
        let only = a.pr.export.only_sel;
        let mixed = !only && a.pr.clips.iter().any(|c| c.info.h > c.info.w) && a.pr.clips.iter().any(|c| c.info.w > c.info.h);
        let e = &mut a.pr.export;
        let why = if e.codec == "hevc" { t!("H.265 cần khoảng 70% mức H.264 (mức H.264 của YouTube là {} Mbps)", mbps(rec)) } else if auto > rec { t!("nâng theo video gốc vì gốc dày hơn mức YouTube").into() } else { t!("đúng mức YouTube khuyến nghị cho cỡ và fps này").into() };
        egui::Frame::new().fill(th().soft).corner_radius(9).inner_margin(Margin::symmetric(10, 7)).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(t!("Video gốc {} Mbps, xuất ra {} Mbps, {}×{}, {} fps, tiếng AAC 384 kbps.", mbps(src), mbps(k), w, h, format!("{fps:.2}").trim_end_matches('0').trim_end_matches('.').dec()));
            if hdr { ui.label(RichText::new(t!("Video HDR được đổi sang màu SDR thường để hiện đúng ở mọi nơi.")).small().color(th().dim)); }
            if mixed { ui.label(RichText::new(t!("Có cả video dọc và video ngang: khung hình theo video dài nhất, video còn lại có viền đen.")).small().color(th().warn)); }
            if e.rate_mode == "youtube" { ui.label(RichText::new(t!("Mức này {}.", why)).small().color(th().dim)); }
        });
        ui.add_space(2.0);
        let chats = a.pr.clips.iter().any(|c| c.chats.iter().any(|x| x.on));
        let e = &mut a.pr.export;
        check(ui, true, &mut e.smart, t!("Giữ nguyên hình gốc ở đoạn không có chat (nhanh hơn, không giảm chất lượng)")).tip(t!("Chỉ mã hóa lại vài khung sát chỗ cắt. Áp dụng khi video gốc cùng định dạng, cỡ và fps với file xuất. Bỏ chọn nếu file xuất chạy lỗi ở app nào đó."));
        if chats && e.smart { ui.label(RichText::new(t!("Đoạn có chat thì luôn phải mã hóa lại.")).small().color(th().dim)); }
        if e.smart && a.pr.clips.iter().any(|c| c.info.turn != 0 || c.info.hdr) { ui.label(RichText::new(t!("Video có cờ xoay hoặc HDR thì luôn phải mã hóa lại.")).small().color(th().dim)); }
        let sel = a.pr.clip().and_then(|c| c.selection()).is_some();
        if sel { check(ui, true, &mut a.pr.export.only_sel, t!("Chỉ xuất đoạn đang đánh dấu")).tip(t!("Chỉ xuất phần nằm giữa hai điểm đánh dấu")); } else { a.pr.export.only_sel = false; }
        if sel && !a.unused_marks().is_empty() { ui.label(RichText::new(t!("Chưa tick ô này nên phần nằm ngoài hai mốc vẫn được xuất.")).small().color(th().warn)); }
        ui.add_space(4.0);
        let dur = a.export_out_dur();
        let size = a.est_bytes();
        let need = size * 1.08;
        ui.label(bold(t!("Video xuất dài {}, nặng khoảng {}", hms(dur), gb(size))));
        if a.drives.is_empty() {
            if let Some(f) = std::path::Path::new(&a.out_path).parent().and_then(free_space) { ui.label(t!("Ổ này còn trống {}", gb(f as f64))); }
        } else {
            let mut at = None;
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(t!("Chỗ trống:")).small().color(th().dim));
                for (d, l, f) in &a.drives {
                    let f = &(*f as f64 - a.reserved(d)).max(0.0);
                    let ok = *f > need;
                    let here = a.out_path.to_lowercase().starts_with(&d.to_lowercase());
                    let t = format!("{} {}{}", d.trim_end_matches('\\'), gb(*f), if ok { "" } else { t!(", không đủ") });
                    let t = if ok { RichText::new(t).color(if here { Color32::WHITE } else { th().good }) } else { RichText::new(t).color(if here { Color32::WHITE } else { th().bad }) };
                    let mut b = Button::new(t).small();
                    if here { b = b.fill(if ok { th().keep } else { th().cut }); }
                    if ui.add(b).tip(t!("{}Bấm để chọn thư mục trên ổ này", if l.is_empty() { String::new() } else { format!("{l}. ") })).clicked() { at = Some(std::path::PathBuf::from(d)); }
                }
            });
            if let Some(p) = at { a.pick_at = Some(p); a.pick(Pick::Out); }
            if a.queue_live() > 0 { ui.label(RichText::new(t!("Đã trừ phần các video đang chờ sẽ dùng.")).small().color(th().dim)); }
        }
        match (&a.hw, a.encoder_name()) {
            (None, _) => { ui.horizontal(|ui| { ui.add(Spinner::new().size(13.0)); ui.label(RichText::new(t!("Đang dò card đồ họa…")).color(th().dim)); }); }
            (Some(_), Some(n)) => {
                let cpu = n == "libx264";
                ui.label(RichText::new(t!("Mã hóa bằng: {}", pretty(&n))).color(if cpu { th().warn } else { th().good }));
                if cpu { ui.label(RichText::new(t!("Chưa dùng được card đồ họa. Cập nhật driver NVIDIA rồi bấm Dò lại trong Cài đặt.")).small().color(th().dim)); }
            }
            (Some(_), None) => { ui.colored_label(th().bad, t!("Máy này chưa mã hóa được H.265 bằng card đồ họa, hãy chọn H.264.")); }
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.add_enabled(a.hw.is_some() && dur > 0 && !a.out_path.trim().is_empty(), main_btn(if a.queue_live() > 0 { t!("Thêm vào hàng đợi") } else { t!("Bắt đầu xuất") })).tip(t!("Xuất ở nền, bạn vẫn cắt tiếp được video khác")).clicked() { go = true; }
            if ui.add(btn(t!("Đóng"))).tip(t!("Đóng bảng này (Esc)")).clicked() || ui.input(|i| i.key_pressed(Key::Escape)) { close = true; }
        });
    });
    // hai mốc đã đặt mà không dùng tới thì hỏi lại, tránh xuất nhầm cả buổi
    if go { if a.unused_marks().is_empty() { a.enqueue(); } else { a.ask_sel = true; } }
    if close { a.show_export = false; }
}
/// Hỏi lại khi hai mốc đã đặt mà chưa chọn chỉ xuất phần giữa hai mốc.
fn unused(a: &mut App, ctx: &egui::Context) {
    let v = a.unused_marks();
    if v.is_empty() { a.ask_sel = false; return; }
    let one = a.pr.clips.len() == 1;
    let mut act = 0;
    win(ctx, t!("Bạn chưa dùng hai mốc đã chọn"), 520.0, |ui| {
        ui.label(if one { t!("Bạn đã chọn một đoạn bằng hai mốc nhưng chưa tick \"Chỉ xuất đoạn đang đánh dấu\".") } else { t!("Các video này đã có hai mốc nhưng phần ngoài mốc vẫn được xuất:") });
        ui.add_space(4.0);
        egui::Frame::new().fill(th().soft).corner_radius(9).inner_margin(Margin::symmetric(10, 7)).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ScrollArea::vertical().max_height(180.0).show(ui, |ui| for i in &v {
                let c = &a.pr.clips[*i];
                let (s, e) = c.marks();
                if !one { ui.label(bold(short(&c.name(), 58))); }
                ui.label(t!("Giữa hai mốc: {} đến {}, dài {}", tc(s, c.info.fps()), tc(e, c.info.fps()), hms(c.chosen().iter().map(|k| k.1 - k.0).sum())));
            });
            if one { ui.label(t!("Nếu xuất hết thì file dài {}", hms(a.pr.out_dur()))); }
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let (y, n) = if one { (t!("Chỉ xuất đoạn đã chọn"), t!("Xuất cả video")) } else { (t!("Chỉ giữ phần giữa hai mốc"), t!("Xuất hết")) };
            if ui.add(main_btn(y)).tip(if one { t!("Tick giúp bạn rồi xuất phần giữa hai mốc (Enter)") } else { t!("Cắt bỏ phần ngoài hai mốc ở các video này rồi xuất, hoàn tác được (Enter)") }).clicked() || ui.input(|i| i.key_pressed(Key::Enter)) { act = 1; }
            if ui.add(btn(n)).tip(t!("Bỏ qua hai mốc và xuất tất cả phần chưa cắt")).clicked() { act = 2; }
            if ui.add(btn(t!("Quay lại"))).tip(t!("Về bảng xuất video, chưa xuất gì (Esc)")).clicked() || ui.input(|i| i.key_pressed(Key::Escape)) { act = 3; }
        });
    });
    if act > 0 { a.ask_sel = false; }
    match act { 1 => { a.use_marks(); a.enqueue(); } 2 => a.enqueue(), _ => {} }
}
fn queue(a: &mut App, ctx: &egui::Context) {
    let red = th().bad;
    let mut act: Option<(u8, u64)> = None;
    let mut close = false;
    win(ctx, t!("Hàng đợi xuất video"), 660.0, |ui| {
        let live = a.queue_live();
        if a.q.items.is_empty() { ui.label(t!("Chưa có video nào. Cắt xong một video thì bấm Xuất video để đưa vào đây.")); }
        if a.q.hold && live > 0 { ui.colored_label(th().warn, if a.q.run.is_some() { t!("Sẽ tạm dừng sau video đang xuất.").to_string() } else { t!("Đang tạm dừng, còn {} video chờ xuất.", live) }); }
        ui.add_space(4.0);
        // đang xuất ở trên cùng, đã xong ở cuối
        let mut order: Vec<usize> = (0..a.q.items.len()).collect();
        order.sort_by_key(|k| match a.q.items[*k].st { St::Run => 0, St::Fail => 1, St::Wait => 2, St::Stop => 3, St::Done => 4 });
        let waits: Vec<u64> = a.q.items.iter().filter(|i| i.st == St::Wait).map(|i| i.id).collect();
        ScrollArea::vertical().max_height(400.0).auto_shrink([false, true]).show(ui, |ui| for i in order.iter().map(|k| &a.q.items[*k]) {
            egui::Frame::new().fill(if th().dark { th().bg } else { th().btn }).corner_radius(10).stroke(Stroke::new(1.0_f32, th().line)).inner_margin(Margin::symmetric(10, 7)).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                let p = &i.prog;
                ui.label(bold(short(&file_name(&i.job.out), 70))).tip(&i.job.out);
                let small = |ui: &mut Ui, s: String, c: Color32| { ui.label(RichText::new(s).small().color(c)); };
                match i.st {
                    St::Run => {
                        ui.add(ProgressBar::new(p.p as f32).text(format!("{:.1}%", p.p * 100.0).dec()).fill(th().acc).corner_radius(6));
                        let mut s = if p.fps > 0.0 && p.eta >= 0.0 { t!("Còn khoảng {}, gấp {} lần thời lượng, đã ghi {}.", hms((p.eta * 1e6) as i64), format!("{:.1}", p.speed).dec(), gb(p.mb * 1e6)) } else { t!("Đang chuẩn bị…").into() };
                        if !p.encoder.is_empty() { s += &t!(" Mã hóa bằng {}, giải mã bằng {}.", pretty(&p.encoder), p.decode); }
                        small(ui, s, th().dim);
                    }
                    St::Wait => small(ui, t!("Chờ xuất. Dài {}, nặng khoảng {}.{}", hms(i.dur), gb(i.est), if i.soft { t!(" Sẽ chạy lại sau lỗi.") } else { "" }), th().dim),
                    St::Done => small(ui, t!("Đã xong. {} trong {}, nhanh gấp {} lần thời lượng. {}.", gb(p.mb * 1e6), hms((p.secs * 1e6) as i64), format!("{:.1}", p.speed).dec(), if p.encoder.is_empty() { t!("Chép nguyên hình gốc").into() } else { pretty(&p.encoder) }), th().good),
                    St::Fail => small(ui, t!("Lỗi: {}", i.err.as_deref().unwrap_or(t!("không rõ"))), red),
                    St::Stop => small(ui, t!("Bạn đã dừng, file dở đã được bỏ.").into(), th().dim),
                }
                ui.horizontal(|ui| {
                    let mut b = |ui: &mut Ui, on: bool, t: &str, k: u8, tip: &str| if ui.add_enabled(on, Button::new(t)).tip(tip).clicked() { act = Some((k, i.id)); };
                    match i.st {
                        St::Run => b(ui, true, t!("Dừng"), 1, t!("Dừng video này và bỏ file đang xuất dở")),
                        St::Wait => { b(ui, waits.first() != Some(&i.id), t!("Lên trước"), 2, t!("Xuất video này sớm hơn")); b(ui, waits.last() != Some(&i.id), t!("Xuống sau"), 3, t!("Xuất video này muộn hơn")); b(ui, true, t!("Lấy ra để sửa"), 4, t!("Lấy khỏi hàng đợi và mở lại để cắt tiếp")); b(ui, true, t!("Bỏ"), 5, t!("Gỡ khỏi hàng đợi, không xuất nữa")); }
                        St::Done => { b(ui, true, t!("Mở thư mục"), 6, t!("Mở thư mục chứa file đã xuất")); b(ui, true, t!("Xem video"), 7, t!("Mở file đã xuất bằng trình phát của máy")); b(ui, true, t!("Mở lại dự án"), 4, t!("Mở lại đúng chỗ cắt, chat lúc bấm xuất")); b(ui, true, t!("Xoá khỏi danh sách"), 5, t!("Chỉ xoá dòng này, file đã xuất vẫn còn")); }
                        St::Fail | St::Stop => { b(ui, true, t!("Xuất lại"), 8, t!("Xếp lại video này vào cuối hàng đợi")); if i.st == St::Fail { b(ui, true, t!("Lấy file log"), 9, t!("Mở thư mục có file log để gửi báo lỗi")); } b(ui, true, t!("Mở lại dự án"), 4, t!("Mở lại đúng chỗ cắt, chat lúc bấm xuất")); b(ui, true, t!("Xoá khỏi danh sách"), 5, t!("Chỉ xoá dòng này, file đã xuất vẫn còn")); }
                    }
                });
            });
            ui.add_space(2.0);
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if a.q.hold && live > 0 { if ui.add(main_btn(t!("Chạy tiếp"))).tip(t!("Xuất tiếp các video đang chờ")).clicked() { a.q.hold = false; } }
            else if a.q.run.is_some() && live > 1 { if ui.add(btn(t!("Tạm dừng sau video này"))).tip(t!("Xuất hết video hiện tại rồi dừng, không chạy video kế tiếp")).clicked() { a.q.hold = true; } }
            if a.q.items.iter().any(|i| i.st == St::Done) && ui.add(btn(t!("Xoá các video đã xong"))).tip(t!("Dọn danh sách, file đã xuất vẫn còn")).clicked() { act = Some((10, 0)); }
            if ui.add(btn(t!("Đóng"))).tip(t!("Đóng bảng này (Esc)")).clicked() || ui.input(|i| i.key_pressed(Key::Escape)) { close = true; }
        });
    });
    if close { a.show_queue = false; }
    let Some((k, id)) = act else { return };
    let out = a.q.items.iter().find(|i| i.id == id).map(|i| i.job.out.clone()).unwrap_or_default();
    match k {
        1 => a.stop_item(id), 2 => a.move_item(id, true), 3 => a.move_item(id, false), 5 => a.remove_item(id),
        4 => { a.show_queue = false; a.ask_next(Next::Reopen(id)) }
        6 => reveal(&out), 7 => open_file(&out), 8 => a.retry_item(id), 9 => reveal(&crate::nhatky::path().to_string_lossy()), 10 => a.clear_done(), _ => {}
    }
}
fn settings(a: &mut App, ctx: &egui::Context) {
    let mut close = false;
    win(ctx, t!("Cài đặt"), 560.0, |ui| {
        ui.label(bold(t!("Ngôn ngữ")));
        ui.horizontal(|ui| lang_items(a, ui));
        ui.add_space(8.0);
        ui.label(bold(t!("Giao diện")));
        ui.horizontal(|ui| {
            for (l, t) in [(false, t!("Nền tối")), (true, t!("Nền sáng"))] { if ui.selectable_label(a.set.light == l, t).tip(t!("Đổi màu nền của app")).clicked() { a.set_light(l, ctx); } }
        });
        if check(ui, true, &mut a.set.auto_theme, t!("Tự đổi: sáng từ 6:00, tối từ 18:00")).tip(t!("Theo giờ của máy. Bạn vẫn bấm đổi tay được, màu đó giữ tới mốc kế tiếp")).changed() { a.set.theme_slot = 0; a.save_settings(); }
        ui.horizontal(|ui| {
            ui.label(t!("Cỡ chữ và nút"));
            for s in [100, 115, 130, 145] { if ui.selectable_label(a.set.scale == s, format!("{s}%")).tip(t!("Phóng to hoặc thu nhỏ mọi chữ và nút")).clicked() { a.set.scale = s; a.save_settings(); } }
        });
        ui.add_space(8.0);
        ui.label(bold(t!("Cập nhật")));
        if check(ui, true, &mut a.set.check_update, t!("Tự xem có bản mới khi mở app")).tip(t!("App chỉ đọc danh sách bản phát hành trên GitHub và luôn hỏi trước khi tải")).changed() { a.save_settings(); }
        ui.add_space(8.0);
        ui.label(bold(t!("Card đồ họa")));
        match &a.hw {
            None => { ui.label(t!("Đang dò…")); }
            Some(h) => {
                ui.label(t!("Giải mã: {}", h.decode));
                for e in &h.encoders { ui.label(t!("Mã hóa được bằng: {}", pretty(e))); }
                if !h.notes.is_empty() { ui.collapsing(t!("Chi tiết các cách không dùng được"), |ui| for n in &h.notes { ui.label(RichText::new(n).small().color(th().dim)); }); }
            }
        }
        if ui.button(t!("Dò lại")).tip(t!("Thử lại các cách dùng card đồ họa")).clicked() { a.probe_hw(); }
        ui.add_space(8.0);
        ui.label(bold(t!("ffmpeg có sẵn trong máy")));
        ui.label(match a.hw.as_ref().and_then(|h| h.ffmpeg.clone()) { Some(f) => f, None => t!("Chưa thấy. App vẫn chạy bình thường vì đã có sẵn phần cần dùng.").into() });
        ui.label(RichText::new(t!("Chỉ dùng làm đường dự phòng khi app không gọi thẳng được NVENC.")).small().color(th().dim));
        if ui.button(t!("Chỉ chỗ khác…")).tip(t!("Chọn file ffmpeg.exe khác")).clicked() { a.pick(Pick::Ffmpeg); }
        ui.add_space(8.0);
        ui.label(RichText::new(format!("PewHauKy {}", env!("CARGO_PKG_VERSION"))).small().color(th().dim));
        if ui.horizontal(|ui| ui.add(main_btn(t!("Đóng")))).inner.tip(t!("Đóng bảng này (Esc)")).clicked() || ui.input(|i| i.key_pressed(Key::Escape)) { close = true; }
    });
    if close { a.show_settings = false; }
}

fn update(a: &mut App, ctx: &egui::Context) {
    use crate::update::{self, St as U};
    let mut close = false;
    let st = update::state();
    // bấm Cập nhật ngay: tải xong thì tự đóng rồi mở lại app
    let id = Id::new("cap-nhat-ngay");
    let go: bool = ctx.data(|d| d.get_temp(id)).unwrap_or(false);
    let busy = a.q.run.is_some();
    let mut restart = go && !busy && matches!(st, U::Ready(_));
    win(ctx, t!("Cập nhật PewHauKy"), 520.0, |ui| {
        ui.label(t!("Bạn đang dùng bản {}.", update::VERSION));
        match &st {
            U::Idle | U::Checking => { ui.horizontal(|ui| { ui.add(Spinner::new().size(14.0)); ui.label(RichText::new(t!("Đang xem trên GitHub…")).color(th().dim)); }); }
            U::Latest => { ui.colored_label(th().good, t!("Đây là bản mới nhất.")); }
            U::Error(e) => { ui.colored_label(th().bad, e); }
            U::Found(n) | U::Down(n, _) | U::Ready(n) => {
                ui.label(bold(t!("Bản mới: {}, nặng {}", n.ver, gb(n.size as f64))));
                if !n.notes.trim().is_empty() {
                    egui::Frame::new().fill(if th().dark { th().bg } else { th().btn }).corner_radius(10).stroke(Stroke::new(1.0_f32, th().line)).inner_margin(Margin::symmetric(12, 8)).show(ui, |ui| {
                        ScrollArea::vertical().max_height(220.0).auto_shrink([false, true]).show(ui, |ui| for l in n.notes.lines() {
                            let l = l.trim_end();
                            if let Some(h) = l.strip_prefix('#') { ui.label(bold(h.trim_start_matches('#').trim())); } else if let Some(p) = l.strip_prefix("- ").or(l.strip_prefix("* ")) { ui.label(format!("•  {}", p.replace("**", ""))); } else if !l.is_empty() { ui.label(l.replace("**", "")); }
                        });
                    });
                }
                if let U::Down(n, d) = &st { ui.add(ProgressBar::new(*d as f32 / n.size.max(1) as f32).fill(th().acc).corner_radius(6).text(t!("Đang tải {} / {}", gb(*d as f64), gb(n.size as f64)))); }
                if matches!(st, U::Ready(_)) && !restart { ui.colored_label(th().good, t!("Đã tải xong. App sẽ cập nhật khi bạn đóng.")); }
                if busy { ui.colored_label(th().warn, t!("Đang xuất video nên chưa mở lại app được. App sẽ cập nhật khi bạn đóng.")); }
                ui.label(RichText::new(t!("Chỗ cắt, cài đặt và hàng đợi được giữ nguyên.")).small().color(th().dim));
            }
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let c = ctx.clone();
            let start = |n: &update::New, now: bool| { ctx.data_mut(|d| d.insert_temp(id, now)); let c = c.clone(); update::download(n.clone(), move || c.request_repaint()); };
            match &st {
                U::Found(n) => {
                    if ui.add_enabled(!busy, main_btn(t!("Cập nhật ngay"))).tip(t!("Tải bản mới, đóng app rồi mở lại")).clicked() { start(n, true); }
                    if ui.add(btn(t!("Cập nhật khi đóng app"))).tip(t!("Tải sẵn ở nền, thay bản mới sau khi bạn đóng app")).clicked() { start(n, false); close = true; }
                }
                U::Ready(_) => { if ui.add_enabled(!busy, main_btn(t!("Mở lại app ngay"))).tip(t!("Đóng app, thay bản mới rồi mở lại")).clicked() { restart = true; } }
                U::Error(_) | U::Latest => { if ui.add(btn(t!("Xem lại"))).tip(t!("Kiểm tra lại trên GitHub")).clicked() { a.check_update(false); } }
                _ => {}
            }
            if ui.add(btn(t!("Trang GitHub"))).tip(t!("Mở trang tải app trong trình duyệt")).clicked() { ctx.open_url(OpenUrl::new_tab(update::page())); }
            if ui.add(btn(if matches!(st, U::Found(_)) { t!("Để sau") } else { t!("Đóng") })).tip(t!("Đóng bảng này (Esc)")).clicked() || ui.input(|i| i.key_pressed(Key::Escape)) { close = true; }
        });
    });
    if restart && !a.closing { update::restart_after(); a.closing = true; ctx.send_viewport_cmd(ViewportCommand::Close); }
    if close { a.show_update = false; }
}
