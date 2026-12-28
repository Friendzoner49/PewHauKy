//! Phím tắt: mỗi thao tác có phím mặc định, người dùng đổi được từng phím trong Cài đặt phím tắt.
use crate::theme::th;
use crate::lang::{tr, Tip};
use crate::app::*;
use crate::view::*;
use eframe::egui::{self, *};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act { Play, Prev1, Next1, Back1s, Fwd1s, Back5s, Fwd5s, Back1m, Fwd1m, EdgePrev, EdgeNext, Home, End, MarkIn, MarkOut, GoIn, GoOut, Clear, Cut, Trim, Invert, Uncut, ZoomIn, ZoomOut, ZoomFit, WheelZoom, WheelMove, ThumbIn, ThumbOut, Slower, Faster, Mute, ToggleChat, Undo, Redo, Open, Join, AddChat, Save, Export, Queue }
pub const GROUPS: [(&str, &[(Act, &str, &str, &str)]); 5] = [
    ("Cắt", &[
        (Act::MarkIn, "dau", "Đánh dấu điểm đầu", "I"), (Act::MarkOut, "cuoi", "Đánh dấu điểm cuối", "O"), (Act::Cut, "cat", "Cắt bỏ đoạn chọn", "X"), (Act::Trim, "giu", "Chỉ giữ đoạn chọn", "T"),
        (Act::Clear, "bo-dau", "Bỏ đánh dấu", "Escape"), (Act::Uncut, "bo-cat", "Bỏ vết cắt tại con trỏ", "Shift+X"), (Act::Invert, "dao", "Đảo vùng cắt và vùng giữ", ""),
        (Act::GoIn, "toi-dau", "Tới điểm đầu", "Shift+I"), (Act::GoOut, "toi-cuoi", "Tới điểm cuối", "Shift+O"), (Act::Undo, "hoan-tac", "Hoàn tác", "Ctrl+Z"), (Act::Redo, "lam-lai", "Làm lại", "Ctrl+Y"),
    ]),
    ("Timeline", &[
        (Act::ZoomIn, "phong-to", "Phóng to timeline", "="), (Act::ZoomOut, "thu-nho", "Thu nhỏ timeline", "-"), (Act::WheelZoom, "lan-phong", "Lăn để phóng to, thu nhỏ", "Alt+Wheel"), (Act::WheelMove, "lan-toi", "Lăn để tiến, lùi", "Wheel"),
        (Act::ZoomFit, "vua", "Hiện cả timeline", "0"),
        (Act::ThumbIn, "anh-gan", "Ảnh dải phim gần nhau hơn", "]"), (Act::ThumbOut, "anh-xa", "Ảnh dải phim xa nhau hơn", "["),
    ]),
    ("Di chuyển", &[
        (Act::Prev1, "lui-1", "Lùi 1 khung", "Left"), (Act::Next1, "toi-1", "Tới 1 khung", "Right"), (Act::Back1s, "lui-1s", "Lùi 1 giây", "Shift+Left"), (Act::Fwd1s, "toi-1s", "Tới 1 giây", "Shift+Right"),
        (Act::Back5s, "lui-5s", "Lùi 5 giây", "Ctrl+Left"), (Act::Fwd5s, "toi-5s", "Tới 5 giây", "Ctrl+Right"), (Act::Back1m, "lui-1p", "Lùi 1 phút", "PageUp"), (Act::Fwd1m, "toi-1p", "Tới 1 phút", "PageDown"),
        (Act::EdgePrev, "mep-truoc", "Tới mép cắt trước", "Up"), (Act::EdgeNext, "mep-sau", "Tới mép cắt sau", "Down"), (Act::Home, "ve-dau", "Về đầu video", "Home"), (Act::End, "ve-cuoi", "Về cuối video", "End"),
    ]),
    ("Phát", &[
        (Act::Play, "phat", "Phát / dừng", "Space"), (Act::Slower, "cham", "Phát chậm hơn", ","), (Act::Faster, "nhanh", "Phát nhanh hơn", "."), (Act::Mute, "tat-tieng", "Tắt / bật tiếng", "M"), (Act::ToggleChat, "an-chat", "Ẩn / hiện chat", "C"),
    ]),
    ("File", &[
        (Act::Open, "mo", "Mở video", "Ctrl+O"), (Act::Join, "ghep", "Ghép thêm video", "Ctrl+J"), (Act::AddChat, "them-chat", "Thêm chat", "Ctrl+L"), (Act::Save, "luu", "Lưu dự án", "Ctrl+S"), (Act::Export, "xuat", "Xuất video", "Ctrl+E"), (Act::Queue, "hang-doi", "Mở hàng đợi xuất", "Ctrl+U"),
    ]),
];
fn all() -> impl Iterator<Item = &'static (Act, &'static str, &'static str, &'static str)> { GROUPS.iter().flat_map(|g| g.1.iter()) }

/// tên phím dùng để lưu và hiện
fn key_name(k: Key) -> String {
    match k { Key::ArrowLeft => "Left".into(), Key::ArrowRight => "Right".into(), Key::ArrowUp => "Up".into(), Key::ArrowDown => "Down".into(), Key::Equals => "=".into(), Key::Minus => "-".into(), Key::OpenBracket => "[".into(), Key::CloseBracket => "]".into(), Key::Comma => ",".into(), Key::Period => ".".into(), k => k.name().into() }
}
fn show(s: &str) -> String { s.split('+').map(|p| match p { "Left" => "←", "Right" => "→", "Up" => "↑", "Down" => "↓", "Escape" => "Esc", "Space" => t!("Phím cách"), "Wheel" => t!("lăn chuột"), p => p }).collect::<Vec<_>>().join(" + ") }
fn combo(m: Modifiers, k: Key) -> String { mods(m) + &key_name(k) }
fn mods(m: Modifiers) -> String {
    let mut s = String::new();
    if m.command || m.ctrl { s += "Ctrl+"; }
    if m.alt { s += "Alt+"; }
    if m.shift { s += "Shift+"; }
    s
}
/// Lần lăn chuột trong khung vẽ này: phím giữ kèm và số nấc, lăn lên là số dương.
fn rolled(ctx: &egui::Context) -> Option<(String, f32)> {
    ctx.input(|i| i.events.iter().filter_map(|e| match e {
        Event::MouseWheel { unit, delta, modifiers } => {
            let d = if delta.y.abs() >= delta.x.abs() { delta.y } else { delta.x };
            Some((mods(*modifiers) + "Wheel", match unit { MouseWheelUnit::Point => d / 40.0, MouseWheelUnit::Line => d, MouseWheelUnit::Page => d * 5.0 }))
        }
        _ => None,
    }).filter(|x| x.1 != 0.0).reduce(|a, b| (b.0, a.1 + b.1)))
}
/// lăn chuột trên timeline đang ứng với việc gì, theo bảng phím tắt
pub fn wheel(a: &App, ctx: &egui::Context) -> Option<(Act, f32)> {
    let (k, n) = rolled(ctx)?;
    all().find(|x| is_wheel(x.1) && bound(&a.set.keys, x.1, x.3) == k).map(|x| (x.0, n))
}
fn is_wheel(id: &str) -> bool { id.starts_with("lan-") }
pub fn bound<'a>(set: &'a BTreeMap<String, String>, id: &str, def: &'a str) -> &'a str { set.get(id).map(|s| s.as_str()).unwrap_or(def) }
/// phím đang gán cho một thao tác, để ghi trong menu và lời nhắc
pub fn hint(a: &App, act: Act) -> String { all().find(|x| x.0 == act).map(|x| show(bound(&a.set.keys, x.1, x.3))).unwrap_or_default() }

/// lời nhắc cho nút: chức năng kèm phím tắt nếu đang có
pub fn kt(a: &App, act: Act, s: &str) -> String { let h = hint(a, act); if h.is_empty() { s.into() } else { format!("{s} ({h})") } }

pub fn pressed(a: &App, ctx: &egui::Context) -> Vec<Act> {
    let ev: Vec<String> = ctx.input(|i| i.events.iter().filter_map(|e| match e { Event::Key { key, pressed: true, modifiers, .. } => Some(combo(*modifiers, *key)), _ => None }).collect());
    let mut v = vec![];
    for e in ev {
        for x in all() { if bound(&a.set.keys, x.1, x.3) == e { v.push(x.0); } }
        // phím + cũng phóng to như =, vì hai dấu nằm chung một phím
        if e == "Shift+Plus" || e == "Plus" || e == "Shift+=" { if bound(&a.set.keys, "phong-to", "=") == "=" { v.push(Act::ZoomIn); } }
        if e == "Delete" && bound(&a.set.keys, "cat", "X") == "X" && !a.set.keys.values().any(|k| k == "Delete") { v.push(Act::Cut); }
    }
    v
}

pub fn dialog(a: &mut App, ctx: &egui::Context) {
    // đang chờ phím mới
    if let Some(id) = a.key_wait.clone() {
        let by_wheel = is_wheel(&id);
        let roll = rolled(ctx);
        let got = ctx.input_mut(|i| {
            let k = i.events.iter().find_map(|e| match e { Event::Key { key, pressed: true, modifiers, .. } => Some(combo(*modifiers, *key)), _ => None });
            i.events.retain(|e| !matches!(e, Event::Key { .. } | Event::Text(_)));
            // ô dành cho chuột thì chờ lăn chuột, và bảng không cuộn theo cú lăn đó
            if by_wheel { i.smooth_scroll_delta = Vec2::ZERO; i.raw_scroll_delta = Vec2::ZERO; }
            k
        });
        if by_wheel && got.as_deref() == Some("Escape") { a.key_wait = None; }
        let got = if by_wheel { roll.map(|r| r.0) } else { got };
        if let Some(k) = got {
            a.key_wait = None;
            // phím này đang thuộc thao tác khác thì gỡ khỏi thao tác đó và nói rõ
            let old = all().find(|x| x.1 != id && bound(&a.set.keys, x.1, x.3) == k);
            a.key_note = old.map(|o| t!("Phím {} vừa được chuyển từ \"{}\" sang.", show(&k), tr(o.2)));
            if let Some(o) = old { a.set.keys.insert(o.1.into(), String::new()); }
            a.set.keys.insert(id, k);
            a.save_settings();
        }
    }
    let mut close = false;
    crate::dialogs::win(ctx, t!("Phím tắt"), 640.0, |ui| {
        ui.label(RichText::new(match &a.key_wait { Some(k) if is_wheel(k) => t!("Giữ phím muốn dùng kèm rồi lăn chuột ngay ở đây. Không giữ phím nào cũng được."), Some(_) => t!("Bấm phím mới. Dùng kèm Ctrl, Shift, Alt được."), None => t!("Bấm vào ô phím để đổi. Chuột phải để gỡ phím.") }).color(th().dim));
        if let Some(n) = &a.key_note { ui.colored_label(th().warn, n); }
        ScrollArea::vertical().max_height((ctx.screen_rect().height() - 260.0).clamp(240.0, 560.0)).auto_shrink([false, true]).show(ui, |ui| {
            for (g, v) in GROUPS {
                ui.add_space(4.0);
                ui.label(bold(tr(g)).color(th().acc));
                Grid::new(g).num_columns(4).min_col_width(100.0).spacing([10.0, 4.0]).show(ui, |ui| {
                    for (n, (_, id, name, def)) in v.iter().enumerate() {
                        ui.allocate_ui_with_layout(vec2(192.0, 24.0), Layout::left_to_right(Align::Center), |ui| { ui.set_min_width(192.0); ui.label(tr(name)); });
                        let k = bound(&a.set.keys, id, def).to_string();
                        let wait = a.key_wait.as_deref() == Some(id);
                        let t = if wait { if is_wheel(id) { t!("lăn chuột…").into() } else { t!("bấm phím…").into() } } else if k.is_empty() { t!("chưa đặt").into() } else { show(&k) };
                        let mut b = Button::new(if wait { bold(t).color(Color32::WHITE) } else if k.is_empty() { RichText::new(t).color(th().dim) } else { bold(t) }).min_size(vec2(100.0, 24.0));
                        if wait { b = b.fill(th().acc); }
                        let r = ui.add(b).tip(t!("Bấm để đổi phím, chuột phải để gỡ phím"));
                        if r.clicked() { a.key_wait = if wait { None } else { Some(id.to_string()) }; a.key_note = None; r.surrender_focus(); }
                        if r.secondary_clicked() { a.set.keys.insert(id.to_string(), String::new()); a.key_wait = None; a.save_settings(); }
                        if n % 2 == 1 { ui.end_row(); }
                    }
                });
            }
        });
        ui.label(RichText::new(t!("Chuột: kéo hai mốc trên thanh thời gian để đổi đoạn chọn, kéo chuột phải để trượt khi đang phóng to. Lăn chuột dùng được cả trên dải phim. Giữ Alt khi kéo chat để không hút vào mép.")).small().color(th().dim));
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui.add(crate::dialogs::main_btn(t!("Xong"))).tip(t!("Đóng bảng này (Esc)")).clicked() || (a.key_wait.is_none() && ui.input(|i| i.key_pressed(Key::Escape))) { close = true; }
            if ui.add_enabled(!a.set.keys.is_empty(), Button::new(t!("Về mặc định")).min_size(vec2(100.0, 29.0))).tip(t!("Đặt lại mọi phím như ban đầu")).clicked() { a.set.keys.clear(); a.key_note = None; a.save_settings(); }
        });
    });
    if close { a.show_help = false; a.key_wait = None; a.key_note = None; }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn khong_trung() {
        let mut s = std::collections::HashSet::new();
        for x in all() { if !x.3.is_empty() { assert!(s.insert(x.3), "trùng {}", x.3); } }
        let mut s = std::collections::HashSet::new();
        for x in all() { assert!(s.insert(x.1)); }
        assert_eq!(combo(Modifiers::COMMAND | Modifiers::SHIFT, Key::ArrowLeft), "Ctrl+Shift+Left");
        // mọi phím mặc định đều là tên mà app tự sinh ra được
        let names: Vec<String> = Key::ALL.iter().map(|k| key_name(*k)).collect();
        for x in all() { if is_wheel(x.1) { assert!(x.3.ends_with("Wheel")); } else if !x.3.is_empty() { assert!(names.iter().any(|n| n == x.3.rsplit('+').next().unwrap()), "{}", x.3); } }
    }
}
