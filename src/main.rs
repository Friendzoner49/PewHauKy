// PewPew Tracker: quản lý tiến độ cắt talkshow theo ngày. Không tải video, không xoá tệp.
// Từ 0.3.0: tải phụ đề cho PewHauKy, thay tiêu đề và mô tả trên YouTube khi bạn bấm (link.rs, captions.rs, publish.rs).
#![cfg_attr(windows, windows_subsystem = "windows")]

mod captions;
mod auto;
mod capm;
mod disk;
mod link;
mod publish;
mod server;
mod store;
mod ui;
mod update;
mod util;
mod web;
mod youtube;
mod ytdl;

use std::path::PathBuf;
use std::sync::OnceLock;

pub struct Config {
    pub exe_dir: PathBuf,
    pub token: String,
}

static CONFIG: OnceLock<Config> = OnceLock::new();

pub fn config() -> &'static Config {
    CONFIG.get().expect("config")
}

fn main() {
    util::init_log();
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));
    let _ = CONFIG.set(Config { exe_dir, token: util::random_token() });
    store::load();
    let addr = server::start();
    let url = format!("http://{}/?t={}", addr, config().token);
    // không ghi mã của cửa sổ vào nhật ký: có mã đó là gọi được mọi lệnh của app
    util::log(&format!("listening http://{addr}/"));
    link::start(addr.port());
    youtube::sync_on_start();
    update::cleanup_old();
    ui::run(&url);
    shutdown();
}

pub fn shutdown() {
    link::stop();
    ytdl::cancel();
    store::flush();
    update::install_on_exit(); // bản mới đã tải sẵn thì cài lúc đóng app, lần mở sau là bản mới
}
