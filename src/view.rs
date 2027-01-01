//! Màn hình chính, bố cục theo VideoReDo.
use crate::theme::th;
use crate::lang::Dec;
use crate::app::*;
use crate::chatview::ChatView;
use crate::keys::{hint, kt, Act};
use crate::lang::{tr, Tip};
use crate::project::*;
use crate::util::*;
use eframe::egui::{self, *};
use std::sync::Arc;

const TR: f32 = 7.0;

/// bo góc 10% cạnh ngắn, đủ thấy ở nút nhỏ và không quá tròn ở khối lớn
pub fn rr(r: Rect) -> CornerRadius { CornerRadius::same((r.width().min(r.height()) * 0.10).clamp(5.0, 14.0) as u8) }
pub fn style(ctx: &egui::Context) {
    // Arial có sẵn trong Windows; máy không có thì lấy chữ gần giống
    let mut f = FontDefinitions::default();
    let dirs: Vec<String> = if cfg!(windows) { vec![format!("{}\\Fonts\\", std::env::var("WINDIR").unwrap_or("C:\\Windows".into()))] } else { vec!["/usr/share/fonts/truetype/liberation/".into(), "/usr/share/fonts/truetype/dejavu/".into()] };
    let find = |names: &[&str]| names.iter().find_map(|n| dirs.iter().find_map(|d| std::fs::read(format!("{d}{n}")).ok()));
    let ui = find(&["arial.ttf", "tahoma.ttf", "segoeui.ttf", "LiberationSans-Regular.ttf", "DejaVuSans.ttf"]);
    let uib = find(&["arialbd.ttf", "tahomabd.ttf", "segoeuib.ttf", "LiberationSans-Bold.ttf", "DejaVuSans-Bold.ttf"]);
    let mut bold = f.families[&FontFamily::Proportional].clone();
    if let Some(d) = ui { f.font_data.insert("ui".into(), Arc::new(FontData::from_owned(d))); for k in [FontFamily::Proportional, FontFamily::Monospace] { f.families.get_mut(&k).unwrap().insert(0, "ui".into()); } bold.insert(0, "ui".into()); }
    if let Some(d) = uib { f.font_data.insert("uib".into(), Arc::new(FontData::from_owned(d))); bold.insert(0, "uib".into()); }
    f.families.insert(FontFamily::Name("b".into()), bold);
    ctx.set_fonts(f);
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
    colors(ctx);
}
/// Áp màu của theme.rs vào mọi nút, ô nhập, menu, hộp thoại.
pub fn colors(ctx: &egui::Context) {
    let t = th();
    let k = if t.dark { Theme::Dark } else { Theme::Light };
    ctx.set_theme(k);
    ctx.style_mut_of(k, |s| {
        s.text_styles = [(TextStyle::Body, 13.5), (TextStyle::Button, 13.5), (TextStyle::Small, 12.0), (TextStyle::Heading, 17.0)].into_iter().map(|(k, v)| (k, FontId::proportional(v))).collect();
        s.text_styles.insert(TextStyle::Monospace, FontId::monospace(13.0));
        let v = &mut s.visuals;
        v.panel_fill = t.bg;
        v.window_fill = t.card;
        v.window_stroke = Stroke::new(1.0_f32, t.line2);
        v.extreme_bg_color = if t.dark { t.bg } else { t.card };
        v.faint_bg_color = t.btn;
        v.selection.bg_fill = t.acc;
        v.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
        v.window_corner_radius = CornerRadius::same(12);
        v.menu_corner_radius = CornerRadius::same(10);
        let sh = egui::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(if t.dark { 120 } else { 40 }) };
        v.popup_shadow = sh;
        v.window_shadow = sh;
        for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] { w.corner_radius = CornerRadius::same(7); w.bg_stroke = Stroke::new(1.0_f32, t.line2); w.fg_stroke = Stroke::new(1.0_f32, t.ink); w.expansion = 0.0; }
        v.widgets.noninteractive.fg_stroke.color = t.ink;
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, t.line);
        v.widgets.inactive.weak_bg_fill = t.btn;
        v.widgets.inactive.bg_fill = t.line2;
        v.widgets.hovered.weak_bg_fill = t.hover;
        v.widgets.hovered.bg_fill = t.acc2;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, t.acc);
        v.widgets.active.weak_bg_fill = t.soft;
        v.widgets.active.bg_fill = t.acc;
        v.widgets.open.weak_bg_fill = t.hover;
        v.slider_trailing_fill = true;
        v.handle_shape = egui::style::HandleShape::Circle;
        s.spacing.item_spacing = vec2(6.0, 6.0);
        s.spacing.button_padding = vec2(10.0, 4.0);
        s.spacing.menu_margin = Margin::same(6);
        s.interaction.selectable_labels = false;
        s.interaction.tooltip_delay = 0.35;
    });
}
/// Nhóm ô chọn nối liền nhau trong một khay, ô đang chọn nổi lên. Dùng cho các tab.
fn segments(ui: &mut Ui, items: Vec<(bool, String, &'static str)>, size: f32, h: f32) -> Option<usize> {
    let g: Vec<_> = items.iter().map(|(on, s, _)| ui.painter().layout_no_wrap(s.clone(), if *on { bfont(size) } else { FontId::proportional(size) }, if *on { th().ink } else { th().dim })).collect();
    let pad = 12.0;
    let w: f32 = g.iter().map(|g| g.size().x + 2.0 * pad).sum::<f32>() + 4.0;
    let (r, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    let t = th();
    ui.painter().rect(r, 8.0, if t.dark { t.bg } else { t.hover }, Stroke::new(1.0_f32, t.line), StrokeKind::Inside);
    let (mut x, mut hit) = (r.left() + 2.0, None);
    for (i, ((on, _, tip), g)) in items.into_iter().zip(g).enumerate() {
        let q = Rect::from_min_size(pos2(x, r.top() + 2.0), vec2(g.size().x + 2.0 * pad, h - 4.0));
        x = q.right();
        let e = ui.interact(q, ui.id().with(("o", i, r.left() as i32)), Sense::click()).tip(tip);
        if on { ui.painter().rect(q, 6.0, if t.dark { t.hover } else { t.card }, Stroke::new(1.0_f32, t.line2), StrokeKind::Inside); }
        let c = if on || e.hovered() { t.ink } else { t.dim };
        ui.painter().galley_with_override_text_color(q.center() - g.size() / 2.0, g, c);
        if e.clicked() { hit = Some(i); }
    }
    hit
}
pub fn lang_items(a: &mut App, ui: &mut Ui) {
    for (c, n) in crate::lang::NAMES { if ui.selectable_label(crate::lang::code() == c, n).clicked() { ui.close_menu(); a.set_lang(c); } }
}
/// ô tick vuông (góc bo nhỏ để không lẫn với ô chọn một)
pub fn check(ui: &mut Ui, on: bool, v: &mut bool, t: impl Into<WidgetText>) -> Response {
    ui.scope(|ui| {
        let w = &mut ui.visuals_mut().widgets;
        for x in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.noninteractive] { x.corner_radius = CornerRadius::same(3); x.bg_fill = if *v { th().acc } else { th().btn }; x.bg_stroke = Stroke::new(1.0_f32, if *v { th().acc } else { th().off }); if *v { x.fg_stroke = Stroke::new(1.8_f32, Color32::WHITE); } }
        // chữ giữ màu thường, chỉ dấu tick là màu trắng
        let t: WidgetText = match t.into() { WidgetText::RichText(r) => r.color(th().ink).into(), w => w.color(th().ink) };
        ui.add_enabled(on, Checkbox::new(v, t))
    }).inner
}
pub fn bold(s: impl Into<String>) -> RichText { RichText::new(s).family(FontFamily::Name("b".into())) }
fn bfont(s: f32) -> FontId { FontId::new(s, FontFamily::Name("b".into())) }

#[derive(Clone, Copy, PartialEq)]
pub enum Ic { Play, Pause, Prev1, Next1, Rew, Fwd, Rew2, Fwd2, MarkIn, MarkOut, EdgeL, EdgeR, Undo, Redo, Open, Save, Join, Chat, Export, Vol, Mute, Sun, Moon }

pub fn icon(p: &Painter, r: Rect, ic: Ic, col: Color32) {
    let c = r.center();
    let s = r.width().min(r.height()) / 2.0;
    let tri = |x: f32, w: f32, d: f32| Shape::convex_polygon(vec![pos2(c.x + x - d * w / 2.0, c.y - s * 0.55), pos2(c.x + x + d * w / 2.0, c.y), pos2(c.x + x - d * w / 2.0, c.y + s * 0.55)], col, Stroke::NONE);
    let bar = |x: f32, w: f32| Shape::rect_filled(Rect::from_center_size(pos2(c.x + x, c.y), vec2(w, s * 1.1)), 0.0, col);
    let st = Stroke::new((s * 0.17).max(1.3), col);
    let line = |a: Vec<(f32, f32)>| Shape::line(a.into_iter().map(|q| pos2(c.x + q.0 * s, c.y + q.1 * s)).collect(), st);
    match ic {
        Ic::Play => { p.add(tri(s * 0.08, s * 0.95, 1.0)); }
        Ic::Pause => { p.add(bar(-s * 0.25, s * 0.28)); p.add(bar(s * 0.25, s * 0.28)); }
        Ic::Prev1 => { p.add(tri(-s * 0.15, s * 0.7, -1.0)); p.add(bar(s * 0.4, s * 0.18)); }
        Ic::Next1 => { p.add(tri(s * 0.15, s * 0.7, 1.0)); p.add(bar(-s * 0.4, s * 0.18)); }
        Ic::Rew => for x in [-0.35, 0.3] { p.add(tri(s * x, s * 0.62, -1.0)); },
        Ic::Fwd => for x in [-0.3, 0.35] { p.add(tri(s * x, s * 0.62, 1.0)); },
        Ic::Rew2 => for x in [-0.62, 0.0, 0.62] { p.add(tri(s * x, s * 0.6, -1.0)); },
        Ic::Fwd2 => for x in [-0.62, 0.0, 0.62] { p.add(tri(s * x, s * 0.6, 1.0)); },
        Ic::MarkIn => { p.add(line(vec![(0.0, -0.65), (-0.45, -0.65), (-0.45, 0.65), (0.0, 0.65)])); p.add(tri(s * 0.35, s * 0.5, 1.0)); }
        Ic::MarkOut => { p.add(line(vec![(0.0, -0.65), (0.45, -0.65), (0.45, 0.65), (0.0, 0.65)])); p.add(tri(-s * 0.35, s * 0.5, -1.0)); }
        Ic::EdgeL => { p.add(bar(-s * 0.5, s * 0.18)); p.add(tri(s * 0.05, s * 0.7, -1.0)); }
        Ic::EdgeR => { p.add(bar(s * 0.5, s * 0.18)); p.add(tri(-s * 0.05, s * 0.7, 1.0)); }
        Ic::Undo | Ic::Redo => {
            let d = if ic == Ic::Undo { 1.0 } else { -1.0 };
            let v: Vec<Pos2> = (0..=14).map(|i| { let a = std::f32::consts::PI * (1.0 - 1.35 * i as f32 / 14.0); pos2(c.x + d * a.cos() * s * 0.55, c.y - a.sin() * s * 0.55 + s * 0.15) }).collect();
            let e = v[0];
            p.add(Shape::line(v, st));
            p.add(Shape::convex_polygon(vec![pos2(e.x - s * 0.32, e.y - s * 0.05), pos2(e.x + s * 0.32, e.y - s * 0.05), pos2(e.x, e.y + s * 0.4)], col, Stroke::NONE));
        }
        Ic::Sun => {
            p.circle_filled(c, s * 0.36, col);
            for i in 0..8 { let a = std::f32::consts::FRAC_PI_4 * i as f32; let v = vec2(a.cos(), a.sin()); p.line_segment([c + v * s * 0.58, c + v * s * 0.86], st); }
        }
        Ic::Moon => {
            // hai cung tròn nối nhau, chia thành dải nhỏ vì hình lõm không tô liền được
            let (r, q, d) = (s * 0.72, s * 0.6, vec2(s * 0.34, -s * 0.26));
            let n = 28;
            let (a0, a1) = (0.32f32, 0.32 + 4.35);
            let on = |k: usize| { let a = a0 + (a1 - a0) * k as f32 / n as f32; let o = c + vec2(a.cos(), a.sin()) * r; let w = o - (c + d); (o, c + d + w * (q / w.length()).min(1.0)) };
            for k in 0..n { let ((a, b), (e, f)) = (on(k), on(k + 1)); p.add(Shape::convex_polygon(vec![a, e, f, b], col, Stroke::new(0.4_f32, col))); }
        }
        Ic::Open | Ic::Save | Ic::Join | Ic::Export => {
            let q = Rect::from_center_size(c, vec2(s * 1.7, s * 1.35));
            p.rect_stroke(q, 1.0, st, StrokeKind::Middle);
            for i in 0..5 { for y in [q.top() + s * 0.17, q.bottom() - s * 0.17] { p.rect_filled(Rect::from_center_size(pos2(q.left() + s * (0.24 + 0.305 * i as f32), y), vec2(s * 0.14, s * 0.12)), 0.0, col); } }
            let d = |p: &Painter, v: Vec<(f32, f32)>| { p.add(Shape::convex_polygon(v.into_iter().map(|q| pos2(c.x + q.0 * s, c.y + q.1 * s)).collect(), col, Stroke::NONE)); };
            match ic {
                Ic::Open => d(p, vec![(-0.22, -0.3), (0.32, 0.0), (-0.22, 0.3)]),
                Ic::Save => { p.rect_filled(Rect::from_center_size(c, vec2(s * 0.5, s * 0.5)), 1.0, col); p.rect_filled(Rect::from_center_size(pos2(c.x, c.y + s * 0.1), vec2(s * 0.26, s * 0.2)), 0.0, th().bg); }
                Ic::Join => { p.rect_filled(Rect::from_center_size(c, vec2(s * 0.6, s * 0.16)), 0.0, col); p.rect_filled(Rect::from_center_size(c, vec2(s * 0.16, s * 0.6)), 0.0, col); }
                _ => { p.rect_filled(Rect::from_center_size(pos2(c.x, c.y - s * 0.13), vec2(s * 0.18, s * 0.4)), 0.0, col); d(p, vec![(-0.3, 0.05), (0.3, 0.05), (0.0, 0.36)]); }
            }
        }
        Ic::Chat => {
            let q = Rect::from_center_size(pos2(c.x, c.y - s * 0.1), vec2(s * 1.6, s * 1.15));
            p.rect_stroke(q, s * 0.25, st, StrokeKind::Middle);
            p.add(Shape::convex_polygon(vec![pos2(c.x - s * 0.45, q.bottom()), pos2(c.x, q.bottom()), pos2(c.x - s * 0.45, q.bottom() + s * 0.4)], col, Stroke::NONE));
            for (y, w) in [(-0.35, 1.0), (-0.08, 0.75), (0.19, 0.9)] { p.rect_filled(Rect::from_min_size(pos2(c.x - s * 0.52, c.y + s * (y - 0.04)), vec2(s * w, s * 0.12)), 0.0, col); }
        }
        Ic::Vol | Ic::Mute => {
            p.rect_filled(Rect::from_min_max(pos2(c.x - s * 0.8, c.y - s * 0.28), pos2(c.x - s * 0.4, c.y + s * 0.28)), 0.0, col);
            p.add(Shape::convex_polygon(vec![pos2(c.x - s * 0.5, c.y - s * 0.2), pos2(c.x, c.y - s * 0.65), pos2(c.x, c.y + s * 0.65), pos2(c.x - s * 0.5, c.y + s * 0.2)], col, Stroke::NONE));
            if ic == Ic::Vol { for k in [0.35, 0.65] { let v = (0..=8).map(|i| { let a = -0.8 + 1.6 * i as f32 / 8.0; pos2(c.x + a.cos() * s * k + s * 0.05, c.y + a.sin() * s * k) }).collect(); p.add(Shape::line(v, st)); } } else { p.add(line(vec![(0.25, -0.3), (0.8, 0.3)])); p.add(line(vec![(0.8, -0.3), (0.25, 0.3)])); }
        }
    }
}
/// nút có hình; tròn = nút xanh lớn ở giữa
pub fn ibtn(ui: &mut Ui, ic: Ic, size: Vec2, round: bool, on: bool, tip: &str) -> Response {
    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
    let h = resp.hovered() && on;
    if round {
        let c = if !on { th().hover } else if h { th().acc2 } else { th().acc };
        ui.painter().circle_filled(r.center(), size.y / 2.0, c);
        icon(ui.painter(), r.shrink(size.y * 0.24), ic, if on { Color32::WHITE } else { th().off });
    } else {
        if h { ui.painter().rect_filled(r.shrink(1.0), 5.0, th().hover); }
        icon(ui.painter(), Rect::from_center_size(r.center(), Vec2::splat(size.y * 0.62)), ic, if on { th().ink } else { th().off });
    }
    resp.tip(tip)
}

pub fn draw(a: &mut App, ctx: &egui::Context) {
    menu(a, ctx);
    if a.tab == Tab::Timeline { crate::tt::draw(a, ctx); toast(a, ctx); return; }
    toolbar(a, ctx);
    side(a, ctx);
    CentralPanel::default().frame(egui::Frame::new().fill(th().bg).inner_margin(Margin { left: 10, right: 6, top: 8, bottom: 6 })).show(ctx, |ui| {
        let full = ui.available_rect_before_wrap();
        let strip_h = 97.0;
        let ctl_h = 178.0 + WAVE;
        let top = Rect::from_min_max(full.min, pos2(full.right(), (full.bottom() - ctl_h).max(full.top() + 200.0)));
        ui.painter().rect_filled(top, rr(top), Color32::BLACK);
        let vid = Rect::from_min_max(top.min, pos2(top.right(), top.bottom() - strip_h));
        let st = Rect::from_min_max(pos2(top.left(), top.bottom() - strip_h), top.max);
        preview(a, ui, vid);
        strip(a, ui, st);
        let c = Rect::from_min_max(pos2(full.left(), top.bottom() + 6.0), full.max);
        ui.allocate_new_ui(UiBuilder::new().max_rect(c), |ui| controls(a, ui));
    });
    toast(a, ctx);
}

fn toast(a: &mut App, ctx: &egui::Context) {
    let Some((s, t)) = &a.toast else { return };
    let e = t.elapsed().as_secs_f32();
    if e > 4.5 { a.toast = None; return; }
    let (al, off) = if a.modal() { (Align2::CENTER_TOP, 60.0) } else { (Align2::CENTER_BOTTOM, -190.0) };
    Area::new("toast".into()).anchor(al, [0.0, off]).order(Order::Foreground).interactable(false).show(ctx, |ui| {
        egui::Frame::new().fill(if th().dark { th().hover } else { th().ink }).corner_radius(9).stroke(Stroke::new(1.0_f32, th().line2)).inner_margin(Margin::symmetric(16, 10)).show(ui, |ui| ui.add(Label::new(RichText::new(s).color(Color32::WHITE)).wrap_mode(TextWrapMode::Extend)));
    });
}

fn menu(a: &mut App, ctx: &egui::Context) {
    TopBottomPanel::top("menu").frame(egui::Frame::new().fill(th().card).inner_margin(Margin { left: 12, right: 12, top: 5, bottom: 5 })).show(ctx, |ui| {
        let logo = a.logo.get_or_insert_with(|| {
            let i = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).unwrap_or_default();
            ctx.load_texture("logo", ColorImage::from_rgba_unmultiplied([i.width as usize, i.height as usize], &i.rgba), TextureOptions { mipmap_mode: Some(TextureFilter::Linear), ..TextureOptions::LINEAR })
        }).id();
        egui::menu::bar(ui, |ui| {
            let (r, _) = ui.allocate_exact_size(vec2(24.0, 28.0), Sense::hover());
            ui.painter().image(logo, Rect::from_center_size(r.center(), Vec2::splat(24.0)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            ui.add_space(2.0);
            let has = a.pr.clip().is_some();
            ui.menu_button(t!("Tệp"), |ui| {
                ui.set_min_width(230.0);
                if ui.add(Button::new(t!("Mở video…")).shortcut_text(hint(a, Act::Open))).clicked() { ui.close_menu(); a.ask_next(Next::Video); }
                if ui.add_enabled(has, Button::new(t!("Ghép thêm video…")).shortcut_text(hint(a, Act::Join))).clicked() { ui.close_menu(); a.pick(Pick::Join); }
                if ui.add_enabled(has, Button::new(t!("Thêm chat…")).shortcut_text(hint(a, Act::AddChat))).clicked() { ui.close_menu(); a.pick(Pick::Chat); }
                ui.separator();
                if ui.button(t!("Dự án mới")).clicked() { ui.close_menu(); a.ask_next(Next::New); }
                if ui.button(t!("Mở dự án…")).clicked() { ui.close_menu(); a.ask_next(Next::Project(None)); }
                if ui.add_enabled(has, Button::new(t!("Lưu dự án")).shortcut_text(hint(a, Act::Save))).clicked() { ui.close_menu(); a.save_project(); }
                if ui.add_enabled(has, Button::new(t!("Lưu dự án thành…"))).clicked() { ui.close_menu(); a.pick(Pick::SaveProject); }
                if !a.set.recent.is_empty() {
                    ui.menu_button(t!("Dự án gần đây"), |ui| for f in a.set.recent.clone() { if ui.button(file_name(&f)).tip(&f).clicked() { ui.close_menu(); a.ask_next(Next::Project(Some(f))); } });
                }
                ui.separator();
                if ui.add_enabled(has, Button::new(t!("Xuất video…")).shortcut_text(hint(a, Act::Export))).clicked() { ui.close_menu(); a.open_export(); }
                if ui.add(Button::new(t!("Hàng đợi xuất…")).shortcut_text(hint(a, Act::Queue))).clicked() { ui.close_menu(); a.show_queue = true; }
                if ui.button(t!("Cài đặt…")).clicked() { ui.close_menu(); a.show_settings = true; }
            });
            ui.menu_button(t!("Sửa"), |ui| {
                ui.set_min_width(230.0);
                if ui.add_enabled(!a.undo.is_empty(), Button::new(t!("Hoàn tác")).shortcut_text(hint(a, Act::Undo))).clicked() { a.do_undo(true); }
                if ui.add_enabled(!a.redo.is_empty(), Button::new(t!("Làm lại")).shortcut_text(hint(a, Act::Redo))).clicked() { a.do_undo(false); }
                ui.separator();
                if ui.add_enabled(has, Button::new(t!("Đánh dấu đầu đoạn")).shortcut_text(hint(a, Act::MarkIn))).clicked() { ui.close_menu(); a.mark(true); }
                if ui.add_enabled(has, Button::new(t!("Đánh dấu cuối đoạn")).shortcut_text(hint(a, Act::MarkOut))).clicked() { ui.close_menu(); a.mark(false); }
                if ui.add_enabled(has, Button::new(t!("Cắt bỏ đoạn chọn")).shortcut_text(hint(a, Act::Cut))).clicked() { ui.close_menu(); a.cut_selection(); }
                if ui.add_enabled(has, Button::new(t!("Chỉ giữ đoạn chọn")).shortcut_text(hint(a, Act::Trim))).clicked() { ui.close_menu(); a.trim_unselected(); }
                if ui.add_enabled(has, Button::new(t!("Đảo vùng cắt và giữ")).shortcut_text(hint(a, Act::Invert))).clicked() { ui.close_menu(); a.invert(); }
                if ui.add_enabled(has, Button::new(t!("Xoá hết vết cắt"))).clicked() { ui.close_menu(); a.push_undo(); if let Some(c) = a.pr.clip_mut() { c.cuts.clear(); } a.replan(); }
            });
            ui.menu_button(t!("Trợ giúp"), |ui| {
                if ui.button(t!("Phím tắt…")).clicked() { ui.close_menu(); a.show_help = true; }
                if ui.button(t!("Kiểm tra bản mới…")).clicked() { ui.close_menu(); a.show_update = true; a.check_update(false); }
                if ui.button(t!("Lấy file log để gửi báo lỗi")).clicked() { ui.close_menu(); reveal(&crate::nhatky::path().to_string_lossy()); }
            });
            ui.menu_button(t!("Ngôn ngữ"), |ui| lang_items(a, ui)).response.tip(t!("Đổi ngôn ngữ của app"));
            ui.add_space(10.0);
            let tabs = [(Tab::Edit, t!("Cắt ghép"), t!("Màn hình cắt và ghép video")), (Tab::Timeline, t!("Timeline & tiêu đề"), t!("Làm timeline và tiêu đề YouTube từ phụ đề"))];
            if let Some(i) = segments(ui, tabs.iter().map(|t| (a.tab == t.0, t.1.to_string(), t.2)).collect(), 13.5, 28.0) { if tabs[i].0 == Tab::Timeline { a.open_tt(); } else { a.tab = tabs[i].0; } }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                // nút sáng / tối: hình cho biết bấm vào thì sang màu nào
                let l = a.set.light;
                let (r, e) = ui.allocate_exact_size(vec2(32.0, 28.0), Sense::click());
                let tip = if l { t!("Đổi sang nền tối") } else { t!("Đổi sang nền sáng") };
                let e = e.on_hover_cursor(CursorIcon::PointingHand).tip(if a.set.auto_theme { format!("{tip}\n{}", t!("App tự đổi: sáng từ 6:00, tối từ 18:00")) } else { tip.to_string() });
                ui.painter().rect(r, 7.0, if e.hovered() { th().hover } else { th().btn }, Stroke::new(1.0_f32, if e.hovered() { th().acc } else { th().line2 }), StrokeKind::Inside);
                icon(ui.painter(), Rect::from_center_size(r.center(), Vec2::splat(17.0)), if l { Ic::Moon } else { Ic::Sun }, th().ink);
                if e.clicked() { a.set_light(!l, ui.ctx()); }
                ui.add_space(4.0);
                let n = match &a.pr.file { Some(f) => file_name(f), None if a.pr.clips.is_empty() => String::new(), None => t!("chưa lưu dự án").into() };
                ui.label(RichText::new(if a.pr.file.is_some() && a.dirty() { format!("{n} *") } else { n }).small().color(th().dim));
                use crate::update::St as U;
                let u = match crate::update::state() { U::Found(n) => Some(t!("Có bản {}", n.ver)), U::Down(n, d) => Some(t!("Đang tải bản mới {}%", d * 100 / n.size.max(1))), U::Ready(n) => Some(t!("Bản {} đã sẵn sàng", n.ver)), _ => None };
                if let Some(u) = u { if ui.add(Button::new(bold(format!("  {u}  ")).color(Color32::WHITE).size(12.5)).fill(th().acc).corner_radius(12).min_size(vec2(0.0, 25.0))).tip(t!("Xem có gì mới và cập nhật app")).clicked() { a.show_update = true; } }
                if a.loading > 0 { ui.label(RichText::new(t!("Đang đọc file…")).small().color(th().acc)); ui.add(Spinner::new().size(12.0)); }
            });
        });
    });
}

fn toolbar(a: &mut App, ctx: &egui::Context) {
    SidePanel::right("tools").exact_width(76.0).resizable(false).frame(egui::Frame::new().fill(th().card).inner_margin(Margin::symmetric(5, 10))).show(ctx, |ui| {
        let has = a.pr.clip().is_some();
        for (i, (ic, t, on, k, tip)) in [(Ic::Open, t!("Mở\nvideo"), true, Act::Open, t!("Mở video thành dự án mới")), (Ic::Chat, t!("Thêm\nchat"), has, Act::AddChat, t!("Đè khung live chat nền trong suốt lên video này")), (Ic::Join, t!("Ghép thêm\nvideo"), has, Act::Join, t!("Nối thêm video vào sau video đang cắt")), (Ic::Save, t!("Lưu\ndự án"), has, Act::Save, t!("Lưu chỗ cắt, chat và cài đặt để mở lại sau")), (Ic::Export, t!("Xuất\nvideo"), has, Act::Export, t!("Chọn chỗ lưu, chất lượng rồi xuất video"))].into_iter().enumerate() {
            let (r, resp) = ui.allocate_exact_size(vec2(66.0, 72.0), Sense::click());
            let resp = resp.tip(kt(a, k, tip));
            let main = i == 4 && on;
            if main { ui.painter().rect_filled(r, 9.0, if resp.hovered() { th().acc2 } else { th().acc }); } else if resp.hovered() && on { ui.painter().rect_filled(r, 9.0, th().hover); }
            let col = if main { Color32::WHITE } else if on { if th().dark { th().ink } else { th().acc } } else { th().off };
            icon(ui.painter(), Rect::from_center_size(pos2(r.center().x, r.top() + 20.0), Vec2::splat(28.0)), ic, col);
            for (k, l) in t.lines().enumerate() { ui.painter().text(pos2(r.center().x, r.top() + 38.0 + 14.0 * k as f32), Align2::CENTER_TOP, l, FontId::proportional(12.0), if main { Color32::WHITE } else if on { th().ink } else { th().off }); }
            if resp.clicked() && on { match i { 0 => a.ask_next(Next::Video), 2 => a.pick(Pick::Join), 1 => a.pick(Pick::Chat), 3 => a.save_project(), _ => a.open_export() } }
            ui.add_space(2.0);
        }
        // tiến độ video đang xuất và số video còn chờ
        let (live, bad) = (a.queue_live(), a.q.items.iter().any(|i| i.st == crate::queue::St::Fail));
        let run = a.q.run.as_ref().and_then(|r| a.q.items.iter().find(|i| i.id == r.id)).map(|i| i.prog.p as f32);
        // cả khung này bấm được, là chỗ mở hàng đợi; còn hiện chừng nào hàng đợi còn video, kể cả đã xong
        let done = a.q.items.iter().filter(|i| i.st == crate::queue::St::Done).count();
        let mut l: Vec<(String, FontId, Color32)> = vec![];
        if let Some(p) = run { l.push((format!("{:.0}%", (p * 100.0).floor()), bfont(14.0), th().ink)); if live > 1 { l.push((t!("còn {} video", live - 1), FontId::proportional(12.0), th().dim)); } } else if live > 0 { l.push((t!("{} chờ", live), FontId::proportional(12.5), th().ink)); }
        if bad { l.push((t!("Có lỗi").into(), FontId::proportional(12.0), th().bad)); }
        if a.q.items.is_empty() { return; }
        if l.is_empty() { l.push((if done > 0 { t!("Xong {}", done) } else { t!("Đã dừng").into() }, bfont(12.5), if done > 0 { th().good } else { th().dim })); }
        let pad = if run.is_some() { 12.0 } else { 20.0 };
        let h = pad + 17.0 * l.len() as f32 + if run.is_some() { 11.0 } else { 0.0 };
        let (r, e) = ui.allocate_exact_size(vec2(66.0, h), Sense::click());
        let e = e.on_hover_cursor(CursorIcon::PointingHand).tip(kt(a, Act::Queue, t!("Mở hàng đợi: tiến độ và thứ tự các video xuất")));
        ui.painter().rect(r, 9.0, if e.hovered() { th().hover } else { th().btn }, Stroke::new(1.0_f32, if e.hovered() { th().acc } else { th().line2 }), StrokeKind::Inside);
        let mut y = r.top() + pad / 2.0 + 1.0;
        if let Some(p) = run {
            let b = Rect::from_min_size(pos2(r.left() + 7.0, y + 1.0), vec2(r.width() - 14.0, 7.0));
            ui.painter().rect_filled(b, 3.5, th().line2);
            ui.painter().rect_filled(Rect::from_min_size(b.min, vec2((b.width() * p.clamp(0.0, 1.0)).max(7.0), b.height())), 3.5, th().keep);
            y += 11.0;
        }
        for (s, f, c) in l { ui.painter().text(pos2(r.center().x, y + 7.5), Align2::CENTER_CENTER, s, f, c); y += 17.0; }
        if e.clicked() { a.show_queue = true; }
    });
}

fn side(a: &mut App, ctx: &egui::Context) {
    SidePanel::right("side").default_width(300.0).width_range(292.0..=440.0).frame(egui::Frame::new().fill(th().bg).inner_margin(Margin { left: 4, right: 8, top: 8, bottom: 6 })).show(ctx, |ui| {
        let n = a.pr.clip().map(|c| c.cuts.len()).unwrap_or(0);
        let tabs = [(Side::Cuts, if n > 0 { t!("Đoạn cắt ({})", n) } else { t!("Đoạn cắt").into() }, t!("Danh sách các đoạn đã cắt bỏ")), (Side::Clips, if a.pr.clips.len() > 1 { t!("Ghép ({})", a.pr.clips.len()) } else { t!("Ghép").into() }, t!("Các video nối tiếp nhau và thứ tự của chúng")), (Side::Chat, "Live chat".to_string(), t!("Cỡ, vị trí và thời điểm của khung chat"))];
        if let Some(i) = segments(ui, tabs.iter().map(|t| (a.side == t.0, t.1.clone(), t.2)).collect(), 13.0, 29.0) { a.side = tabs[i].0; }
        ui.add_space(2.0);
        let info_h = 190.0;
        let h = (ui.available_height() - info_h).max(120.0);
        ui.allocate_ui(vec2(ui.available_width(), h), |ui| {
            ui.set_min_height(h);
            match a.side { Side::Cuts => cuts(a, ui), Side::Clips => clips(a, ui), Side::Chat => chat_panel(a, ui) }
        });
        info(a, ui);
    });
}

fn list_box(ui: &mut Ui, h: f32, add: impl FnOnce(&mut Ui)) {
    egui::Frame::new().fill(th().card).corner_radius(10).inner_margin(Margin::symmetric(5, 5)).stroke(Stroke::new(1.0_f32, th().line)).show(ui, |ui| {
        ui.set_min_size(vec2(ui.available_width(), h));
        ui.set_max_height(h);
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, add);
    });
}

fn cuts(a: &mut App, ui: &mut Ui) {
    let fps = a.fps();
    let rows = a.pr.clip().map(|c| c.cuts.clone()).unwrap_or_default();
    let h = ui.available_height() - 78.0;
    let mut go = None;
    let sel = a.sel_cut;
    let w = ui.available_width();
    list_box(ui, h, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let cw = (w - 18.0) / 3.0;
        let row = |ui: &mut Ui, t: [String; 3], head: bool, on: bool| {
            let (r, resp) = ui.allocate_exact_size(vec2(w - 14.0, 23.0), Sense::click());
            if on { ui.painter().rect(r, 6.0, th().soft, Stroke::new(1.0_f32, th().acc), StrokeKind::Inside); } else if resp.hovered() && !head { ui.painter().rect_filled(r, 5.0, th().hover); }
            for (i, s) in t.iter().enumerate() { ui.painter().text(pos2(r.left() + 5.0 + cw * i as f32, r.center().y), Align2::LEFT_CENTER, s, FontId::proportional(if head { 12.0 } else { 12.5 }), if head { th().dim } else { th().ink }); }
            if head { ui.painter().hline(r.x_range(), r.bottom(), Stroke::new(1.0_f32, th().line)); }
            resp
        };
        row(ui, [t!("Từ").into(), t!("Đến").into(), t!("Dài").into()], true, false);
        for (i, (x, y)) in rows.iter().enumerate() {
            let r = row(ui, [tc(*x, fps), tc(*y, fps), tc(*y - *x, fps)], false, sel == Some(i));
            if r.double_clicked() { go = Some((i, *y)); } else if r.clicked() { go = Some((i, *x)); }
        }
        if rows.is_empty() { ui.add_space(12.0); ui.vertical_centered(|ui| ui.label(RichText::new(t!("Chưa cắt đoạn nào.\nBấm {} ở đầu, {} ở cuối, rồi {} để cắt bỏ.", hint(a, Act::MarkIn), hint(a, Act::MarkOut), hint(a, Act::Cut))).small().color(th().dim))); }
    });
    if let Some((i, t)) = go { a.sel_cut = Some(i); a.seek(t, false); }
    ui.add_space(2.0);
    let bw = vec2(ui.available_width(), 27.0);
    if ui.add_enabled_ui(a.pr.clip().is_some(), |ui| ui.add_sized(bw, Button::new(t!("Đảo vùng cắt và vùng giữ")))).inner.tip(kt(a, Act::Invert, t!("Giữ các đoạn đang bị cắt và cắt các đoạn đang giữ"))).clicked() { a.invert(); }
    if ui.add_enabled_ui(a.sel_cut.map(|i| i < rows.len()).unwrap_or(false), |ui| ui.add_sized(bw, Button::new(t!("Bỏ vết cắt đang chọn")))).inner.tip(kt(a, Act::Uncut, t!("Đoạn này được giữ lại, và vẫn được đánh dấu để bạn chỉnh rồi cắt lại"))).clicked() { let i = a.sel_cut.unwrap(); a.remove_cut(i); }
}

fn clips(a: &mut App, ui: &mut Ui) {
    let h = ui.available_height() - 78.0;
    let (mut act, mut mv, mut del, mut rel) = (None, None, None, None);
    let mut dup = None;
    let w = ui.available_width();
    list_box(ui, h, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for (i, c) in a.pr.clips.iter().enumerate() {
            let (r, resp) = ui.allocate_exact_size(vec2(w - 14.0, 44.0), Sense::click_and_drag());
            let on = i == a.pr.active;
            if on { ui.painter().rect(r, 7.0, th().soft, Stroke::new(1.0_f32, th().acc), StrokeKind::Inside); } else if resp.hovered() { ui.painter().rect_filled(r, 6.0, th().hover); }
            let (c1, c2) = (th().ink, th().dim);
            let miss = !std::path::Path::new(&c.path).is_file();
            let g = ui.painter().layout(format!("{}. {}", i + 1, c.name()), FontId::proportional(13.0), if miss { th().bad } else { c1 }, f32::INFINITY);
            ui.painter().with_clip_rect(r.shrink2(vec2(5.0, 0.0))).galley(r.min + vec2(8.0, 5.0), g, c1);
            let nc = c.chats.iter().filter(|x| x.on).count();
            let s = if miss { t!("không thấy file, bấm chuột phải để tìm lại").into() } else { t!("còn {} / {}{}{}", hms(c.out_dur()), hms(c.dur()), if c.cuts.is_empty() { String::new() } else { t!(", {} vết cắt", c.cuts.len()) }, if nc > 0 { t!(", có chat") } else { "" }) };
            ui.painter().text(r.min + vec2(8.0, 24.0), Align2::LEFT_TOP, s, FontId::proportional(12.0), c2);
            let resp = resp.tip(&c.path);
            if resp.clicked() { act = Some(i); }
            if resp.dragged() { if let Some(p) = resp.interact_pointer_pos() { if p.y < r.top() - 8.0 && i > 0 { mv = Some((i, i - 1)); } else if p.y > r.bottom() + 8.0 && i + 1 < a.pr.clips.len() { mv = Some((i, i + 1)); } } }
            resp.context_menu(|ui| {
                if ui.button(t!("Nhân đôi (dùng lại file này lần nữa)")).clicked() { dup = Some(i); ui.close_menu(); }
                if ui.button(t!("Tìm lại file…")).clicked() { rel = Some(i); ui.close_menu(); }
                if ui.button(t!("Bỏ khỏi danh sách")).clicked() { del = Some(i); ui.close_menu(); }
            });
        }
        if a.pr.clips.is_empty() { ui.add_space(12.0); ui.vertical_centered(|ui| ui.label(RichText::new(t!("Mở nhiều video để ghép nối tiếp nhau.")).small().color(th().dim))); }
    });
    ui.add_space(2.0);
    let n = a.pr.clips.len();
    let i = a.pr.active;
    ui.horizontal(|ui| {
        let bw = vec2((w - 12.0) / 3.0, 27.0);
        if ui.add_enabled_ui(i > 0 && n > 1, |ui| ui.add_sized(bw, Button::new(t!("Lên")))).inner.tip(t!("Đưa video đang chọn lên trước")).clicked() { mv = Some((i, i - 1)); }
        if ui.add_enabled_ui(i + 1 < n, |ui| ui.add_sized(bw, Button::new(t!("Xuống")))).inner.tip(t!("Đưa video đang chọn xuống sau")).clicked() { mv = Some((i, i + 1)); }
        if ui.add_enabled_ui(n > 0, |ui| ui.add_sized(bw, Button::new(t!("Bỏ")))).inner.tip(t!("Gỡ video đang chọn khỏi danh sách, file gốc vẫn còn")).clicked() { del = Some(i); }
    });
    ui.label(RichText::new(if n > 1 { t!("Xuất ra một video dài {}, theo thứ tự trên.", hms(a.pr.out_dur())) } else { t!("Bấm Ghép thêm video để nối nhiều buổi.").into() }).small().color(th().dim));
    if let Some(i) = act { a.activate(i); }
    if let Some((x, y)) = mv { if !ui.ctx().input(|i| i.pointer.primary_down()) || a.undo.last().map(|u| u.0.len() != n || u.0[x].path == a.pr.clips[x].path).unwrap_or(true) { a.push_undo(); } a.pr.clips.swap(x, y); if a.pr.active == x { a.pr.active = y; } else if a.pr.active == y { a.pr.active = x; } }
    if let Some(i) = dup { a.push_undo(); let c = a.pr.clips[i].clone(); a.pr.clips.insert(i + 1, c); }
    if let Some(i) = rel { a.relink = Some((i, None)); a.pick(Pick::Relink); }
    if let Some(i) = del { a.push_undo(); a.pr.clips.remove(i); a.pr.active = a.pr.active.min(a.pr.clips.len().saturating_sub(1)); a.loaded = None; a.sync_active(); }
}

fn chat_panel(a: &mut App, ui: &mut Ui) {
    let Some(c) = a.pr.clip().cloned() else { ui.label(RichText::new(t!("Mở video trước đã.")).small().color(th().dim)); return };
    if c.chats.is_empty() {
        ui.add_space(14.0);
        ui.vertical_centered(|ui| {
            ui.label(RichText::new(t!("Video này chưa có chat.")).color(th().dim));
            if ui.button(t!("Chọn file chat (.mov)…")).tip(t!("Chọn file chat nền trong suốt để đè lên video")).clicked() { a.pick(Pick::Chat); }
            ui.label(RichText::new(t!("Để file chat cùng tên và cùng thư mục với video thì app tự gợi ý khi mở.")).small().color(th().dim));
        });
        return;
    }
    let i = a.sel_chat.unwrap_or(0).min(c.chats.len() - 1);
    a.sel_chat = Some(i);
    if c.chats.len() > 1 {
        ComboBox::from_id_salt("chats").width(ui.available_width() - 8.0).selected_text(short(&file_name(&c.chats[i].path), 32)).show_ui(ui, |ui| for (k, x) in c.chats.iter().enumerate() { if ui.selectable_label(k == i, file_name(&x.path)).clicked() { a.sel_chat = Some(k); a.off_edit = None; } });
    } else {
        ui.label(bold(short(&file_name(&c.chats[i].path), 34))).tip(&c.chats[i].path);
    }
    let x = c.chats[i].clone();
    let mut n = x.clone();
    let fps = a.fps();
    ui.label(RichText::new(t!("{}×{}, dài {}", x.info.w, x.info.h, hms(x.info.dur))).small().color(th().dim));
    if !std::path::Path::new(&x.path).is_file() {
        ui.colored_label(th().bad, t!("Không thấy file chat."));
        if ui.button(t!("Tìm lại file…")).tip(t!("Chỉ lại chỗ của file đã bị chuyển hoặc đổi tên")).clicked() { a.relink = Some((a.pr.active, Some(i))); a.pick(Pick::Relink); }
    }
    check(ui, true, &mut n.on, t!("Hiện chat (cả khi xuất)")).tip(kt(a, Act::ToggleChat, t!("Bật hoặc tắt chat cả khi xem trước lẫn khi xuất")));
    let vw = c.info.w as f64;
    let mut start = false;
    let mut slide = |ui: &mut Ui, t: &str, v: &mut f64, r: std::ops::RangeInclusive<f64>, suf: &str| {
        ui.label(RichText::new(t).small().color(th().dim));
        ui.spacing_mut().slider_width = ui.available_width() - 70.0;
        let q = ui.add(Slider::new(v, r).suffix(suf).fixed_decimals(0));
        if q.drag_started() || q.gained_focus() { start = true; }
    };
    let orig = x.info.w as f64 / vw;
    let mut pc = n.w / orig * 100.0;
    let p0 = pc;
    slide(ui, t!("Cỡ khung chat"), &mut pc, 10.0..=400.0, "%");
    if pc != p0 { let (ow, oh) = (n.w, n.h(vw, c.info.h as f64)); n.w = pc / 100.0 * orig; let b = n.bbox.unwrap_or([0.0, 0.0, 1.0, 1.0]); let (cx, cy) = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0); n.x += (ow - n.w) * cx; n.y += (oh - n.h(vw, c.info.h as f64)) * cy; }
    let mut op = n.opacity as f64 * 100.0;
    slide(ui, t!("Độ đậm"), &mut op, 10.0..=100.0, "%");
    n.opacity = (op / 100.0) as f32;
    ui.label(RichText::new(t!("Chat bắt đầu tại (giờ:phút:giây.khung)")).small().color(th().dim));
    ui.horizontal(|ui| {
        ui.spacing_mut().button_padding.x = 6.0;
        ui.spacing_mut().item_spacing.x = 5.0;
        let f = a.fus() as i64;
        if ui.button(t!("−1 giây")).tip(t!("Chat hiện sớm hơn 1 giây")).clicked() { n.offset -= 1_000_000; }
        if ui.button("−1").tip(t!("Chat hiện sớm hơn 1 khung")).clicked() { n.offset -= f; }
        let mut s = a.off_edit.clone().unwrap_or_else(|| if x.offset < 0 { format!("-{}", tc(-x.offset, fps)) } else { tc(x.offset, fps) });
        let r = ui.add(TextEdit::singleline(&mut s).margin(vec2(6.0, 4.0)).desired_width(76.0)).tip(t!("Bấm để gõ giờ rồi Enter"));
        if r.has_focus() { a.off_edit = Some(s.clone()); }
        if r.lost_focus() { if let Some(v) = parse_tc(&s, fps) { n.offset = v; } a.off_edit = None; }
        if ui.button("+1").tip(t!("Chat hiện trễ hơn 1 khung")).clicked() { n.offset += f; }
        if ui.button(t!("+1 giây")).tip(t!("Chat hiện trễ hơn 1 giây")).clicked() { n.offset += 1_000_000; }
    });
    ui.horizontal_wrapped(|ui| {
        if ui.button(t!("Về chỗ gốc")).tip(t!("Đặt lại cỡ và vị trí chat như lúc mới thêm")).clicked() { n.reset_place(&c.info); }
        if ui.button(t!("Bỏ chat")).tip(t!("Gỡ chat khỏi video này, file chat vẫn còn")).clicked() { a.push_undo(); a.pr.clip_mut().unwrap().chats.remove(i); a.sel_chat = None; n = x.clone(); start = false; }
        if a.pr.clips.len() > 1 && ui.button(t!("Dùng vị trí này cho mọi video")).tip(t!("Chép vị trí, cỡ và độ đậm này cho chat của mọi video trong tab Ghép")).clicked() {
            a.push_undo();
            for k in a.pr.clips.iter_mut() { for h in k.chats.iter_mut() { (h.x, h.y, h.w, h.opacity) = (x.x, x.y, x.w, x.opacity); } }
        }
    });
    if ui.button(t!("Thêm file chat khác…")).tip(t!("Đè thêm một file chat nữa lên video này")).clicked() { a.pick(Pick::Chat); }
    if start || (n != x && (n.offset != x.offset || n.on != x.on || !ui.ctx().input(|i| i.pointer.primary_down()))) { a.push_undo(); }
    if n != x { if let Some(k) = a.pr.clip_mut().and_then(|c| c.chats.get_mut(i)) { *k = n.clone(); } if (n.x, n.y, n.w, n.opacity) != (x.x, x.y, x.w, x.opacity) { a.place_dirty = Some(i); } }
    if !ui.ctx().input(|i| i.pointer.primary_down()) { if let Some(i) = a.place_dirty.take() { a.remember_place(i); } }
    ui.label(RichText::new(t!("Vị trí và cỡ được nhớ cho mọi video {}×{}.", c.info.w, c.info.h)).small().color(th().dim));
}
pub fn short(s: &str, n: usize) -> String { if s.chars().count() <= n { s.into() } else { let v: Vec<char> = s.chars().collect(); format!("{}…{}", v[..n * 2 / 3].iter().collect::<String>(), v[v.len() - n / 3..].iter().collect::<String>()) } }

fn info(a: &mut App, ui: &mut Ui) {
    ui.add_space(6.0);
    let fps = a.fps();
    let est = a.est_bytes() / 1e6;
    let share = |t: i64| est * t as f64 / a.export_out_dur().max(1) as f64;
    let c = a.pr.clip();
    let mb = |t: i64| c.map(|c| c.info.mb_at(t)).unwrap_or(0.0);
    let f = |v: f64| if v >= 1000.0 { format!("{:.0}", v) } else { format!("{:.1}", v).dec() };
    let sel = c.map(|c| c.marks()).map(|s| s.1 - s.0);
    let joined = a.pr.clips.len() > 1;
    let out = c.map(|c| c.out_dur()).unwrap_or(0);
    let rows = [
        (t!("Con trỏ"), c.map(|_| a.cur), mb(a.cur)),
        (t!("Video gốc"), c.map(|c| c.dur()), mb(a.dur())),
        (t!("Đoạn chọn"), sel, mb(sel.unwrap_or(0))),
        (t!("Sau khi cắt"), c.map(|_| out), share(out)),
        (t!("Tổng ghép"), if joined { Some(a.pr.out_dur()) } else { None }, share(a.pr.out_dur())),
    ];
    let w = ui.available_width();
    egui::Frame::new().fill(th().card).corner_radius(10).stroke(Stroke::new(1.0_f32, th().line)).inner_margin(Margin::symmetric(8, 6)).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let line = |ui: &mut Ui, t: [&str; 3], head: bool| {
            let (r, _) = ui.allocate_exact_size(vec2(w - 18.0, 21.0), Sense::hover());
            let (x1, x2) = (r.left() + 88.0, r.right() - 62.0);
            let p = ui.painter();
            if !head { p.hline(r.x_range(), r.top(), Stroke::new(1.0_f32, th().line)); }
            let col = if head { th().dim } else { th().ink };
            p.text(pos2(r.left() + 2.0, r.center().y), Align2::LEFT_CENTER, t[0], FontId::proportional(12.0), th().dim);
            p.text(pos2((x1 + x2) / 2.0, r.center().y), Align2::CENTER_CENTER, t[1], FontId::proportional(12.5), col);
            p.text(pos2(r.right() - 5.0, r.center().y), Align2::RIGHT_CENTER, t[2], FontId::proportional(12.5), col);
        };
        line(ui, ["", t!("Thời gian"), "MB"], true);
        for (n, t, m) in rows { line(ui, [n, &t.map(|t| tc(t, fps)).unwrap_or_default(), &if t.is_some() { f(m) } else { String::new() }], false); }
    });
    if let Some(c) = c {
        let i = &c.info;
        let s = format!("{}{} {}×{}, {} fps, {} Mbps", i.vcodec.to_uppercase(), if i.hdr { " HDR" } else { "" }, i.w, i.h, format!("{:.2}", i.fps()).trim_end_matches('0').trim_end_matches('.').dec(), format!("{:.1}", i.vkbps as f64 / 1000.0).dec());
        ui.label(RichText::new(s).small().color(th().dim)).tip(t!("Giải mã khi xem trước: {}", a.player.hw()));
    }
}

// ---------------------------------------------------------------- xem trước
pub fn video_rect(area: Rect, w: u32, h: u32) -> Rect {
    let s = (area.width() / w as f32).min(area.height() / h as f32);
    Rect::from_center_size(area.center(), vec2(w as f32 * s, h as f32 * s))
}
fn preview(a: &mut App, ui: &mut Ui, area: Rect) {
    let resp = ui.interact(area, ui.id().with("xem"), Sense::click_and_drag());
    let Some(c) = a.pr.clip() else {
        ui.painter().text(area.center() - vec2(0.0, 14.0), Align2::CENTER_CENTER, t!("Kéo thả video vào đây, hoặc bấm để mở"), FontId::proportional(18.0), Color32::from_gray(0xd0));
        ui.painter().text(area.center() + vec2(0.0, 14.0), Align2::CENTER_CENTER, t!("File chat cùng tên sẽ được gợi ý để thêm cùng lúc"), FontId::proportional(13.0), Color32::from_gray(0x80));
        if resp.clicked() { a.pick(Pick::Video); }
        return;
    };
    let (vw, vh) = (c.info.w, c.info.h);
    let vr = video_rect(area.shrink(4.0), vw, vh);
    if let Some(p) = a.pic.clone() {
        let gl = a.gl.clone();
        ui.painter().add(egui::PaintCallback { rect: vr, callback: Arc::new(eframe::egui_glow::CallbackFn::new(move |_i, p2| { gl.lock().unwrap().paint(p2.gl(), &p); })) });
    } else if let Some(e) = a.player.error() {
        ui.painter().text(area.center(), Align2::CENTER_CENTER, e, FontId::proportional(14.0), Color32::from_rgb(0xff, 0x7f, 0x78));
    } else {
        ui.put(Rect::from_center_size(area.center(), Vec2::splat(30.0)), Spinner::new());
    }
    // chat
    let cut_here = c.cut_at(a.cur).is_some();
    let ppp = ui.ctx().pixels_per_point();
    let chats = c.chats.clone();
    let mut boxes = vec![];
    for (i, x) in chats.iter().enumerate() {
        let full = Rect::from_min_size(vr.min + vec2(x.x as f32 * vr.width(), x.y as f32 * vr.height()), vec2(x.w as f32 * vr.width(), x.h(vw as f64, vh as f64) as f32 * vr.height()));
        if !a.chatviews.contains_key(&x.path) {
            let cx = a.ctx.clone();
            a.chatviews.insert(x.path.clone(), ChatView::new(&x.path, x.bbox.is_none(), Arc::new(move || cx.request_repaint())));
        }
        let cv = &a.chatviews[&x.path];
        if let Some(b) = cv.take_bbox() { let p = x.path.clone(); for k in a.pr.clips.iter_mut() { for h in k.chats.iter_mut().filter(|h| h.path == p) { h.bbox = Some(b.unwrap_or([0.0, 0.0, 1.0, 1.0])); } } }
        if !x.on { continue; }
        // dựng ở đúng số điểm ảnh trên màn hình
        let (dw, dh) = (((full.width() * ppp).round() as usize).clamp(8, 4096), ((full.height() * ppp).round() as usize).clamp(8, 4096));
        // khi phát thì xin trước một khung, vì ảnh chat về tới màn hình chậm hơn hình một nhịp
        cv.request(a.cur - x.offset + if a.player.playing() { a.fus() as i64 } else { 0 }, dw, dh, x.opacity);
        let clip = ui.painter().with_clip_rect(vr);
        if let Some(e) = cv.error() { clip.text(full.center(), Align2::CENTER_CENTER, format!("Chat: {e}"), FontId::proportional(12.0), th().bad); }
        if let Some(s) = cv.shot() {
            let new = a.chat_tex.get(&x.path).map(|t| t.0 != s.ver).unwrap_or(true);
            if new {
                let im = ColorImage { size: [s.w, s.h], pixels: s.px.chunks_exact(4).map(|p| Color32::from_rgba_premultiplied(p[0], p[1], p[2], p[3])).collect() };
                match a.chat_tex.get_mut(&x.path) { Some(t) => { t.0 = s.ver; t.1.set(im, TextureOptions::LINEAR); } None => { let t = ui.ctx().load_texture("chat", im, TextureOptions::LINEAR); a.chat_tex.insert(x.path.clone(), (s.ver, t)); } }
            }
            let t = &a.chat_tex[&x.path].1;
            let (kx, ky) = (full.width() / s.dw as f32, full.height() / s.dh as f32);
            let r = Rect::from_min_size(full.min + vec2(s.x as f32 * kx, s.y as f32 * ky), vec2(s.w as f32 * kx, s.h as f32 * ky));
            clip.image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        let b = x.bbox.unwrap_or([0.0, 0.0, 1.0, 1.0]);
        let q = Rect::from_min_max(full.min + vec2(b[0] as f32 * full.width(), b[1] as f32 * full.height()), full.min + vec2(b[2] as f32 * full.width(), b[3] as f32 * full.height()));
        boxes.push((i, q, full));
    }
    if cut_here {
        ui.painter().rect_filled(vr, 0.0, Color32::from_rgba_unmultiplied(120, 0, 0, 60));
        let g = ui.painter().layout_no_wrap(t!("Đoạn này sẽ bị cắt").into(), FontId::proportional(13.0), Color32::WHITE);
        let r = Rect::from_min_size(vr.left_top() + vec2(10.0, 10.0), g.size() + vec2(16.0, 8.0));
        ui.painter().rect_filled(r, 6.0, th().cut);
        ui.painter().galley(r.min + vec2(8.0, 4.0), g, Color32::WHITE);
    }
    chat_handles(a, ui, vr, &boxes, &resp);
    resp.context_menu(|ui| {
        if ui.button(t!("Thêm chat…")).clicked() { ui.close_menu(); a.pick(Pick::Chat); }
        if ui.button(t!("Xuất video…")).clicked() { ui.close_menu(); a.open_export(); }
    });
}

fn chat_handles(a: &mut App, ui: &mut Ui, vr: Rect, boxes: &[(usize, Rect, Rect)], resp: &Response) {
    let ptr = ui.ctx().input(|i| i.pointer.hover_pos());
    let corners = |r: &Rect| [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()];
    let mut hot = None;
    if a.drag_chat.is_none() {
        if let Some(p) = ptr.filter(|p| resp.rect.contains(*p) && resp.hovered()) {
            for (i, q, _) in boxes.iter().rev() {
                if a.sel_chat == Some(*i) { if let Some(k) = corners(q).iter().position(|c| c.distance(p) < 11.0) { hot = Some((*i, k as u8 + 1)); break; } }
                if q.expand(2.0).contains(p) { hot = Some((*i, 0)); break; }
            }
        }
    }
    let cursor = |k: u8| match k { 0 => CursorIcon::Move, 1 | 3 => CursorIcon::ResizeNwSe, _ => CursorIcon::ResizeNeSw };
    if let Some((_, k)) = hot { ui.ctx().set_cursor_icon(cursor(k)); }
    if resp.clicked() { match hot { Some((i, _)) => { a.sel_chat = Some(i); a.side = Side::Chat; } None => a.sel_chat = None } }
    if resp.drag_started_by(PointerButton::Primary) {
        if let (Some((i, k)), Some(p)) = (hot, ui.ctx().input(|i| i.pointer.press_origin())) {
            a.push_undo();
            a.sel_chat = Some(i);
            a.side = Side::Chat;
            a.drag_chat = Some((k, a.pr.clip().unwrap().chats[i].clone(), p));
        }
    }
    let mut guides = vec![];
    if let (Some((k, orig, p0)), Some(p), Some(i)) = (a.drag_chat.clone(), ptr.or(resp.interact_pointer_pos()), a.sel_chat) {
        ui.ctx().set_cursor_icon(cursor(k));
        let info = a.pr.clip().unwrap().info.clone();
        let (vw, vh) = (info.w as f64, info.h as f64);
        let b = orig.bbox.unwrap_or([0.0, 0.0, 1.0, 1.0]);
        let mut n = orig.clone();
        let (dx, dy) = (((p.x - p0.x) / vr.width()) as f64, ((p.y - p0.y) / vr.height()) as f64);
        let oh = orig.h(vw, vh);
        if k == 0 {
            n.x += dx;
            n.y += dy;
            // hút vào mép và giữa hình
            if !ui.ctx().input(|i| i.modifiers.alt) {
                let (sx, sy) = (7.0 / vr.width() as f64, 7.0 / vr.height() as f64);
                for (e, g) in [(b[0], 0.0), (b[2], 1.0), ((b[0] + b[2]) / 2.0, 0.5)] { let v = n.x + e * n.w; if (v - g).abs() < sx { n.x += g - v; guides.push((true, g)); break; } }
                for (e, g) in [(b[1], 0.0), (b[3], 1.0), ((b[1] + b[3]) / 2.0, 0.5)] { let v = n.y + e * oh; if (v - g).abs() < sy { n.y += g - v; guides.push((false, g)); break; } }
            }
        } else {
            // giữ yên góc đối diện
            let (ax, ay) = match k { 1 => (b[2], b[3]), 2 => (b[0], b[3]), 3 => (b[0], b[1]), _ => (b[2], b[1]) };
            let (gx, gy) = match k { 1 => (-1.0, -1.0), 2 => (1.0, -1.0), 3 => (1.0, 1.0), _ => (-1.0, 1.0) };
            let (bw, bh) = ((b[2] - b[0]) * orig.w, (b[3] - b[1]) * oh);
            let s = (((bw + gx * dx) / bw + (bh + gy * dy) / bh) / 2.0).clamp(0.05, 20.0);
            n.w = (orig.w * s).clamp(0.03, 6.0);
            let s = n.w / orig.w;
            n.x = orig.x + ax * orig.w * (1.0 - s);
            n.y = orig.y + ay * oh * (1.0 - s);
        }
        if let Some(c) = a.pr.clip_mut().and_then(|c| c.chats.get_mut(i)) { *c = n.clone(); }
        if !ui.ctx().input(|i| i.pointer.primary_down()) { a.drag_chat = None; a.remember_place(i); }
    }
    for (v, g) in guides {
        let s = Stroke::new(1.0_f32, Color32::from_rgb(0x40, 0xd0, 0xff));
        if v { ui.painter().vline(vr.left() + g as f32 * vr.width(), vr.y_range(), s); } else { ui.painter().hline(vr.x_range(), vr.top() + g as f32 * vr.height(), s); }
    }
    for (i, q, _) in boxes {
        let sel = a.sel_chat == Some(*i) && a.side == Side::Chat;
        if sel || hot.map(|h| h.0 == *i).unwrap_or(false) {
            let q = q.intersect(resp.rect);
            ui.painter().rect_stroke(q, 0.0, Stroke::new(1.5_f32, Color32::from_rgb(0x40, 0xb0, 0xff)), StrokeKind::Middle);
            if sel { for c in corners(&q) { ui.painter().rect_filled(Rect::from_center_size(c, Vec2::splat(9.0)), 1.0, Color32::WHITE); ui.painter().rect_stroke(Rect::from_center_size(c, Vec2::splat(9.0)), 1.0, Stroke::new(1.5_f32, th().acc), StrokeKind::Middle); } }
        }
    }
}

// ---------------------------------------------------------------- dải phim
fn strip(a: &mut App, ui: &mut Ui, r: Rect) {
    let resp = ui.interact(r, ui.id().with("dai"), Sense::click());
    let Some(c) = a.pr.clip().cloned() else { return };
    if resp.hovered() {
        match crate::keys::wheel(a, ui.ctx()) {
            Some((Act::WheelZoom, d)) => if d > 0.0 && a.set.step > 0 { a.set.step -= 1; } else if d < 0.0 && a.set.step + 1 < STEPS.len() { a.set.step += 1; },
            // mỗi nấc đi một ảnh
            Some((_, d)) => { let s = STEPS[a.set.step.min(STEPS.len() - 1)].0 as f64; a.roll(-d as f64 * s.max(a.fus())); }
            None => {}
        }
    }
    let playing = a.playing();
    let fd = a.fus();
    let mut step = STEPS[a.set.step.min(STEPS.len() - 1)].0;
    if playing { step = step.max(1_000_000); }
    let tw = (72.0 * c.info.w as f32 / c.info.h as f32).clamp(40.0, 180.0) - 2.0;
    let n = ((r.width() / (tw + 2.0)) as i64 / 2).max(1);
    let (cur, dur) = (a.cur, c.dur());
    // khi phát: các ảnh đứng yên theo lưới, con trỏ chạy; khi dừng: ảnh giữa là khung đang xem
    let at = |k: i64| -> i64 {
        if step == 0 { return cur + (k as f64 * fd).round() as i64; }
        if k == 0 && !playing { return cur; }
        let g = if k < 0 { (cur + step - 1) / step + k } else { cur / step + k };
        let t = if playing { (cur / step + k) * step } else { g * step };
        t
    };
    let ks: Vec<(i64, i64)> = (-n..=n).map(|k| (k, at(k))).collect();
    let mut want: Vec<(i64, i64)> = ks.iter().copied().filter(|x| x.1 >= 0 && x.1 < dur - 1000).collect();
    want.sort_by_key(|x| x.0.abs());
    a.thumbs.want(want.iter().map(|x| x.1).collect(), if step == 0 { fd as i64 } else { step });
    let p = ui.painter().with_clip_rect(r);
    let y0 = r.top() + 6.0;
    // ảnh của video dọc hẹp hơn chữ giờ: chỉ ghi giờ cách vài ảnh để chữ không đè nhau
    let fps = a.fps();
    let lb = |t: i64| tc(t, fps)[if dur < 3_600_000_000 { 3 } else { 1 }..].to_string();
    let every = ((p.layout_no_wrap(lb(0), FontId::proportional(12.0), Color32::WHITE).size().x + 8.0) / (tw + 2.0)).ceil().max(1.0) as i64;
    for (k, t) in ks {
        let x = r.center().x + k as f32 * (tw + 2.0) - tw / 2.0;
        let q = Rect::from_min_size(pos2(x, y0), vec2(tw, 70.0));
        if t < 0 || t >= dur - 1000 { continue; }
        if let Some((key, th)) = a.thumbs.get(t) {
            let f = a.frame_no;
            let e = a.thumb_tex.entry(key).or_insert_with(|| (0, ui.ctx().load_texture("nho", ColorImage::example(), TextureOptions::LINEAR), f));
            if e.0 != th.ver { e.1.set(ColorImage::from_rgba_premultiplied([th.w, th.h], &th.px), TextureOptions::LINEAR); e.0 = th.ver; }
            e.2 = f;
            p.add(egui::epaint::RectShape::filled(q, TR, Color32::WHITE).with_texture(e.1.id(), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))));
        } else { p.rect_filled(q, TR, Color32::from_gray(0x22)); }
        let cut = c.cut_at(t).is_some();
        p.rect_filled(Rect::from_min_max(pos2(x - 1.0, r.top() + 1.0), pos2(x + tw + 1.0, r.top() + 3.5)), 0.0, if cut { th().cut } else { th().keep });
        if cut { p.rect_filled(q, TR, Color32::from_rgba_unmultiplied(150, 0, 0, 70)); }
        if let Some((s, e)) = c.selection() { if t >= s && t < e { p.rect_filled(q, TR, Color32::from_rgba_unmultiplied(40, 120, 255, 45)); } }
        if k == 0 { p.rect_stroke(q, TR, Stroke::new(1.5_f32, Color32::WHITE), StrokeKind::Middle); }
        if (if playing { cur / step + k } else { k }) % every == 0 { p.text(pos2(q.center().x, r.bottom() - 9.0), Align2::CENTER_CENTER, lb(t), FontId::proportional(12.0), if k == 0 { Color32::WHITE } else { Color32::from_gray(0x9a) }); }
    }
    if a.thumb_tex.len() > 160 { let f = a.frame_no; a.thumb_tex.retain(|_, v| v.2 + 3 >= f); }
    if resp.clicked() { if let Some(q) = resp.interact_pointer_pos() { let k = ((q.x - r.center().x) / (tw + 2.0)).round() as i64; let t = at(k); if t >= 0 && t < dur { a.go(t); } } }
    // chọn khoảng cách giữa hai ảnh
    let lab = t!("Mỗi ảnh: {}", tr(STEPS[a.set.step].1));
    let g = ui.painter().layout_no_wrap(lab, FontId::proportional(12.0), Color32::from_gray(0xe4));
    let q = Rect::from_min_size(pos2(r.right() - g.size().x - 52.0, y0 + 1.0), g.size() + vec2(50.0, 5.0));
    ui.painter().rect_filled(q, 6.0, Color32::from_black_alpha(200));
    ui.painter().galley(q.min + vec2(24.0, 2.0), g, Color32::WHITE);
    for (rx, d, s) in [(q.left() + 11.0, -1i32, "−"), (q.right() - 11.0, 1, "+")] {
        let b = Rect::from_center_size(pos2(rx, q.center().y), vec2(20.0, q.height()));
        let e = ui.interact(b, ui.id().with(("buoc", d)), Sense::click()).tip({ let w = hint(a, Act::WheelZoom); let s = if d < 0 { kt(a, Act::ThumbIn, t!("Ảnh dải phim gần nhau hơn")) } else { kt(a, Act::ThumbOut, t!("Ảnh dải phim xa nhau hơn")) }; if w.is_empty() { s } else { format!("{s}\n{}", t!("Hoặc {} trên dải phim", w)) } });
        ui.painter().text(b.center(), Align2::CENTER_CENTER, s, FontId::proportional(14.0), if e.hovered() { Color32::WHITE } else { Color32::from_gray(0xc0) });
        if e.clicked() { a.set.step = (a.set.step as i32 + d).clamp(0, STEPS.len() as i32 - 1) as usize; }
    }
}

// ---------------------------------------------------------------- thanh cắt và nút điều khiển
/// phần thêm vào khung điều khiển cho dải sóng âm
const WAVE: f32 = 40.0;
fn controls(a: &mut App, ui: &mut Ui) {
    let full = ui.available_rect_before_wrap();
    let bx = Rect::from_min_max(full.min, pos2(full.right(), full.bottom() - 34.0));
    ui.painter().rect(bx, rr(bx), th().card, Stroke::new(1.0_f32, th().line), StrokeKind::Inside);
    bar(a, ui, Rect::from_min_max(bx.min + vec2(12.0, 2.0), pos2(bx.right() - 12.0, bx.top() + 38.0 + WAVE)));
    let bx = Rect::from_min_max(bx.min + vec2(0.0, WAVE), bx.max);
    let has = a.pr.clip().is_some();
    let fps = a.fps();
    let cx = bx.center().x;
    let p = ui.painter().clone();
    // hàng giờ: đầu đoạn, con trỏ, cuối đoạn
    let y = bx.top() + 59.0;
    let sel = a.pr.clip().map(|c| (Some(c.marks().0), Some(c.marks().1), c.sel)).unwrap_or((None, None, (None, None)));
    let put = |ui: &mut Ui, r: Rect, ic: Ic, tip: &str| -> bool { ui.painter().rect(r, 6.0, th().btn, Stroke::new(1.0_f32, th().line), StrokeKind::Inside); ui.allocate_new_ui(UiBuilder::new().max_rect(r), |ui| ibtn(ui, ic, r.size(), false, has, tip).clicked() && has).inner };
    let b1 = Rect::from_center_size(pos2(cx - 140.0, y), vec2(40.0, 25.0));
    let b2 = Rect::from_center_size(pos2(cx + 140.0, y), vec2(40.0, 25.0));
    if put(ui, b1, Ic::MarkIn, &kt(a, Act::MarkIn, t!("Đánh dấu đầu đoạn"))) { a.mark(true); }
    if put(ui, b2, Ic::MarkOut, &kt(a, Act::MarkOut, t!("Đánh dấu cuối đoạn"))) { a.mark(false); }
    for (x, t, own, al) in [(b1.left() - 14.0, sel.0, sel.2.0.is_some(), Align2::RIGHT_CENTER), (b2.right() + 14.0, sel.1, sel.2.1.is_some(), Align2::LEFT_CENTER)] {
        let s = t.map(|t| tc(t, fps)).unwrap_or("--:--:--.--".into());
        let q = p.text(pos2(x, y), al, s, bfont(12.5), if own { th().ink } else if t.is_some() { th().dim } else { th().off });
        if let Some(t) = t { if ui.interact(q.expand(4.0), ui.id().with(("moc", al == Align2::LEFT_CENTER)), Sense::click()).tip(if al == Align2::LEFT_CENTER { kt(a, Act::GoOut, t!("Tới mốc này")) } else { kt(a, Act::GoIn, t!("Tới mốc này")) }).clicked() { a.seek(t, false); } }
    }
    let tr = Rect::from_center_size(pos2(cx, y), vec2(132.0, 27.0));
    let mut s = a.tc_edit.clone().unwrap_or_else(|| tc(a.cur, fps));
    let r = ui.put(tr, TextEdit::singleline(&mut s).font(bfont(17.0)).horizontal_align(Align::Center).vertical_align(Align::Center).interactive(has));
    if r.gained_focus() { a.tc_edit = Some(s.clone()); a.pause(); } else if r.has_focus() { a.tc_edit = Some(s.clone()); }
    if r.lost_focus() { if ui.input(|i| i.key_pressed(Key::Enter)) { if let Some(t) = parse_tc(&s, fps) { a.seek(t, false); } } a.tc_edit = None; }
    r.tip(t!("Bấm để gõ giờ rồi Enter"));
    // thanh lắc: kéo lệch càng xa thì tua càng nhanh
    let jy = bx.top() + 82.0;
    let jr = Rect::from_center_size(pos2(cx, jy), vec2(570.0f32.min(bx.width() - 40.0), 14.0));
    p.hline(jr.x_range(), jy, Stroke::new(3.0_f32, th().line2));
    let e = ui.interact(jr, ui.id().with("lac"), Sense::click_and_drag()).tip(t!("Kéo để nhích hình quanh chỗ đang xem"));
    if e.drag_started() && has { a.jog = Some((a.cur, 0.0)); }
    if let Some((c0, _)) = a.jog {
        if let Some(q) = e.interact_pointer_pos() {
            let v = ((q.x - cx) / (jr.width() / 2.0)).clamp(-1.0, 1.0);
            a.jog = Some((c0, v));
            // gần giữa: từng khung; ra mép: khoảng một phút
            let t = c0 + (v.signum() as f64 * ((v.abs() as f64 * 7.5).exp() - 1.0) * 33_333.0) as i64;
            if (t - a.cur).abs() as f64 > a.fus() * 0.6 { a.seek(t, true); }
        }
        if !ui.input(|i| i.pointer.primary_down()) { a.jog = None; let t = a.cur; a.seek(t, false); }
    }
    p.rect_filled(Rect::from_center_size(pos2(cx + a.jog.map(|j| j.1).unwrap_or(0.0) * jr.width() / 2.0, jy), vec2(26.0, 11.0)), 5.5, if has { th().acc } else { th().off });
    // nút điều khiển
    let ty = bx.top() + 110.0;
    let group = |ui: &mut Ui, x: f32, w: f32| { let r = Rect::from_center_size(pos2(x, ty), vec2(w, 33.0)); ui.painter().rect(r, 6.0, th().btn, Stroke::new(1.0_f32, th().line), StrokeKind::Inside); r };
    let bt = |ui: &mut Ui, x: f32, ic: Ic, round: bool, on: bool, tip: &str| { let s = if round { 38.0 } else { 33.0 }; let r = Rect::from_center_size(pos2(x, ty), vec2(if round { s } else { 40.0 }, s)); ui.allocate_new_ui(UiBuilder::new().max_rect(r), |ui| ibtn(ui, ic, r.size(), round, on, tip).clicked() && on).inner };
    group(ui, cx, 310.0);
    for (x, ic, tip, d) in [(-132.0, Ic::Rew2, t!("Lùi 1 phút"), Act::Back1m), (-88.0, Ic::Rew, t!("Lùi 5 giây"), Act::Back5s), (88.0, Ic::Fwd, t!("Tới 5 giây"), Act::Fwd5s), (132.0, Ic::Fwd2, t!("Tới 1 phút"), Act::Fwd1m)] { if bt(ui, cx + x, ic, false, has, &kt(a, d, tip)) { a.act(d); } }
    if bt(ui, cx - 45.0, Ic::Prev1, false, has, &kt(a, Act::Prev1, t!("Lùi 1 khung"))) { a.step(-1); }
    if bt(ui, cx + 45.0, Ic::Next1, false, has, &kt(a, Act::Next1, t!("Tới 1 khung"))) { a.step(1); }
    if bt(ui, cx, if a.playing() { Ic::Pause } else { Ic::Play }, true, has, &kt(a, Act::Play, t!("Phát / dừng"))) { a.toggle_play(); }
    group(ui, cx - 220.0, 90.0);
    if bt(ui, cx - 241.0, Ic::EdgeL, false, has, &kt(a, Act::EdgePrev, t!("Về mép cắt trước"))) { a.jump_edge(false); }
    if bt(ui, cx - 199.0, Ic::EdgeR, false, has, &kt(a, Act::EdgeNext, t!("Tới mép cắt sau"))) { a.jump_edge(true); }
    group(ui, cx + 220.0, 90.0);
    if bt(ui, cx + 199.0, Ic::Undo, false, !a.undo.is_empty(), &kt(a, Act::Undo, t!("Hoàn tác"))) { a.do_undo(true); }
    if bt(ui, cx + 241.0, Ic::Redo, false, !a.redo.is_empty(), &kt(a, Act::Redo, t!("Làm lại"))) { a.do_undo(false); }
    // hàng dưới
    let by = full.bottom() - 15.0;
    let v = Rect::from_center_size(pos2(full.left() + 16.0, by), vec2(26.0, 26.0));
    if ui.allocate_new_ui(UiBuilder::new().max_rect(v), |ui| { let (r, e) = ui.allocate_exact_size(v.size(), Sense::click()); icon(ui.painter(), r.shrink(4.0), if a.set.muted { Ic::Mute } else { Ic::Vol }, if e.hovered() { th().ink } else { th().dim }); e.tip(kt(a, Act::Mute, t!("Tắt / bật tiếng"))).clicked() }).inner { a.set.muted = !a.set.muted; }
    ui.allocate_new_ui(UiBuilder::new().max_rect(Rect::from_min_size(pos2(full.left() + 34.0, by - 10.0), vec2(78.0, 20.0))), |ui| { ui.spacing_mut().slider_width = 66.0; if ui.add(Slider::new(&mut a.set.volume, 0.0..=1.0).show_value(false)).tip(t!("Âm lượng khi xem trước, không ảnh hưởng file xuất")).changed() { a.set.muted = false; } });
    a.out.set_volume(if a.set.muted { 0.0 } else { a.set.volume * a.set.volume });
    let sp = a.speed;
    // bề ngang nút theo chữ, vì mỗi ngôn ngữ dài ngắn khác nhau
    let tw = |ui: &Ui, t: &str, f: FontFamily| ui.painter().layout_no_wrap(t.into(), FontId::new(13.5, f), th().ink).size().x;
    let tight = full.width() < 760.0;
    let (pad, m, gap) = if tight { (20.0, 0.0, 6.0) } else { (30.0, 150.0, 12.0) };
    let wd = [(tw(ui, t!("Cắt bỏ đoạn chọn"), FontFamily::Proportional) + pad).max(m), (tw(ui, t!("Chỉ giữ đoạn chọn"), FontFamily::Proportional) + pad).max(m), (tw(ui, t!("Xuất video"), FontFamily::Name("b".into())) + pad).max(if tight { 0.0 } else { 124.0 })];
    // cửa sổ hẹp thì dồn cả nhóm sang trái cho khỏi lấn ra ngoài
    let far = full.right() - 4.0 - wd[0] - wd[1] - wd[2] - 2.0 * gap;
    let need = full.left() + 222.0 + tw(ui, t!("Bỏ qua đoạn cắt"), FontFamily::Proportional) + 14.0;
    let spd = full.left() + 196.0;
    let mid = cx - 8.0 - wd[0];
    let x0 = if need <= far { mid.max(need) } else if spd <= far { mid.max(spd) } else { mid }.min(far);
    let room = x0 >= need;
    ui.allocate_new_ui(UiBuilder::new().max_rect(Rect::from_min_size(pos2(full.left() + 120.0, by - 15.0), vec2(300.0, 28.0))).layout(Layout::left_to_right(Align::Center)), |ui| {
        ui.spacing_mut().interact_size.y = 26.0;
        if x0 >= spd { ComboBox::from_id_salt("td").width(58.0).selected_text(format!("{}×", sp).dec()).show_ui(ui, |ui| for v in SPEEDS { ui.selectable_value(&mut a.speed, v, format!("{v}×").dec()); }).response.tip({ let k = [hint(a, Act::Slower), hint(a, Act::Faster)].into_iter().filter(|h| !h.is_empty()).collect::<Vec<_>>().join(", "); if k.is_empty() { t!("Tốc độ phát khi xem trước").to_string() } else { format!("{} ({k})", t!("Tốc độ phát khi xem trước")) } }); }
        if room && check(ui, true, &mut a.set.skip_cuts, t!("Bỏ qua đoạn cắt")).tip(t!("Khi phát thì nhảy qua các đoạn đã cắt")).changed() { a.replan(); }
    });
    if a.speed != sp { a.replan(); }
    let ok = a.pr.clip().and_then(|c| c.selection()).is_some();
    for (x, t, on, k, tip) in [(x0 + wd[0] / 2.0, t!("Cắt bỏ đoạn chọn"), ok, 0, kt(a, Act::Cut, t!("Bỏ đoạn nằm giữa hai điểm đánh dấu"))), (x0 + wd[0] + gap + wd[1] / 2.0, t!("Chỉ giữ đoạn chọn"), ok, 1, kt(a, Act::Trim, t!("Bỏ mọi thứ ngoài hai điểm đánh dấu"))), (x0 + wd[0] + wd[1] + 2.0 * gap + wd[2] / 2.0, t!("Xuất video"), has, 2, kt(a, Act::Export, t!("Chọn chỗ lưu, chất lượng rồi xuất video")))] {
        let r = Rect::from_center_size(pos2(x, by), vec2(wd[k], 29.0));
        let b = if k == 2 && on { Button::new(bold(t).color(Color32::WHITE)).fill(th().acc) } else { Button::new(t) };
        if ui.add_enabled_ui(on, |ui| ui.put(r, b)).inner.tip(tip).clicked() { match k { 0 => a.cut_selection(), 1 => a.trim_unselected(), _ => a.open_export() } }
    }
    if let Some(w) = a.wave.progress() { if full.right() - x0 - wd[0] - wd[1] - wd[2] - 2.0 * gap > 180.0 { p.text(pos2(full.right() - 4.0, by), Align2::RIGHT_CENTER, t!("Đang đọc sóng âm {}%", format!("{:.0}", w * 100.0)), FontId::proportional(11.0), th().dim); } }
}

/// Sóng âm thành một dải liền: phần nhạt là đỉnh, phần đậm là mức trung bình.
fn wave(a: &App, p: &Painter, r: Rect, c: &crate::project::Clip, z0: f64, z1: f64) {
    p.rect_filled(r, 6.0, th().btn);
    let n = r.width().floor().max(1.0) as usize;
    let dx = r.width() / n as f32;
    let (y, h) = (r.center().y, r.height() / 2.0 - 1.5);
    let mut m = Mesh::default();
    let sel = c.selection();
    for (i, v) in a.wave.columns(z0, z1, n).into_iter().enumerate() {
        let t = (z0 + (z1 - z0) * (i as f64 + 0.5) / n as f64) as i64;
        let col = if c.cuts.iter().any(|k| t >= k.0 && t < k.1) { th().cut } else if sel.map(|s| t >= s.0 && t < s.1).unwrap_or(false) { th().acc } else { th().acc2 };
        let x = r.left() + i as f32 * dx;
        let mut bar = |k: f32, col| m.add_colored_rect(Rect::from_min_max(pos2(x, y - k), pos2(x + dx, y + k)), col);
        match v {
            Some((top, mid)) => { bar((top as f32 / 255.0 * h).max(0.5), col.gamma_multiply(0.45)); bar(((mid as f32 / 255.0).powf(1.5) * h).max(0.5), col); }
            None => bar(0.5, th().off),
        }
    }
    p.add(Shape::mesh(m));
}
/// Ô xem trước ở chỗ con trỏ chuột, như trên YouTube: ảnh gần đúng hiện ngay, dừng chuột thì ra đúng khung.
fn peek(a: &mut App, ui: &Ui, us: i64, mx: f32, bar: Rect, tol: i64, note: &str) {
    let Some(c) = a.pr.clip() else { return };
    let (cut, asp) = (c.cut_at(us).is_some(), (c.info.w.max(1) as f32 / c.info.h.max(1) as f32).clamp(0.4, 3.0));
    a.peek.want(vec![us], 1_000_000);
    if let Some((k, t)) = a.peek.get(us).or_else(|| a.peek.near(us, tol)) {
        if a.peek_tex.as_ref().map(|x| (x.0, x.1) != (k, t.ver)).unwrap_or(true) {
            let img = ColorImage::from_rgba_premultiplied([t.w, t.h], &t.px);
            match &mut a.peek_tex { Some(x) => { x.2.set(img, TextureOptions::LINEAR); (x.0, x.1) = (k, t.ver); } n => *n = Some((k, t.ver, ui.ctx().load_texture("xem", img, TextureOptions::LINEAR))) }
        }
    }
    let ready = a.peek_tex.as_ref().map(|x| (x.0 - us).abs() <= tol).unwrap_or(false);
    let scr = ui.ctx().screen_rect();
    let h = (scr.height() * 0.19).clamp(110.0, 170.0);
    let sz = vec2(h * asp, h);
    let b = Rect::from_min_size(pos2((mx - sz.x / 2.0).clamp(scr.left() + 8.0, (scr.right() - sz.x - 8.0).max(scr.left() + 8.0)), bar.top() - sz.y - 38.0), sz);
    let pt = ui.ctx().layer_painter(LayerId::new(Order::Tooltip, Id::new("gio")));
    pt.rect_filled(b.expand(3.0), 9.0, Color32::BLACK);
    // chưa có ảnh ở chỗ này thì giữ ảnh vừa xem, làm tối đi
    if let Some((_, _, x)) = &a.peek_tex { pt.add(egui::epaint::RectShape::filled(b, 7.0, if ready { Color32::WHITE } else { Color32::from_gray(0x60) }).with_texture(x.id(), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)))); }
    pt.rect_stroke(b, 7.0, Stroke::new(2.0_f32, if cut { th().cut } else { Color32::WHITE }), StrokeKind::Outside);
    let g = pt.layout_no_wrap(if note.is_empty() { tc(us, a.fps()) } else { format!("{}  {note}", tc(us, a.fps())) }, bfont(13.0), Color32::WHITE);
    let (l, m) = (b.left().min(b.center().x - g.size().x / 2.0 - 7.0), b.right().max(b.center().x + g.size().x / 2.0 + 7.0));
    let q = Rect::from_center_size(pos2(mx.clamp(l + g.size().x / 2.0 + 7.0, (m - g.size().x / 2.0 - 7.0).max(l + g.size().x / 2.0 + 7.0)), bar.top() - 20.0), g.size() + vec2(14.0, 6.0));
    pt.rect(q, 6.0, Color32::from_black_alpha(235), Stroke::new(1.0_f32, th().line2), StrokeKind::Outside);
    pt.galley(q.min + vec2(7.0, 3.0), g, Color32::WHITE);
}
fn bar(a: &mut App, ui: &mut Ui, r: Rect) {
    let t = Rect::from_min_max(pos2(r.left(), r.top() + WAVE + 6.0), pos2(r.right(), r.top() + WAVE + 25.0));
    // sóng âm nằm ngay trên thanh xanh, cùng thang thời gian, dùng chung mọi thao tác chuột
    let wv = Rect::from_min_max(pos2(r.left(), r.top() + 6.0), pos2(r.right(), t.top() - 3.0));
    let zone = Rect::from_min_max(wv.min, t.max);
    let p = ui.painter().clone();
    let Some(c) = a.pr.clip().cloned() else { p.rect_filled(t, 6.0, th().hover); p.rect_filled(wv, 6.0, th().hover); return };
    let dur = c.dur() as f64;
    let (z0, z1) = a.zoom.unwrap_or((0.0, dur));
    let x = |v: i64| t.left() + ((v as f64 - z0) / (z1 - z0)) as f32 * t.width();
    let inv = |px: f32| z0 + ((px - t.left()) / t.width()) as f64 * (z1 - z0);
    let q = p.with_clip_rect(zone.expand2(vec2(7.0, 6.0)));
    wave(a, &p, wv, &c, z0, z1);
    q.rect_filled(t, 6.0, th().keep);
    // đoạn chọn vẽ dưới vết cắt, vì phần đã cắt nằm trong đoạn chọn vẫn bị bỏ
    if let Some((l, m)) = c.selection().map(|(s, e)| (x(s).max(t.left()), x(e).min(t.right()))).filter(|k| k.1 > k.0) { q.rect_filled(Rect::from_min_max(pos2(l, t.top()), pos2(m, t.bottom())), 0.0, Color32::from_rgba_unmultiplied(70, 130, 250, 215)); }
    for (i, k) in c.cuts.iter().enumerate() {
        let (l, m) = (x(k.0), x(k.1).max(x(k.0) + 1.5));
        if m < t.left() || l > t.right() { continue; }
        let (l, m) = (l.max(t.left()), m.min(t.right()));
        let s = Rect::from_min_max(pos2(l, t.top()), pos2(m, t.bottom()));
        q.rect_filled(s, 0.0, th().cut);
        if a.sel_cut == Some(i) { q.rect_stroke(s, 0.0, Stroke::new(1.5_f32, Color32::WHITE), StrokeKind::Inside); }
    }
    // vạch giờ
    let per = (z1 - z0) / (t.width() as f64 / 95.0);
    let tick = [1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0, 900.0, 1800.0, 3600.0].iter().map(|s| s * 1e6).find(|s| *s >= per).unwrap_or(7200e6);
    let mut v = (z0 / tick).ceil() * tick;
    while v <= z1 {
        let px = x(v as i64);
        p.vline(px, t.bottom()..=t.bottom() + 3.0, Stroke::new(1.0_f32, th().off));
        let half = 20.0;
        if px > t.left() + half && px < t.right() - half { p.text(pos2(px, t.bottom() + 3.0), Align2::CENTER_TOP, hms(v as i64), FontId::proportional(11.0), th().dim); }
        v += tick;
    }
    let resp = ui.interact(zone.expand2(vec2(4.0, 6.0)), ui.id().with("thanh"), Sense::click_and_drag());
    let ptr = ui.input(|i| i.pointer.hover_pos());
    // Hai mốc đánh dấu, nắm vào bất kỳ chỗ nào trên vạch cũng kéo được. Riêng cục trắng của con trỏ thì
    // luôn kéo con trỏ, để vừa đánh dấu xong vẫn kéo con trỏ đi tiếp mà không lôi theo mốc.
    let marks = [(0u8, c.marks().0), (1, c.marks().1)];
    let cx = x(a.cur);
    let h = Rect::from_center_size(pos2(cx, t.center().y), vec2(9.0, t.height() + 6.0));
    let hit = |m: Pos2| {
        if h.expand2(vec2(2.0, 0.0)).contains(m) || !zone.expand2(vec2(7.0, 6.0)).contains(m) { return None; }
        let off = |k: &(u8, i64)| (m.x - x(k.1) - if k.0 == 0 { 3.0 } else { -3.0 }).abs();
        marks.iter().min_by(|a, b| off(a).total_cmp(&off(b))).filter(|k| off(k) < 9.0).map(|k| k.0)
    };
    let id = ui.id().with("keo-ngoac");
    let mut grab: Option<u8> = ui.data(|d| d.get_temp(id));
    if resp.drag_started_by(PointerButton::Primary) {
        let from = ui.input(|i| i.pointer.press_origin());
        grab = from.and_then(hit);
        // hai mốc dính sát nhau thì kéo về bên nào là lấy mốc bên đó
        if let (Some(_), Some(o), Some(m)) = (grab, from, resp.interact_pointer_pos().filter(|_| (x(marks[1].1) - x(marks[0].1)).abs() < 12.0)) { grab = Some(if m.x < o.x { 0 } else { 1 }); }
        ui.data_mut(|d| match grab { Some(h) => { d.insert_temp(id, h); } None => { d.remove::<u8>(id); } });
    }
    let hover = if resp.dragged() { grab } else if resp.hovered() { ptr.and_then(hit) } else { None };
    if hover.is_some() { ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal); }
    for (k, m) in marks {
        let (px, d) = (x(m), if k == 0 { 1.0 } else { -1.0 });
        let on = hover == Some(k);
        let col = if on { th().warn } else { th().ink };
        let s = Stroke::new(if on { 3.0_f32 } else { 2.0 }, col);
        q.line_segment([pos2(px, wv.top() - 2.0), pos2(px, t.bottom() + 5.0)], s);
        q.line_segment([pos2(px, t.bottom() + 4.5), pos2(px + 6.0 * d, t.bottom() + 4.5)], s);
        // tay nắm ở đầu vạch, luôn quay vào trong đoạn chọn
        let g = Rect::from_two_pos(pos2(px - d, wv.top() - 4.0), pos2(px + 10.0 * d, wv.top() + 13.0));
        q.rect_filled(g, 3.0, col);
        for u in [-1.8, 1.8] { q.vline(g.center().x + u, g.top() + 5.0..=g.bottom() - 5.0, Stroke::new(1.2_f32, th().card)); }
    }
    // con trỏ
    q.vline(cx, wv.y_range(), Stroke::new(1.5_f32, th().ink));
    q.rect(h, 4.0, Color32::WHITE, Stroke::new(1.5_f32, if th().dark { th().bg } else { Color32::from_gray(0x50) }), StrokeKind::Middle);
    if let Some(m) = resp.interact_pointer_pos().filter(|_| resp.dragged_by(PointerButton::Primary) || resp.clicked()) {
        if resp.dragged_by(PointerButton::Primary) {
            // kéo quá mép khi đang phóng to thì khung nhìn trượt theo
            let over = (m.x - m.x.clamp(t.left(), t.right())).clamp(-60.0, 60.0) as f64 / 60.0;
            if let Some((s, e)) = a.zoom.filter(|_| over != 0.0) { let w = e - s; let s = (s + over * w * ui.input(|i| i.stable_dt).min(0.1) as f64).clamp(0.0, dur - w); a.zoom = Some((s, s + w)); ui.ctx().request_repaint(); }
            a.glide(inv(m.x.clamp(t.left(), t.right())).clamp(0.0, dur) as i64);
            if grab.is_some() {
                let f = a.fus() as i64;
                let v = if inv(m.x) >= dur - a.fus() { c.dur() } else if a.cur < f { 0 } else { a.cur };
                // mốc này không vượt qua mốc kia
                if let Some(k) = a.pr.clip_mut() { let (s, e) = k.marks(); if grab == Some(0) { k.sel.0 = Some(v.min(e - f).max(0)); } else { k.sel.1 = Some(v.max(s + f).min(c.dur())); } }
            }
        } else {
            let v = inv(m.x).clamp(0.0, dur) as i64;
            a.go(v);
            a.sel_cut = a.pr.clip().and_then(|c| c.cut_at(v));
            if a.sel_cut.is_some() { a.side = Side::Cuts; }
        }
    }
    if resp.drag_stopped_by(PointerButton::Primary) { ui.data_mut(|d| d.remove::<u8>(id)); a.snap = grab; a.land(); }
    // Lăn chuột: tiến, lùi; giữ thêm phím thì phóng to quanh chỗ chuột đang chỉ. Kéo chuột phải: trượt khung nhìn.
    let mut peeking = false;
    if let Some(m) = ptr.filter(|_| resp.hovered() || resp.dragged()) {
        match crate::keys::wheel(a, ui.ctx()).filter(|_| !resp.dragged()) {
            Some((Act::WheelZoom, d)) => {
                let f = inv(m.x).clamp(z0, z1);
                let w = ((z1 - z0) * 0.7f64.powf(d as f64)).clamp(5e6f64.min(dur), dur);
                let s = (f - (f - z0) / (z1 - z0) * w).clamp(0.0, dur - w);
                a.zoom = if w >= dur * 0.999 { None } else { Some((s, s + w)) };
            }
            Some((_, d)) => {
                // đang phóng to thì thanh thời gian trượt cùng con trỏ; con trỏ nằm ngoài khung nhìn thì chỉ trượt để xem
                let (was, by) = (a.cur, -d as f64 * (z1 - z0) / 50.0);
                let seen = (was as f64) >= z0 && (was as f64) <= z1;
                if seen { a.roll(by); }
                let by = if seen { (a.cur - was) as f64 } else { by };
                if a.zoom.is_some() { let s = (z0 + by).clamp(0.0, dur - (z1 - z0)); a.zoom = Some((s, s + z1 - z0)); }
            }
            None => {}
        }
        if resp.dragged_by(PointerButton::Secondary) { let dx = -(ui.input(|i| i.pointer.delta().x) / t.width()) as f64 * (z1 - z0); let s = (z0 + dx).clamp(0.0, dur - (z1 - z0)); if a.zoom.is_some() { a.zoom = Some((s, s + z1 - z0)); } }
        if resp.hovered() && !resp.dragged() {
            let note = match hover { Some(0) => t!("Kéo để dời mốc đầu"), Some(_) => t!("Kéo để dời mốc cuối"), None => "" };
            peek(a, ui, inv(m.x).clamp(0.0, dur) as i64, m.x, zone, ((z1 - z0) / t.width() as f64 * 14.0) as i64, note);
            peeking = true;
        }
    }
    if !peeking { a.peek.want(vec![], 0); }
    if let Some((z0, z1)) = a.zoom {
        // khung nhìn hiện tại so với cả video
        let y = r.top() + 0.5;
        p.hline(t.x_range(), y, Stroke::new(1.5_f32, th().line2));
        let f = |v: f64| t.left() + (v / dur) as f32 * t.width();
        p.hline(f(z0)..=f(z1).max(f(z0) + 4.0), y, Stroke::new(2.5_f32, th().acc));
        // con trỏ chạy hoặc nhảy ra ngoài (phát, phím tắt, nút tua) thì khung nhìn đi theo
        let c = a.cur as f64;
        if !resp.dragged() && (a.player.playing() || a.cur != a.view_at) && (c < z0 || c > z1) { let w = z1 - z0; let s = (c - w * if a.player.playing() { 0.05 } else { 0.5 }).clamp(0.0, dur - w); a.zoom = Some((s, s + w)); }
    }
    a.view_at = a.cur;
}
