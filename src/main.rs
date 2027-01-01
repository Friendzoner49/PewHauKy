#![cfg_attr(windows, windows_subsystem = "windows")]
#[macro_use]
mod lang; mod lang_table;
mod app; mod audio; mod bomay; mod chat; mod chatview; mod compose; mod dialogs; mod encoder; mod export; mod ff; mod gl; mod keys; mod mau; mod nhatky; mod noi; mod player; mod project; mod queue; mod taskbar; mod theme; mod thumbs; mod tt; mod update; mod util; mod view; mod wave;

fn main() {
    ff::quiet();
    let a: Vec<String> = std::env::args().collect();
    if let Ok(l) = std::env::var("PEW_LANG") { if !l.is_empty() { lang::set(&l); } }
    match a.get(1).map(|s| s.as_str()) {
        Some("--export") if a.len() > 2 => {
            nhatky::catch(&format!("export{}", a.get(4).map(|s| format!(" #{s}")).unwrap_or_default()));
            // app chính sập hay bị tắt thì ống stdin đóng lại: dừng theo, không chạy mồ côi
            if a.get(3).map(|s| s == "--theo-app").unwrap_or(false) {
                std::thread::spawn(|| { use std::io::Read; let mut b = [0u8; 16]; while matches!(std::io::stdin().read(&mut b), Ok(n) if n > 0) {} std::process::exit(9); });
            }
            util::keep_awake(); std::process::exit(export::cli(&a[2]))
        }
        Some("--probe") => { nhatky::catch("gpu check"); println!("{}", serde_json::to_string(&encoder::probe_hardware(a.get(2).map(|s| s.as_str()))).unwrap()); return; }
        Some("--info") => { for f in &a[2..] { println!("{}", serde_json::to_string(&project::probe(f)).unwrap()); } return; }
        // thử phần ghi log khi app sập
        Some("--thu-sap") => { nhatky::catch("crash test"); unsafe { std::ptr::write_volatile(std::hint::black_box(8usize) as *mut u32, 1) } return; }
        Some("--seek-test") if a.len() > 2 => {
            // đo thời gian tua ngẫu nhiên trên file dài
            let t0 = std::time::Instant::now();
            let mut r = ff::VideoReader::open(&a[2], ff::best_hw(), 0).unwrap();
            println!("mo {:.0} ms, giai ma {}", t0.elapsed().as_secs_f64() * 1e3, r.hw().name());
            let d = project::probe(&a[2]).unwrap().dur;
            let (mut v, mut x) = (vec![], 12345i64);
            for _ in 0..30 {
                x = (x * 1103515245 + 12345) & 0x7fffffff;
                let t = (d as i128 * x as i128 / 0x7fffffff) as i64;
                let s = std::time::Instant::now();
                r.seek_exact(t, |_, _, _| true).unwrap();
                v.push(s.elapsed().as_secs_f64() * 1e3);
            }
            v.sort_by(f64::total_cmp);
            println!("tua: giua {:.0} ms, cham nhat {:.0} ms", v[15], v[29]);
            return;
        }
        _ => {}
    }
    nhatky::catch("app");
    app::Settings::load();
    nhatky::begin();
    let files = a[1..].iter().map(std::path::PathBuf::from).filter(|p| p.is_file()).collect();
    let mut vp = eframe::egui::ViewportBuilder::default().with_title("PewHauKy").with_inner_size([1500.0, 900.0]).with_min_inner_size([980.0, 640.0]).with_maximized(true).with_drag_and_drop(true);
    if let Ok(i) = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")) { vp = vp.with_icon(i); }
    let o = eframe::NativeOptions { viewport: vp, renderer: eframe::Renderer::Glow, persist_window: false, ..Default::default() };
    if let Err(e) = eframe::run_native("PewHauKy", o, Box::new(move |cc| Ok(Box::new(app::App::new(cc, files))))) {
        util::log(&format!("Cannot open the window: {e}"));
        rfd::MessageDialog::new().set_title("PewHauKy").set_description(t!("Không mở được cửa sổ app: {}\nHãy cập nhật driver card đồ họa rồi mở lại.", e)).show();
    }
    // cửa sổ đã đóng hẳn: thay file nếu có bản mới tải sẵn
    if update::on_exit() { update::reopen(); }
}
