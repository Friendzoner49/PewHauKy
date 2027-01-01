//! Đọc video chat trong suốt. File do ChatOverlay xuất cho nhiều khung trùng dùng chung một chỗ dữ liệu,
//! nên khung nào trùng chỗ với khung trước thì khỏi đọc và giải mã lại.
use crate::ff::*;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::sync::Arc;

/// khóa nhận diện nội dung một khung chat
pub type Key = (i64, i64);

pub struct ChatIndex {
    input: Input,
    pub idx: usize,
    n: usize,
    /// mọi khung độc lập và có mục lục: nhảy thẳng tới dữ liệu
    pub direct: bool,
    pub dur: i64,
    fus: i64,
    pub turn: crate::mau::Turn,
}
unsafe impl Send for ChatIndex {}
impl ChatIndex {
    pub fn open(path: &str) -> R<ChatIndex> {
        let input = Input::open(path)?;
        let idx = input.best(AVMediaType::AVMEDIA_TYPE_VIDEO).ok_or(t!("File chat không có hình"))?;
        input.only(idx);
        let n = input.index_len(idx);
        let (id, name, dur, fr) = unsafe {
            let s = input.stream(idx);
            let d = if (*s).duration != NOPTS { rescale((*s).duration, (*s).time_base, US) } else { input.duration_us() };
            ((*input.par(idx)).codec_id, std::ffi::CStr::from_ptr((*(*input.ctx).iformat).name).to_string_lossy().into_owned(), d, (*s).avg_frame_rate)
        };
        let intra = [AVCodecID::AV_CODEC_ID_PRORES, AVCodecID::AV_CODEC_ID_FFV1, AVCodecID::AV_CODEC_ID_PNG, AVCodecID::AV_CODEC_ID_QTRLE].contains(&id);
        let direct = intra && name.contains("mov") && n > 0
            && (id == AVCodecID::AV_CODEC_ID_PRORES || (0..n).step_by((n / 5000).max(1)).all(|i| input.index(idx, i).map(|e| e.key).unwrap_or(false)));
        let fus = if fr.num > 0 { 1_000_000 * fr.den as i64 / fr.num as i64 } else { 33_333 };
        let turn = crate::mau::turn_of(&input, idx);
        Ok(ChatIndex { input, idx, n, direct, dur, fus, turn })
    }
    /// khung chat đang hiện tại thời điểm us của file chat
    pub fn at(&self, us: i64) -> Option<Key> {
        if us < -500 || us >= self.dur + self.fus / 2 { return None; }
        if !self.direct { return Some((us.max(0) / self.fus.max(1), -1)); }
        let ts = rescale(us.max(0) + 500 + self.input.start_us(), US, self.input.tb(self.idx));
        let i = self.input.index_at(self.idx, ts).unwrap_or(0).min(self.n - 1);
        self.input.index(self.idx, i).map(|e| (e.pos, e.size))
    }
    pub fn decoder(&self, path: &str, threads: i32) -> R<ChatDecoder> {
        if self.direct {
            let dec = Decoder::open(self.input.par(self.idx), self.input.tb(self.idx), Hw::None, threads, true)?;
            Ok(ChatDecoder::Direct { f: File::open(path).map_err(|e| t!("Không mở được file chat: {}", e))?, dec, buf: vec![] })
        } else {
            Ok(ChatDecoder::Seq { r: VideoReader::open(path, Hw::None, threads)?, fus: self.fus, last: None })
        }
    }
}

pub enum ChatDecoder {
    Direct { f: File, dec: Decoder, buf: Vec<u8> },
    Seq { r: VideoReader, fus: i64, last: Option<Arc<Frame>> },
}
impl ChatDecoder {
    pub fn get(&mut self, k: Key) -> R<Arc<Frame>> {
        match self {
            ChatDecoder::Direct { f, dec, buf } => {
                if k.1 <= 0 || k.1 > 512 << 20 { return Err(t!("Mục lục file chat bị hỏng").into()); }
                buf.resize(k.1 as usize, 0);
                f.seek(SeekFrom::Start(k.0 as u64)).and_then(|_| f.read_exact(buf)).map_err(|e| t!("Đọc file chat: {}", e))?;
                let p = Packet::from_bytes(buf)?;
                unsafe { (*p.0).flags |= AV_PKT_FLAG_KEY as i32 };
                for _ in 0..2 {
                    chk(dec.send(Some(&p)), t!("giải mã khung chat"))?;
                    match dec.recv() {
                        Ok(fr) => return Ok(Arc::new(fr)),
                        Err(EAGAIN) => continue,
                        Err(e) => return Err(t!("giải mã khung chat: {}", err(e))),
                    }
                }
                Err(t!("giải mã khung chat: không ra hình").into())
            }
            ChatDecoder::Seq { r, fus, last } => {
                let us = k.0 * *fus + *fus / 2;
                match r.seek_exact(us, |_, _, _| true)? {
                    Some((_, f)) => { let f = Arc::new(f); *last = Some(f.clone()); Ok(f) }
                    None => last.clone().ok_or_else(|| t!("file chat hết sớm").into()),
                }
            }
        }
    }
}

/// Vùng có chữ, gộp từ nhiều thời điểm rải đều (tỉ lệ khung chat).
pub fn scan_bbox(path: &str, stop: &dyn Fn() -> bool) -> R<Option<[f64; 4]>> {
    let ix = ChatIndex::open(path)?;
    let mut d = ix.decoder(path, 0)?;
    let mut sc = Scaler::new();
    let mut bb: Option<[f64; 4]> = None;
    let n = if ix.direct { 40 } else { 8 };
    for i in 0..n {
        if stop() { break; }
        let Some(k) = ix.at(ix.dur * (2 * i + 1) / (2 * n)) else { continue };
        let Ok(f) = d.get(k) else { continue };
        let r = crate::compose::frame_to_rgba(&f, &mut sc, true)?.turned(ix.turn);
        if let Some(b) = r.bbox() {
            let b = [b[0] as f64 / r.w as f64, b[1] as f64 / r.h as f64, b[2] as f64 / r.w as f64, b[3] as f64 / r.h as f64];
            bb = Some(match bb { None => b, Some(o) => [o[0].min(b[0]), o[1].min(b[1]), o[2].max(b[2]), o[3].max(b[3])] });
        }
    }
    Ok(bb)
}
