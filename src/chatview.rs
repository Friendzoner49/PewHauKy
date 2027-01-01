//! Khung chat trong ô xem trước: một luồng riêng cho mỗi file chat, luôn dựng khung mới nhất được yêu cầu.
use crate::chat::*;
use crate::compose::*;
use crate::ff::*;
use std::sync::{Arc, Condvar, Mutex};

#[derive(Clone)]
pub struct Shot { pub ver: u64, pub key: Key, pub dw: usize, pub dh: usize, /// vị trí trong khung chat đã đổi cỡ
    pub x: i32, pub y: i32, pub w: usize, pub h: usize, pub px: Arc<Vec<u8>> }
#[derive(Default)]
struct St { req: Option<(i64, usize, usize, f32)>, shot: Option<Shot>, empty: bool, err: Option<String>, quit: bool, bbox: Option<[f64; 4]>, bbox_done: bool }
struct Sh { m: Mutex<St>, cv: Condvar, wake: Arc<dyn Fn() + Send + Sync> }
pub struct ChatView { s: Arc<Sh>, pub path: String }
impl ChatView {
    pub fn new(path: &str, want_bbox: bool, wake: Arc<dyn Fn() + Send + Sync>) -> ChatView {
        let s = Arc::new(Sh { m: Default::default(), cv: Condvar::new(), wake });
        let (a, p) = (s.clone(), path.to_string());
        std::thread::Builder::new().name("chat".into()).spawn(move || {
            if let Err(e) = run(&a, &p) { crate::nhatky::log(&format!("Chat preview error: {p}: {e}")); a.m.lock().unwrap().err = Some(e); (a.wake)(); }
        }).unwrap();
        if want_bbox {
            let (a, p) = (s.clone(), path.to_string());
            std::thread::spawn(move || {
                let r = scan_bbox(&p, &|| a.m.lock().unwrap().quit).unwrap_or(None);
                let mut g = a.m.lock().unwrap();
                g.bbox = r;
                g.bbox_done = true;
                drop(g);
                (a.wake)();
            });
        }
        ChatView { s, path: path.into() }
    }
    pub fn request(&self, us: i64, dw: usize, dh: usize, op: f32) {
        let mut g = self.s.m.lock().unwrap();
        g.req = Some((us, dw, dh, op));
        self.s.cv.notify_all();
    }
    pub fn shot(&self) -> Option<Shot> { let g = self.s.m.lock().unwrap(); if g.empty { None } else { g.shot.clone() } }
    pub fn error(&self) -> Option<String> { self.s.m.lock().unwrap().err.clone() }
    pub fn take_bbox(&self) -> Option<Option<[f64; 4]>> { let mut g = self.s.m.lock().unwrap(); if g.bbox_done { g.bbox_done = false; Some(g.bbox) } else { None } }
}
impl Drop for ChatView { fn drop(&mut self) { self.s.m.lock().unwrap().quit = true; self.s.cv.notify_all(); } }

fn run(s: &Sh, path: &str) -> R<()> {
    let ix = ChatIndex::open(path)?;
    let mut dec = ix.decoder(path, 0)?;
    let mut sc = Scaler::new();
    let mut have: Option<(Key, Rgba)> = None;
    let mut last: Option<(Option<Key>, usize, usize, u32)> = None;
    let mut ver = 0;
    loop {
        let (us, dw, dh, op) = {
            let mut g = s.m.lock().unwrap();
            loop {
                if g.quit { return Ok(()); }
                if let Some(r) = g.req.take() { break r; }
                g = s.cv.wait(g).unwrap();
            }
        };
        let key = ix.at(us);
        let sig = (key, dw, dh, op.to_bits());
        if last == Some(sig) { continue; }
        let mut placed = None;
        if let Some(k) = key {
            if have.as_ref().map(|h| h.0 != k).unwrap_or(true) {
                match dec.get(k).and_then(|f| frame_to_rgba(&f, &mut sc, true)).map(|r| r.turned(ix.turn)) {
                    Ok(r) => have = Some((k, r)),
                    Err(e) => { s.m.lock().unwrap().err = Some(e); continue; }
                }
            }
            placed = place(&have.as_ref().unwrap().1, 0, 0, dw, dh, dw, dh, op, true).map(|p| (k, p));
        }
        last = Some(sig);
        ver += 1;
        let mut g = s.m.lock().unwrap();
        g.err = None;
        match placed {
            Some((k, p)) => {
                let px: Vec<u8> = p.px.iter().flat_map(|c| [(c[0] + 0.5) as u8, (c[1] + 0.5) as u8, (c[2] + 0.5) as u8, (c[3] + 0.5) as u8]).collect();
                g.shot = Some(Shot { ver, key: k, dw, dh, x: p.x, y: p.y, w: p.w, h: p.h, px: Arc::new(px) });
                g.empty = false;
            }
            None => g.empty = true,
        }
        drop(g);
        (s.wake)();
    }
}
