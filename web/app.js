// PewPew Tracker 0.2.23 – giao diện. App chỉ hiện link và trạng thái, không tải video, không xoá tệp.
"use strict";
const TOKEN = new URLSearchParams(location.search).get("t") || "";
// Màu sáng hoặc tối: theo Windows (mặc định), hoặc chọn cố định trong Cài đặt
const THEME_MQ = window.matchMedia ? window.matchMedia("(prefers-color-scheme: light)") : null;
function applyTheme() {
  const t = localStorage.getItem("ppt-theme") || "auto";
  const light = t === "light" || (t === "auto" && THEME_MQ && THEME_MQ.matches);
  document.documentElement.dataset.theme = light ? "light" : "dark";
}
applyTheme();
if (THEME_MQ && THEME_MQ.addEventListener) THEME_MQ.addEventListener("change", applyTheme);
const $ = (s) => document.querySelector(s);
const esc = (s) => String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));

async function api(path, body) {
  const r = await fetch(path + (path.includes("?") ? "&" : "?") + "t=" + TOKEN, body === undefined ? {} : {
    method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body),
  });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(j.error || "Lỗi " + r.status);
  return j;
}

function toast(msg, ms = 2400) {
  const t = $("#toast");
  t.textContent = msg;
  t.classList.remove("hidden");
  clearTimeout(toast._t);
  toast._t = setTimeout(() => t.classList.add("hidden"), ms);
}

// ---------- ngày tháng, định dạng ----------
const PPG_URL = "https://www.youtube.com/@PewPewGame/streams";
const PLACEHOLDER_T = /^\s*(NA|\[(private|deleted|unlisted)[^\]]*\])\s*$/i; // tiêu đề giả của video không xem được
const NOT_MINE = /Thầy Hữu Giang|Thăng Long/i; // video trên kênh của bạn nhưng không phải PewPew
// 0.3.2: video ngắn (short, bản tóm tắt) không phải clip cắt từ một buổi live: không đem đi ghép
const isShort = (c) => { const d = durSec(c.dur); return (d > 0 && d <= 180) || /^\s*\[?\s*tóm tắt|#shorts?\b/i.test(c.title || ""); };
const MIN_SEC = 1200; // buổi live ngắn hơn 20 phút thì không tính
const DEFAULTS = {
  budgetGB: 150, gbPerHour: 2, anchorId: "",
  sources: ["https://www.youtube.com/@PewPew/streams", PPG_URL], srcFolder: "", outFolder: "", ytdlp: "",
  channelUrl: "https://www.youtube.com/@Fanpewpew/videos",
  vpnRefId: "9WFoQ7NJO28", // video bị chặn theo vùng, dùng để kiểm tra VPN
};
// Non-Talkshow (đăng thứ 3, thứ 5): PewPew Show cũ, buổi IRL, livestream bán hàng. Bên trong vẫn nhận ra từng kiểu để xếp thứ tự.
const SHOW_RE = /pew\s*pew\s*show/i;
const IRL_RE = /\birl\b|đi cùng pew|travel with pew|hanging out with pew|wandering|camping|fly ?cam|multi-?cam|cafe shopping|shopping for/i;
const SALE_RE = /tạp h[oó]a pew|megalive|chốt (đơn|deal)|brand day/i;
const NOT_SP = /gear update|building pcs/i;
const SP_NAME = { non: "Non-Talkshow" };
const NON = "Non-Talkshow";
const SLOT_DAYS = [2, 4]; // thứ 3 và thứ 5
function spType(title) {
  if (!title || NOT_SP.test(title)) return null;
  if (SALE_RE.test(title)) return "sale";
  if (IRL_RE.test(title)) return "irl";
  return null;
}
// loại video trên kênh của bạn, đọc từ tiêu đề "[Pewpew] Reup IRL 12/5/2026 - ..."
function clipType(t) {
  t = t || "";
  if (SHOW_RE.test(t)) return "show";
  const m = /Reup\s+(.*?)\s*\d{1,2}[\/-]\d{1,2}(?:\/\d{4})?(?!\d)/i.exec(t);
  const k = m ? m[1] : "";
  if (/IRL/i.test(k)) return "irl";
  if (/^Livestream$/i.test(k) && /tạp h[oó]a|bán hàng|(?<!no )brand|coolmate|test sản phẩm|chốt (đơn|deal)/i.test(t)) return "sale";
  return null;
}
const WD = ["CN", "T2", "T3", "T4", "T5", "T6", "T7"];
const TITLE_DATE = /(?<!\d)(\d{1,2})\/(\d{1,2})\/(\d{4})(?!\d)/;
function iso(y, m, d) {
  if (y < 2010 || y > 2035 || m < 1 || m > 12 || d < 1 || d > 31) return null;
  const dt = new Date(Date.UTC(y, m - 1, d));
  if (dt.getUTCMonth() !== m - 1) return null;
  return dt.toISOString().slice(0, 10);
}
function titleDate(t) { const m = TITLE_DATE.exec(t || ""); return m ? iso(+m[3], +m[2], +m[1]) : null; }
const vnDate = (ts) => new Date((ts + 7 * 3600) * 1000).toISOString().slice(0, 10); // giờ Việt Nam
const fmtDate = (d) => { const [y, m, dd] = d.split("-"); return `${+dd}/${+m}/${y}`; };
const weekday = (d) => WD[new Date(d + "T00:00:00Z").getUTCDay()];
function durSec(v) {
  if (typeof v === "number") return v;
  if (!v) return 0;
  return String(v).split(":").reduce((a, x) => a * 60 + (+x || 0), 0);
}
function fmtDur(s) {
  s = Math.round(s || 0);
  if (!s) return "";
  const h = Math.floor(s / 3600), m = Math.floor((s % 3600) / 60);
  return h ? `${h}h${String(m).padStart(2, "0")}` : `${m} phút`;
}
function fmtGB(bytes) {
  if (bytes == null) return "?";
  const gb = bytes / 1e9;
  return gb >= 100 ? gb.toFixed(0) + " GB" : gb >= 1 ? gb.toFixed(1) + " GB" : Math.max(0, bytes / 1e6).toFixed(0) + " MB";
}
const watch = (id) => "https://www.youtube.com/watch?v=" + id;
function parseId(s) {
  s = (s || "").trim();
  if (/^[A-Za-z0-9_-]{11}$/.test(s)) return s;
  const m = /(?:[?&]v=|youtu\.be\/|\/live\/|\/shorts\/)([A-Za-z0-9_-]{11})/.exec(s);
  return m ? m[1] : null;
}
function ago(sec) {
  if (!sec) return "chưa có";
  const d = new Date(sec * 1000);
  return `${d.getDate()}/${d.getMonth() + 1} ${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
}

// ---------- trạng thái ----------
let SEED = null, ST = null, JOB = { state: "idle" };
const SCAN = { src: null, out: null };
let M = null;
const UI = { q: "", qRaw: "", limit: 60, afterLimit: 60, afterAll: false, spLimit: 10, spDoneOpen: false, needLimit: 20 };

function settings() {
  const s = Object.assign({}, DEFAULTS, ST.settings || {});
  if (!s.srcFolder && s.folder) s.srcFolder = s.folder; // bản 0.1 chỉ có một thư mục
  if (!s.anchorId) s.anchorId = SEED.anchor.id;
  // bản 0.2.2: thêm kênh PewPewGame vào nguồn một lần (nếu bạn xoá đi thì thôi)
  if (!s.ppgAdded && !s.sources.some((u) => /pewpewgame/i.test(u))) s.sources = [...s.sources, PPG_URL];
  return s;
}

// Ngày (giờ VN) của một stream, chỉ khi đã lấy được giờ phát thật.
function exactDate(s) {
  if (s.rts) return vnDate(s.rts);
  if (s.ts) return vnDate(s.ts);
  if (s.ud && /^\d{8}$/.test(s.ud)) return iso(+s.ud.slice(0, 4), +s.ud.slice(4, 6), +s.ud.slice(6, 8));
  return null;
}
// Ngày dùng để xếp hàng đợi: giờ thật nếu có, không thì ngày từ file dữ liệu đã nhập.
const dateOf = (s) => exactDate(s) || s.idate || null;
const isApprox = (s) => !exactDate(s) && !!s.idate && s.ik !== "title" && s.ik !== "match";

// Link mở bằng nút Mở là link đầu tiên. File dữ liệu cũ (v1 đến v5) xếp bản dài nhất lên đầu, nên Tập 1 mở nhầm
// "Talkshow 42" của kênh PEWPEW (đăng 17/8/2017, không phải bản PewPew Show). Đưa các link đó xuống cuối.
const NOT_SHOW_COPY = new Set(["JOEwh0ci_io"]);
function orderLinks(ls) {
  const bad = (l) => NOT_SHOW_COPY.has(l.id) || /^PEWPEW\s+"?Talkshow\s*\d/i.test(l.ch || "");
  const tag = (l) => (NOT_SHOW_COPY.has(l.id) ? { ...l, note: "Talkshow 42 của kênh PEWPEW, đăng 17/8/2017: không phải bản PewPew Show" + (l.note ? "; " + l.note : "") } : l);
  return [...ls.filter((l) => !bad(l)), ...ls.filter(bad).map(tag)];
}
// Các tập từ kênh khác: lấy từ file dữ liệu đã nhập, nếu chưa nhập thì dùng dữ liệu có sẵn.
function episodes() {
  if (!Array.isArray(ST.extra) || !ST.extra.length) return SEED.md.map((e) => ({ ...e, show: "The PewPew Show", links: orderLinks((e.links || []).map((l) => ({ ...l, ch: l.label || "" }))) }));
  return ST.extra.map((e) => ({
    show: e.show || "", label: e.label || e.show || "", guest: e.guest || "", date: e.date || null, approx: !!e.approx, dateNote: e.dateNote || "",
    links: orderLinks((e.links || []).map((l) => ({ id: l.id, label: [l.min ? `${Math.round(l.min)}′` : "", l.channel || ""].filter(Boolean).join(" · "), min: l.min || 0, note: l.note || "", ch: l.channel || "" }))),
  }));
}

function build() {
  const cfg = settings();
  const streams = ST.streams || {};
  const marks = ST.marks || {};

  // video bạn đã làm
  const clips = (ST.myClips && ST.myClips.length ? ST.myClips : SEED.playlist).map((c, i) => ({ ...c, idx: i + 1, date: titleDate(c.title) }));
  // video trên kênh của bạn mà không có trong danh sách phát cũng tính là đã làm
  const inPl = new Set(clips.map((c) => c.id));
  // video trong danh sách phát cũng có trên kênh: lấy ngày hẹn giờ, ngày đăng và tiêu đề thật từ kênh
  // (yt-dlp đọc danh sách phát ghi video hẹn giờ là "[Private video]", không có ngày)
  const vById = new Map((ST.myVideos || []).map((v) => [v.id, v]));
  for (const c of clips) {
    const v = vById.get(c.id);
    if (!v) continue;
    for (const k of ["pub", "pubTs", "yt"]) if (v[k] != null) c[k] = v[k];
    if (v.ts) c.ts = v.ts;
    if (v.dur && !durSec(c.dur)) c.dur = v.dur; // 0.2.34: thời lượng đọc từ YouTube
    // tiêu đề đọc thẳng từ YouTube (đã nối) là đúng nhất; danh sách phát công khai ghi video hẹn giờ là "NA" hoặc "[Private video]"
    if (v.title && (v.yt || !c.title || PLACEHOLDER_T.test(c.title))) { c.title = v.title; c.date = titleDate(v.title) || c.date; }
  }
  for (const v of ST.myVideos || []) {
    if (inPl.has(v.id) || NOT_MINE.test(v.title || "")) continue;
    inPl.add(v.id);
    clips.push({ ...v, idx: 0, onChannel: true, date: titleDate(v.title) || v.date || null });
  }
  for (const c of clips) if (isShort(c)) c.short = true;
  // 0.3.3: clip bạn đánh dấu "Không có buổi live gốc" hoặc "Không phải live của PewPew": không đem đi ghép, không nằm trong danh sách cần soát lại
  for (const c of clips) { const x = clipX(c.id); if (x) { c.short = true; c.excl = x; } }
  const clipByDate = new Map();
  for (const c of clips) if (c.date && !c.short) { if (!clipByDate.has(c.date)) clipByDate.set(c.date, []); clipByDate.get(c.date).push(c); }

  // video mốc
  const aId = cfg.anchorId;
  const aS = streams[aId];
  let anchorDate = aS ? dateOf(aS) : null;
  const anchorExact = !!(aS && exactDate(aS));
  if (!anchorDate && aId === SEED.anchor.id) anchorDate = SEED.anchor.date;
  const anchorTitle = (aS && aS.t) || (aId === SEED.anchor.id ? SEED.anchor.title : aId);

  // stream có ngày → nhóm theo ngày
  const byDate = new Map();
  const grp = (d) => { if (!byDate.has(d)) byDate.set(d, { date: d, streams: [], md: [], clips: [], srcFiles: [], outFiles: [] }); return byDate.get(d); };
  const idToDate = new Map();
  const bySrc = new Map();
  let total = 0;
  for (const [id, s] of Object.entries(streams)) {
    const d = dateOf(s);
    if (d) idToDate.set(id, d);
    if (s.src) { if (!bySrc.has(s.src)) bySrc.set(s.src, []); bySrc.get(s.src).push({ id, s, d }); total++; }
    if (d && anchorDate && d <= anchorDate && (s.src || id === aId) && (id === aId || !(s.d && durSec(s.d) < MIN_SEC))) grp(d).streams.push({ id, title: s.t || id, dur: s.d || 0, pos: s.pos ?? 1e9, st: s.rts || s.ts || 0, approx: isApprox(s), note: exactDate(s) || s.ik === "title" ? "" : s.inote || "" });
  }

  // stream chưa có ngày, nằm sau video mốc trong danh sách của kênh → cần lấy ngày
  const undated = [];
  const afterUndated = [];
  let horizon = null; // ngày cũ nhất mà phía trên nó đã có đủ ngày
  for (const list of bySrc.values()) {
    list.sort((a, b) => (a.s.pos ?? 1e9) - (b.s.pos ?? 1e9));
    let start = list.findIndex((x) => x.id === aId);
    if (start < 0 && anchorDate) start = list.findIndex((x) => x.d && x.d <= anchorDate);
    // phía trên mốc (mới hơn mốc) mà chưa có ngày → hiện ở phần Sau mốc đến nay
    for (let i = 0; i < (start < 0 ? list.length : start); i++) { const x = list[i]; if (!x.d && !x.s.err && !(x.s.ok && !x.d) && !(x.s.d && durSec(x.s.d) < MIN_SEC)) afterUndated.push(x.id); }
    if (start < 0) continue;
    let minD = null, gap = false;
    for (let i = start; i < list.length; i++) {
      const x = list[i];
      if (x.s.err || (x.s.ok && !x.d)) continue; // video ẩn/xoá: bỏ qua
      if (x.d) { if (!gap && (!minD || x.d < minD)) minD = x.d; }
      else if (!(x.s.d && durSec(x.s.d) < MIN_SEC)) { gap = true; undated.push(x.id); }
    }
    if (gap && minD && (!horizon || minD > horizon)) horizon = minD;
    if (gap && !minD && anchorDate) horizon = anchorDate;
  }

  // tập từ kênh khác (file md, Minus Archive…) có ngày
  // PewPew Show cũ không vào hàng đợi talkshow mà vào mục riêng
  for (const e of episodes()) if (!SHOW_RE.test(e.show) && e.date && anchorDate && e.date <= anchorDate) { grp(e.date).md.push(e); e.links.forEach((l) => idToDate.set(l.id, e.date)); }
  for (const [d, cs] of clipByDate) cs.forEach((c) => idToDate.set(c.id, d));

  // Sau mốc đến nay: các buổi live dài từ 20 phút, gom theo ngày, so với video bạn đã làm
  const after = new Map();
  if (anchorDate) for (const [id, s] of Object.entries(streams)) {
    const d = dateOf(s);
    if (!d || d <= anchorDate || !s.src || (s.d && durSec(s.d) < MIN_SEC)) continue;
    if (!after.has(d)) after.set(d, { date: d, streams: [], md: [], clips: [], srcFiles: [], outFiles: [], after: true });
    const ts = s.rts || s.ts;
    const night = ts ? new Date((ts + 7 * 3600) * 1000).getUTCHours() < 6 : false;
    // ngày đọc trên YouTube là giờ quốc tế: giờ Việt Nam có thể là hôm sau
    const utcDay = s.ik === "exact" && !exactDate(s);
    after.get(d).streams.push({ id, title: s.t || id, dur: s.d || 0, pos: s.pos ?? 1e9, st: s.rts || s.ts || 0, approx: isApprox(s), night, utcDay,
      ch: /pewpewgame/i.test(s.src) ? "PewPewGame" : "PewPew", note: exactDate(s) || s.ik === "title" ? "" : (s.inote || "").replace(/^PewPew(Game)?,\s*/, "") });
  }
  // 0.2.28: ghép clip đã đăng với buổi live, xét cả cụm ngày cùng lúc. Thứ tự ưu tiên (theo lời bạn):
  // 1) đúng ngày giờ Việt Nam, với buổi có ngày thật; 2) trùng thời lượng (lệch không quá 2 giây; nhiều phiên
  // thuần talkshow thì clip dài đúng bằng live). Buổi chỉ có ngày ước tính (sai ±3 ngày) thì ngày chưa chắc,
  // nên trong khoảng đó thời lượng quyết định trước; 3) gần ngày (ngày ước tính, hoặc live sau 0h tính cho hôm trước),
  // Buổi nhận ra là IRL hay bán hàng (theo tiêu đề) chỉ nhận clip Talkshow khi không buổi thường nào nhận clip đó.
  // Buổi thường vẫn nhận được clip IRL (nhiều buổi IRL có tiêu đề không ghi IRL, ví dụ "Sydney Harbour"),
  // nhưng xếp sau buổi IRL nếu ngang điểm.
  // Mỗi clip chỉ gắn một buổi. Clip bạn tự gắn (bấm "Clip này của buổi này") được giữ trước tiên.
  {
    // 0.3.2: nhớ sẵn số ngày và loại clip, vì vòng ghép gọi chúng hàng trăm nghìn lần mỗi lần vẽ
    const DN = new Map();
    const dayN = (d) => { let v = DN.get(d); if (v === undefined) { v = Date.parse(d + "T00:00:00Z") / 86400000; DN.set(d, v); } return v; };
    const CT = new Map();
    const ctOf = (c) => { let v = CT.get(c.id); if (v === undefined) { v = clipType(c.title); CT.set(c.id, v); } return v; };
    const groups = [...byDate.values(), ...after.values()].filter((g) => g.streams.length || g.md.length);
    const clipById = new Map(clips.map((c) => [c.id, c]));
    const used = new Set();
    for (const g of groups) {
      g.clips = [];
      // 0.3.3: một buổi ghim được nhiều clip (marks[date].clips), vẫn đọc được tệp cũ chỉ có marks[date].clip
      const pins = pinIds(marks[g.date]).map((id) => clipById.get(id)).filter((c) => c && !used.has(c.id));
      if (pins.length) {
        g.clips = pins; g.pinned = true; for (const c of pins) used.add(c.id);
        const pin = pins[0];
        if (pin.date && pin.date !== g.date) { g.nightOf = pin.date; g.fuzzy = Math.abs(dayN(pin.date) - dayN(g.date)); }
      }
    }
    // 0.3.1: phụ đề của clip trùng rõ với phụ đề một buổi live thì gắn chắc (như bạn gắn tay, nhưng do app)
    const byStream = new Map();
    for (const g of groups) for (const st of g.streams) byStream.set(st.id, g);
    for (const c of clips) {
      const r = capVerdict(c.id);
      if (!r || !r.best || used.has(c.id) || c.short) continue;
      const g = byStream.get(r.best);
      if (!g || g.clips.length || ((marks["noclip:" + g.date] || {}).ids || []).includes(c.id)) continue;
      g.clips = [c]; g.capMatch = r; used.add(c.id);
      if (c.date && c.date !== g.date) { g.nightOf = c.date; g.fuzzy = Math.abs(dayN(c.date) - dayN(g.date)); }
    }
    const kindOf = (g) => {
      const sp = g.streams.filter((x) => spType(x.title)).length;
      return !g.streams.length ? "talk" : sp === g.streams.length ? "sp" : sp ? "any" : "talk";
    };
    // 0.2.34: clip bạn bấm "Không phải" cho buổi nào thì không ghép lại vào buổi đó
    const noClip = (d) => new Set(((marks["noclip:" + d] || {}).ids) || []);
    const pairs = [];
    for (const g of groups) {
      if (g.clips.length) { g.conf = "sure"; if (g.capMatch) g.why = `phụ đề clip trùng ${Math.round(g.capMatch.score * 100)}% với buổi live`; continue; }
      const nc = noClip(g.date);
      const kind = kindOf(g);
      const approx = g.streams.some((x) => x.approx);
      const night = g.streams.length && g.streams.every((x) => x.night);
      const utcDay = g.streams.length && g.streams.every((x) => x.utcDay);
      const durs = g.streams.map((x) => durSec(x.dur)).filter(Boolean);
      const total = durs.reduce((a, x) => a + x, 0);
      for (const c of clips) {
        if (!c.date || c.short || used.has(c.id) || nc.has(c.id)) continue;
        const cdn = dayN(c.date), gdn = dayN(g.date);
        if (Math.abs(cdn - gdn) > 3) continue; // xa hơn 3 ngày thì không ghép được
        const ct = ctOf(c);
        if (ct === "show") continue;
        const spTalk = kind === "sp" && !ct;
        // 0.3.3: buổi có tiêu đề cùng loại với clip (ví dụ "Ngày 2 bán hàng" với clip Livestream bán hàng) thì không tính là lệch loại
        const hint = ct && g.streams.some((x) => spType(x.title) === ct || (ct === "sale" && /bán hàng/i.test(x.title)) || (ct === "irl" && IRL_RE.test(x.title)));
        const mismatch = kind === "talk" && !!ct && !hint ? 1 : 0;
        let dd = Math.abs(dayN(c.date) - dayN(g.date));
        // live sau 0h giờ VN: clip thường ghi ngày hôm trước; ngày đọc theo giờ quốc tế: có thể là hôm sau
        const shifted = (night && dayN(c.date) === dayN(g.date) - 1) || (utcDay && dayN(c.date) === dayN(g.date) + 1);
        if (shifted) dd = 0;
        const cd = durSec(c.dur);
        const diff = cd > 0 && durs.length ? Math.min(...durs.map((x) => Math.abs(x - cd)), Math.abs(total - cd)) : Infinity;
        const strong = diff <= 2;
        let score;
        if (dd === 0 && !approx) score = strong ? 0 : 1;                 // đúng ngày thật (giờ VN)
        else if (strong && dd <= (approx ? 3 : 2)) score = 10 + dd;      // trùng thời lượng
        else if (dd === 0) score = 100 + (diff <= 90 ? 0 : 1);           // đúng ngày ước tính
        else if (dd <= 2 && diff <= 90) score = 200 + dd;                // gần ngày, thời lượng gần
        else if (dd <= (approx ? 3 : 1)) score = 300 + dd;               // gần ngày (ngày ước tính, hoặc lệch 1 ngày)
        else continue;
        if (spTalk) score += 1000; // chỉ khi không còn buổi thường nào nhận
        // 0.3.3: buổi bắt đầu hôm trước, còn đang live sang ngày ghi trên clip (qua 0h giờ VN) và đủ dài cho clip
        const mid = cdn * 86400 - 7 * 3600;
        const runs = !approx && cdn === gdn + 1 && g.streams.some((x) => x.st && x.st < mid && x.st + durSec(x.dur) > mid && (!cd || cd <= durSec(x.dur) + 120)) ? 0 : 1;
        pairs.push({ g, c, dd, shifted, score, mismatch, approx, spTalk, runs });
      }
    }
    // ngang điểm: ưu tiên buổi có ngày sau ngày ghi trên clip (live qua 0h, clip thường ghi ngày hôm trước)
    const after1 = (p) => (p.g.date > p.c.date ? 0 : 1);
    pairs.sort((a, b) => a.score - b.score || a.mismatch - b.mismatch || a.runs - b.runs || after1(a) - after1(b) || a.dd - b.dd || (a.g.date < b.g.date ? -1 : 1));
    // một buổi nhận một clip; ngày có nhiều buổi live (gộp chung một nhóm) thì nhận thêm clip đúng ngày, tối đa bằng số buổi
    for (const p of pairs) {
      if (used.has(p.c.id)) continue;
      if (p.g.clips.length && (p.dd !== 0 || p.g.clips.length >= Math.max(1, p.g.streams.length) || p.g.clips[0].date !== p.c.date)) continue;
      used.add(p.c.id);
      if (p.g.clips.length) { p.g.clips.push(p.c); continue; }
      p.g.clips = [p.c];
      if (p.c.date !== p.g.date) { p.g.nightOf = p.c.date; if (p.shifted && p.c.date > p.g.date) p.g.nextDay = true; if (!p.shifted) p.g.fuzzy = Math.abs(dayN(p.c.date) - dayN(p.g.date)); }
      if (p.score === 0 || (p.score >= 10 && p.score < 100)) p.g.durMatch = true;
      // mức chắc: đúng ngày thật (giờ VN) hoặc dài bằng buổi live thì chắc; còn lại là đoán, cần bạn xác nhận
      if (p.score % 1000 < 100) p.g.conf = "sure";
      else {
        p.g.conf = "maybe";
        p.g.why = p.approx ? `buổi live chỉ có ngày ước tính${p.dd ? `, clip ghi ngày lệch ${p.dd} ngày` : ""}` : `clip ghi ngày ${fmtDate(p.c.date)}, lệch ${p.dd} ngày so với buổi live`;
        if (!p.runs) p.g.why += ", nhưng buổi live còn chạy qua 0h sang ngày đó";
      }
      if (p.spTalk) { p.g.conf = "maybe"; p.g.why = (p.g.why ? p.g.why + "; " : "") + "buổi này là IRL hoặc bán hàng mà clip là Talkshow"; }
      if (p.g.conf === "maybe") { const cw = capWhy(p.c.id); if (cw) p.g.why += "; " + cw; }
    }
    // ngày có hai clip trở lên (ví dụ hai buổi live cùng ngày gộp làm hai clip): clip còn lại cùng ngày, hợp loại, gắn thêm
    for (const g of groups) {
      if (!g.clips.length || g.pinned) continue;
      const kind = kindOf(g);
      const nc = noClip(g.date);
      for (const c of clipByDate.get(g.date) || []) {
        if (used.has(c.id) || nc.has(c.id)) continue; // 0.3.3: bạn đã bấm "Không phải" cho cặp này
        const ct = clipType(c.title);
        if (ct === "show" || (kind === "sp" && !ct)) continue;
        used.add(c.id); g.clips.push(c);
      }
    }
    // 0.3.2: clip dài hơn hẳn tổng các buổi live của ngày đó thì không thể cắt từ đó ra: có thể thiếu một buổi live
    // trong dữ liệu (đã xoá, chỉ hội viên, hoặc ở kênh khác).
    for (const g of groups) {
      if (!g.clips.length || g.pinned || g.capMatch) continue;
      const tot = g.streams.reduce((a, x) => a + durSec(x.dur), 0) + g.md.reduce((a, e) => a + ((e.links[0] || {}).min || 0) * 60, 0);
      const long = tot > 0 && g.clips.find((c) => durSec(c.dur) > tot + 120);
      if (long) { const prev = g.conf === "maybe" && g.why ? g.why + "; " : ""; g.conf = "maybe"; g.why = prev + `clip dài ${fmtDur(durSec(long.dur))}, hơn buổi live (${fmtDur(tot)}): có thể thiếu một buổi live trong dữ liệu`; }
    }
    // gợi ý cho buổi chưa có clip: clip gần đó (±3 ngày, hợp loại) đang gắn với buổi nào, để bạn đổi nếu sai
    const holder = new Map();
    for (const g of groups) for (const c of g.clips) holder.set(c.id, g);
    for (const g of groups) {
      if (g.clips.length) continue;
      const kind = kindOf(g);
      // tối đa 2 clip gần nhất trong ±2 ngày
      g.near = clips.filter((c) => {
        if (!c.date || c.short || Math.abs(dayN(c.date) - dayN(g.date)) > 2) return false;
        const ct = clipType(c.title);
        return ct !== "show" && !(kind === "sp" && !ct);
      }).sort((a, b) => Math.abs(dayN(a.date) - dayN(g.date)) - Math.abs(dayN(b.date) - dayN(g.date))).slice(0, 2)
        .map((c) => ({ c, by: holder.get(c.id) || null }));
    }
  }

  // Tách buổi IRL và bán hàng sang mục riêng (cả trước và sau mốc)
  const spGroups = [];
  for (const map of [byDate, after]) for (const [d, g] of [...map]) {
    const sp = g.streams.filter((x) => spType(x.title));
    if (!sp.length) continue;
    const type = sp.some((x) => spType(x.title) === "irl") ? "irl" : "sale";
    if (sp.length === g.streams.length && !g.md.length) {
      map.delete(d);
      spGroups.push(Object.assign(g, { sp: type, markKey: d }));
    } else {
      g.streams = g.streams.filter((x) => !spType(x.title));
      // clip của ngày đó: ưu tiên clip ghi IRL/bán hàng; không có thì coi clip trong ngày gồm cả buổi này
      const spc = g.clips.filter((c) => clipType(c.title));
      spGroups.push({ ...g, streams: sp, md: [], clips: spc.length ? spc : g.clips, srcFiles: [], outFiles: [], sp: type, markKey: "sp:" + d });
    }
  }

  // tệp trên máy
  const assign = (scan, key) => {
    if (!scan) return;
    for (const f of scan.files) {
      const r = fileDate(f.name, idToDate);
      f.date = r ? r.date : null;
      if (f.date && byDate.has(f.date)) byDate.get(f.date)[key].push(f);
    }
  };
  assign(SCAN.src, "srcFiles");
  assign(SCAN.out, "outFiles");
  for (const [key, scan] of [["srcFiles", SCAN.src], ["outFiles", SCAN.out]]) if (scan) for (const f of scan.files) if (f.date && after.has(f.date)) after.get(f.date)[key].push(f);
  for (const g of spGroups) if (g.markKey === g.date) for (const [key, scan] of [["srcFiles", SCAN.src], ["outFiles", SCAN.out]]) if (scan) for (const f of scan.files) if (f.date === g.date) g[key].push(f);

  // Đã nhập file dữ liệu thì các ngày cũ hơn đã có (ước tính), không cần giấu phía sau stream chưa có ngày.
  if (ST.importInfo) horizon = null;
  let list = [...byDate.values()].filter((g) => !horizon || g.date >= horizon);
  const hiddenOld = byDate.size - list.length;
  list.sort((a, b) => (a.date < b.date ? 1 : -1));
  for (const g of list) {
    g.streams.sort((a, b) => a.pos - b.pos);
    g.mark = marks[g.date] || {};
    g.state = g.clips.length ? "clip" : g.mark.s === "done" ? "done" : g.mark.s === "skip" ? "skip" : "todo";
    g.sec = g.streams.reduce((a, s) => a + durSec(s.dur), 0) || g.md.reduce((a, e) => a + mdMinutes(e) * 60, 0);
    g.estGB = (g.sec / 3600) * cfg.gbPerHour;
    g.srcBytes = g.srcFiles.reduce((a, f) => a + f.size, 0);
    g.isAnchor = g.date === anchorDate;
    g.approx = g.streams.length + g.md.length > 0 && g.streams.every((x) => x.approx) && g.md.every((e) => e.approx);
  }
  const todo = list.filter((g) => g.state === "todo");
  const afterList = [...after.values()].sort((a, b) => (a.date < b.date ? 1 : -1));
  const today = vnDate(Math.floor(Date.now() / 1000));
  for (const g of afterList) {
    g.streams.sort((a, b) => a.pos - b.pos);
    g.mark = marks[g.date] || {};
    g.state = g.clips.length ? "clip" : g.mark.s === "done" ? "done" : g.mark.s === "skip" ? "skip" : "todo";
    g.sec = g.streams.reduce((a, s) => a + durSec(s.dur), 0);
    g.estGB = (g.sec / 3600) * cfg.gbPerHour;
    g.srcBytes = g.srcFiles.reduce((a, f) => a + f.size, 0);
    g.approx = g.streams.every((x) => x.approx);
    g.recent = (Date.parse(today) - Date.parse(g.date)) / 86400000 <= 3;
  }
  const sp = buildSpecial(spGroups, clips, marks, today, cfg);
  M = { cfg, clips, list, sp, todo, afterList, afterUndated, next: todo[0] || null, undated, horizon, hiddenOld, anchorId: aId, anchorDate, anchorExact, anchorTitle,
    anchorKnown: !!aS, anchorApprox: !!(aS && isApprox(aS)), total, doneCount: list.length - todo.length, skipCount: list.filter((g) => g.state === "skip").length };
  // Cần làm: talkshow (soát các buổi gần đây còn thiếu, rồi từ mốc lùi về trước) xen kẽ non-Talkshow, non-Talkshow trước
  // 0.2.19: thứ tự bạn kéo thả (lưu trong data.json, mục settings.order)
  sp.todo = applyOrder(sp.todo, "non", (it) => it.key);
  const talkNeed = applyOrder([...afterList.filter((g) => g.state === "todo"), ...todo], "talk", (g) => g.date);
  const nonNeed = sp.todo;
  M.need = [];
  for (let i = 0; i < Math.max(talkNeed.length, nonNeed.length); i++) {
    if (nonNeed[i]) M.need.push({ kind: "non", it: nonNeed[i] });
    if (talkNeed[i]) M.need.push({ kind: "talk", g: talkNeed[i] });
  }
  M.needTalk = talkNeed.length; M.needNon = nonNeed.length; M.talkNeed = talkNeed;
  if (talkNeed.length) M.next = talkNeed[0];
  M.cal = buildCal(M, marks, today);
}

// ---------- Lịch đăng hằng ngày ----------
// Thứ 3 và thứ 5: Non-Talkshow. Ngày khác: talkshow cũ, lần lượt theo hàng đợi.
// Live mới chen vào ngày sau buổi live; talkshow đã hẹn ngày đó dời ra cuối lịch.
const addDays = (d, k) => new Date(Date.parse(d + "T00:00:00Z") + k * 86400000).toISOString().slice(0, 10);
const isSlotDay = (d) => SLOT_DAYS.includes(new Date(d + "T00:00:00Z").getUTCDay());
const gTitle = (g) => (g.streams[0] && g.streams[0].title) || (g.md[0] && [g.md[0].show, g.md[0].label].filter(Boolean).join(" · ")) || "";
function pubOf(c, marks) {
  const o = marks["pub:" + c.id];
  if (o && o.on) return o.on;
  return c.pub || (c.ts ? vnDate(c.ts) : null);
}
function buildCal(M, marks, today) {
  const posted = new Map();
  const seen = new Set();
  const add = (d, e) => {
    if (!d) return;
    const k = d + "|" + (e.clip ? e.clip.id : e.key);
    if (seen.has(k)) return;
    seen.add(k);
    if (!posted.has(d)) posted.set(d, []);
    posted.get(d).push(e);
  };
  // video trên kênh: ngày hẹn giờ (pub), ngày bạn dời, hoặc ngày đăng gần đúng
  for (const c of M.clips) {
    // 0.2.23: video không công khai (IRL) vẫn tính là đã làm nhưng không chiếm ngày đăng công khai
    if (c.yt === "unlisted") continue;
    const d = pubOf(c, marks);
    if (d) add(d, { type: clipType(c.title) ? "non" : "talk", title: c.title, date: c.date, clip: c, sched: !!(c.pub || (marks["pub:" + c.id] || {}).on) });
  }
  // ngày bạn bấm Đã hẹn giờ trong app
  for (const g of [...M.list, ...M.afterList]) if (g.state === "done" && g.mark.on) add(g.mark.on, { type: "talk", title: gTitle(g), date: g.date, g, key: g.date, sched: true, live: !!g.after });
  for (const it of M.sp.items) if (it.state === "done" && it.mark.on) add(it.mark.on, { type: it.type, title: it.title, date: it.date, it, key: it.key, sched: true });

  // live mới: sau ngày mới nhất bạn đã làm ở phần Sau mốc
  let lastMade = "";
  for (const g of M.afterList) if (g.state !== "todo" && g.date > lastMade) lastMade = g.date;
  const newLives = M.afterList.filter((g) => g.state === "todo" && g.date > lastMade).sort((a, b) => (a.date < b.date ? -1 : 1));

  const lastTaken = [...posted.keys()].filter((d) => d >= today).sort().pop() || today;
  // lịch theo tuần, từ thứ 2 tuần này
  const wd = (new Date(today + "T00:00:00Z").getUTCDay() + 6) % 7;
  const start = addDays(today, -wd);
  let end = addDays(lastTaken > today ? lastTaken : today, 14);
  end = addDays(end, (7 - ((new Date(end + "T00:00:00Z").getUTCDay() + 6) % 7) - 1 + 7) % 7);
  const days = [];
  for (let d = start; d <= end; d = addDays(d, 1)) days.push({ date: d, slot: isSlotDay(d), past: d < today, today: d === today, items: posted.get(d) || [], plan: null });

  // live mới chen vào: ngày sau buổi live (không trước hôm nay), không phải thứ 3, thứ 5
  for (const g of newLives) {
    const from = addDays(g.date, 1) > today ? addDays(g.date, 1) : today;
    const t = days.find((x) => !x.slot && x.date >= from && !x.live && !x.items.some((e) => e.live));
    if (!t) break;
    t.live = g;
    const bumped = t.items.filter((e) => e.type === "talk" && e.sched);
    if (bumped.length) t.bumped = bumped;
  }
  // talkshow bị dời: ra ngày trống đầu tiên sau ngày xa nhất đã hẹn
  for (const t of days.filter((x) => x.bumped)) {
    const w = days.find((x) => !x.slot && x.date > lastTaken && !x.items.length && !x.live && !x.moveIn);
    if (!w) continue;
    w.moveIn = t.bumped;
    t.moveTo = w.date;
  }
  // ngày trống: gợi ý mục tiếp theo
  const specQ = M.sp.todo.slice();
  const nl = new Set(newLives);
  const talkQ = M.talkNeed.filter((g) => !nl.has(g));
  let qs = 0, qt = 0;
  for (const x of days) {
    if (x.past || x.items.length || x.live || x.moveIn) continue;
    x.plan = x.slot ? (specQ[qs++] ? { type: specQ[qs - 1].type, it: specQ[qs - 1] } : null) : (talkQ[qt] ? { type: "talk", g: talkQ[qt++] } : null);
  }
  const future = days.filter((x) => !x.past);
  return { days, newLives, lastTaken, lastMade, taken: future.filter((x) => x.items.length).length, planned: future.filter((x) => x.plan).length, rest: { specQ: specQ.slice(qs), talkQ: talkQ.slice(qt) } };
}

// Mục Non-Talkshow: danh sách, thống kê, lịch thứ 3 và thứ 5
function buildSpecial(spGroups, clips, marks, today, cfg) {
  const items = [];
  const st = (clipsOf, mark) => (clipsOf.length ? "clip" : mark.s === "done" ? "done" : mark.s === "skip" ? "skip" : "todo");
  for (const g of spGroups) {
    g.streams.sort((a, b) => a.pos - b.pos);
    const mark = marks[g.markKey] || {};
    g.sec = g.streams.reduce((a, s) => a + durSec(s.dur), 0);
    g.srcBytes = g.srcFiles.reduce((a, f) => a + f.size, 0);
    g.approx = g.streams.every((x) => x.approx);
    items.push({ key: g.markKey, type: "non", sub: g.sp, date: g.date, g, clips: g.clips, mark, state: st(g.clips, mark), title: g.streams[0] ? g.streams[0].title : "" });
  }
  const showClips = clips.filter((c) => SHOW_RE.test(c.title || ""));
  for (const e of episodes()) {
    if (!SHOW_RE.test(e.show)) continue;
    const key = "show:" + e.label;
    const n = /^Tập\s*(\d+)$/i.exec(e.label.trim());
    const cs = showClips.filter((c) => (n && new RegExp(`(tập|tap|ep\\.?|#)\\s*0*${n[1]}(?!\\d)`, "i").test(c.title)) || (e.date && titleDate(c.title) === e.date));
    const mark = marks[key] || {};
    items.push({ key, type: "non", sub: "show", date: e.date || (e.month ? e.month + "-01" : null), approx: !e.date, e, g: { streams: [], md: [e], clips: cs }, clips: cs, mark, state: st(cs, mark), title: [e.label, e.guest].filter(Boolean).join(" · ") });
  }
  // video IRL/bán hàng bạn đã đăng mà không có buổi live tương ứng trong dữ liệu
  const have = new Set(items.flatMap((it) => it.clips.map((c) => c.id)));
  const spDates = new Set(items.map((it) => it.date));
  for (const c of clips) {
    const t = clipType(c.title);
    if (!t || t === "show" || c.excl || have.has(c.id) || spDates.has(c.date)) continue;
    items.push({ key: "clip:" + c.id, type: "non", sub: t, date: c.date, g: { streams: [], md: [], clips: [c] }, clips: [c], mark: {}, state: "clip", title: c.title, onlyClip: true });
  }
  // 0.2.21: chỉ hai trạng thái xong và chưa; Bỏ qua (buổi không có talkshow) tính là xong
  const done = (it) => it.state === "clip" || it.state === "done" || it.state === "skip";
  const byType = {};
  for (const t of Object.keys(SP_NAME)) { const xs = items.filter((it) => it.type === t); byType[t] = { n: xs.length, done: xs.filter(done).length }; }
  // hàng chờ đăng (0.2.23): PewPew Show trước (tập cũ nhất trước), rồi buổi IRL, bán hàng gần nhất trước.
  // IRL giờ đăng không công khai nên xếp sau.
  const live = items.filter((it) => it.state === "todo" && it.sub !== "show").sort((a, b) => ((a.date || "") < (b.date || "") ? 1 : (a.date || "") > (b.date || "") ? -1 : 0));
  const shows = items.filter((it) => it.state === "todo" && it.sub === "show").sort((a, b) => ((a.date || "9999") < (b.date || "9999") ? -1 : (a.date || "9999") > (b.date || "9999") ? 1 : 0));
  const todo = [...shows, ...live];
  // ngày đăng: lấy từ lúc bạn bấm Đã đăng/Đã hẹn giờ, hoặc ngày đăng video trên kênh (gần đúng)
  const posted = new Map();
  const addP = (d, it) => { if (!d) return; if (!posted.has(d)) posted.set(d, []); if (!posted.get(d).includes(it)) posted.get(d).push(it); };
  for (const it of items) { if (it.mark.on) addP(it.mark.on, it); for (const c of it.clips) if (c.ts) addP(vnDate(c.ts), it); }
  const slots = [];
  const day = (d, k) => new Date(Date.parse(d + "T00:00:00Z") + k * 86400000).toISOString().slice(0, 10);
  const isSlot = (d) => SLOT_DAYS.includes(new Date(d + "T00:00:00Z").getUTCDay());
  for (let k = -1, n = 0; n < 4 && k > -60; k--) { const d = day(today, k); if (isSlot(d)) { slots.unshift({ date: d, past: true, items: posted.get(d) || [] }); n++; } }
  let q = 0;
  for (let k = 0, n = 0; n < 6 && k < 60; k++) {
    const d = day(today, k);
    if (!isSlot(d)) continue;
    const p = posted.get(d) || [];
    slots.push({ date: d, past: false, items: p, plan: p.length ? null : todo[q++] || null });
    n++;
  }
  return { items, todo, byType, n: items.length, done: items.filter(done).length, skip: items.filter((it) => it.state === "skip").length, slots };
}

function mdMinutes(e) { return Math.max(0, ...e.links.map((l) => l.min || parseInt(l.label, 10) || 0)); }

const FILE_ID = /\[([A-Za-z0-9_-]{11})\]/;
const FILE_DMY = /(?<!\d)(\d{1,2})[-._ ](\d{1,2})[-._ ](\d{4})(?!\d)/;
const FILE_YMD = /(?<!\d)(20\d{2})[-._]?(\d{2})[-._]?(\d{2})(?!\d)/;
function fileDate(name, idToDate) {
  const m = FILE_ID.exec(name);
  if (m && idToDate.has(m[1])) return { date: idToDate.get(m[1]) };
  let x = FILE_DMY.exec(name);
  if (x) { const d = iso(+x[3], +x[2], +x[1]); if (d) return { date: d }; }
  x = FILE_YMD.exec(name);
  if (x) { const d = iso(+x[1], +x[2], +x[3]); if (d) return { date: d }; }
  return null;
}

// ---------- dung lượng ----------
function usage() {
  const cfg = M.cfg;
  const budget = cfg.budgetGB * 1e9;
  const src = SCAN.src ? SCAN.src.total : 0, out = SCAN.out ? SCAN.out.total : 0;
  const same = cfg.srcFolder && cfg.srcFolder === cfg.outFolder;
  const used = same ? src : src + out;
  const frees = [SCAN.src, SCAN.out].filter((s) => s && s.free != null).map((s) => s.free);
  const free = frees.length ? Math.min(...frees) : null;
  let left = budget - used;
  if (free != null) left = Math.min(left, free);
  return { budget, src, out: same ? 0 : out, used, left, free, same, scanned: !!(SCAN.src || SCAN.out) };
}

function renderUsage() {
  const cfg = M.cfg, u = usage();
  const p = (x) => Math.max(0, Math.min(100, (x / u.budget) * 100));
  const over = u.used > u.budget;
  let body;
  if (!cfg.srcFolder && !cfg.outFolder) {
    body = `<p class="muted">Chọn hai thư mục để app tính dung lượng.</p>
      <div class="row"><button data-act="pick" data-k="srcFolder">Chọn thư mục nguồn…</button><button data-act="pick" data-k="outFolder">Chọn thư mục thành phẩm…</button></div>`;
  } else {
    const stale = M.list.filter((g) => g.state !== "todo" && g.srcFiles.length);
    const staleB = stale.reduce((a, g) => a + g.srcBytes, 0);
    body = `<div class="ubar${over ? " over" : ""}"><div class="u-src" style="width:${p(u.src)}%"></div><div class="u-out" style="width:${p(u.out)}%"></div></div>
      <div class="legend">
        <span><i class="dot src"></i>Nguồn <b>${fmtGB(u.src)}</b></span>
        <span><i class="dot out"></i>Thành phẩm <b>${fmtGB(u.out)}</b></span>
        <span class="${over ? "bad" : ""}">${over ? "Vượt" : "Còn"} <b>${fmtGB(Math.abs(u.budget - u.used))}</b> / ${cfg.budgetGB} GB</span>
      </div>
      ${u.free != null && u.free < u.budget - u.used ? `<div class="small warn">Ổ đĩa chỉ còn trống ${fmtGB(u.free)}.</div>` : ""}
      ${u.same ? `<div class="small warn">Thư mục nguồn và thành phẩm đang là một, app chỉ tính một lần.</div>` : ""}
      ${!cfg.srcFolder || !cfg.outFolder ? `<div class="small muted">Chưa chọn thư mục ${!cfg.srcFolder ? "nguồn" : "thành phẩm"}. <a data-act="pick" data-k="${!cfg.srcFolder ? "srcFolder" : "outFolder"}">Chọn</a></div>` : ""}
      ${stale.length ? `<details class="stale"><summary>${stale.length} ngày đã xong vẫn còn video nguồn (${fmtGB(staleB)}), có thể xoá để lấy chỗ</summary>
        ${stale.map((g) => g.srcFiles.map((f) => `<div class="fl"><span class="t">${fmtDate(g.date)} · ${esc(f.name)}</span><span class="muted">${fmtGB(f.size)}</span><button class="small" data-act="reveal" data-p="${esc(f.path)}">Hiện trong thư mục</button></div>`).join("")).join("")}
      </details>` : ""}
      <div class="small muted"><a data-act="scanAll">Quét lại</a>${SCAN.src && SCAN.src.truncated || SCAN.out && SCAN.out.truncated ? " · thư mục quá nhiều tệp, chỉ đếm một phần" : ""}</div>`;
  }
  $("#usage").innerHTML = `<h3>Dung lượng</h3>${body}`;
}

// ---------- làm tiếp ----------
const ACCESS = {
  ok: ["ok", "Tải được"], region: ["bad", "Bị chặn theo vùng"], unavailable: ["bad", "Không xem được (Video unavailable)"], private: ["warn", "Video riêng tư"],
  age: ["warn", "Giới hạn tuổi, cần đăng nhập"], members: ["warn", "Chỉ hội viên"], bot: ["warn", "YouTube đòi đăng nhập (chống bot)"],
  removed: ["bad", "Đã bị xoá/ẩn"], upcoming: ["warn", "Chưa phát"], noformat: ["warn", "Không có định dạng để tải"], net: ["warn", "Lỗi mạng"], error: ["warn", "Lỗi"],
};
function accessChip(id) {
  const a = (ST.access || {})[id];
  if (!a) return "";
  const [cls, name] = ACCESS[a.s] || ACCESS.error;
  return `<span class="chip ${cls}" title="${esc(a.msg || "")}">${name} · ${ago(a.at)}</span>`;
}
const isGeo = (id) => !!((ST.streams || {})[id] || {}).geo || id === settings().vpnRefId;
// 0.2.23: video nào cần VPN (bị chặn khi tải ở ngoài Việt Nam). "need" / "free" do bạn đánh dấu hoặc do lần kiểm tra
// khi tắt VPN; chưa có thì dựa vào lần yt-dlp báo bị chặn vùng (geo). 0.2.25: thẻ Cần tải trên web chỉ gửi video
// chắc chắn cần VPN; video chưa rõ hoặc không cần VPN thì không gửi, để người tải ở nhà làm vừa sức.
function vpnOf(id) {
  const m = (ST.vpn || {})[id];
  if (m === "need" || m === "free") return m;
  return isGeo(id) ? "need" : "";
}
// Lý do dễ hiểu cho kết quả kiểm tra lỗi (đọc từ lần kiểm tra đã lưu).
const ACCESS_WHY = {
  region: "bị chặn ở ngoài Việt Nam, cần VPN",
  unavailable: "YouTube báo không xem được: có thể bị chặn ở ngoài Việt Nam, hoặc video đã bị ẩn hay xoá. Bật VPN rồi thử lại để biết",
  private: "video để riêng tư, không ai tải được nếu không có quyền",
  age: "video giới hạn độ tuổi, yt-dlp cần cookie đăng nhập YouTube",
  members: "video chỉ dành cho hội viên kênh",
  bot: "YouTube đòi xác minh không phải robot, thử lại sau",
  net: "lỗi mạng lúc kiểm tra, thử lại sau",
  removed: "video đã bị xoá hoặc ẩn",
  upcoming: "buổi live chưa phát",
  noformat: "YouTube chưa có định dạng để tải",
};
const accessWhy = (a) => ACCESS_WHY[a.s] || "yt-dlp báo lỗi";
// 0.2.31: ô VPN chỉ còn hai trạng thái. Video chưa kiểm tra hiện "Không cần VPN" (không lên web, giống trước),
// nhưng app vẫn nhớ là chưa kiểm tra để nút kiểm tra VPN vẫn xét tới.
function vpnChip(id) {
  const tip = "Bấm để đổi giữa cần VPN và không cần VPN. Thẻ Cần tải trên web chỉ hiện video cần VPN.";
  if (vpnOf(id) === "need") return `<a class="chip warn" data-act="vpnMark" data-id="${id}" title="Video này bị chặn khi tải ngoài Việt Nam. ${tip}">Cần VPN</a>`;
  const m = (ST.vpn || {})[id];
  const why = m === "free" ? "Tải được không cần VPN, bạn tự tải." : m === "maybe" ? "Lúc tắt VPN, YouTube báo không xem được; bật VPN rồi thử lại để biết chắc." : "Chưa kiểm tra, tạm coi là không cần VPN.";
  return `<a class="chip" data-act="vpnMark" data-id="${id}" title="${why} ${tip}">Không cần VPN</a>`;
}
function streamLine(id, title, sec, est, extra = "", note = "") {
  const geo = isGeo(id);
  return `<div class="st"><a class="t" data-act="open" data-id="${id}" title="Mở trên YouTube">${esc(title)}</a>
    <span class="meta">${fmtDur(sec)}${est ? ` · ~${est.toFixed(1)} GB` : ""}${extra}</span>${note ? `<span class="note small warn">${esc(note)}</span>` : ""}
    <span class="geo">${vpnChip(id)}${geo || ((ST.access || {})[id] && ST.access[id].s !== "ok") ? accessChip(id) : ""}</span>
    <span class="btns"><button class="small" data-act="open" data-id="${id}">Mở</button><button class="small" data-act="copy" data-id="${id}">Chép link</button>${geo && ST.ytdlpFound ? `<button class="small" data-act="checkOne" data-id="${id}" title="Chỉ đọc thông tin, không tải">Kiểm tra</button>` : ""}</span></div>`;
}
function groupLinks(g) {
  const cfg = M.cfg;
  return g.streams.map((s) => streamLine(s.id, s.title, durSec(s.dur), (durSec(s.dur) / 3600) * cfg.gbPerHour, (s.ch && g.after ? ` · ${s.ch}` : "") + (s.approx ? " · ngày ước tính" : ""), s.note)).join("") +
    g.md.map((e) => e.links.map((l) => streamLine(l.id, `${[e.label, e.guest].filter(Boolean).join(" · ")}${l.label ? ` (${l.label})` : ""}`,
      (l.min || mdMinutes(e)) * 60, 0, e.approx ? " · ngày ước tính" : "", l.note)).join("")).join("");
}

function renderNext() {
  const el = $("#next");
  const cfg = M.cfg;
  const noData = !M.total;
  const ytOk = !!ST.ytdlpFound;
  let html = `<h3>Làm tiếp</h3>`;
  if (noData) {
    html += `<p>Chưa có danh sách stream của PewPew trên máy.</p>
      <p><button class="primary" data-act="import">Nhập file dữ liệu…</button> <span class="small muted">file PewPew-du-lieu-….json, không cần VPN</span></p>
      ${ytOk ? `<button class="primary" data-act="scanAll">Quét lại</button><p class="small muted">Đọc danh sách stream và các video của bạn. Chỉ đọc tiêu đề, ngày, thời lượng. Không tải video.</p>`
        : `<p class="warn small">Không tìm thấy yt-dlp.exe (cần để đọc danh sách). Để nó cạnh app hoặc chọn trong Cài đặt.</p>`}`;
  } else if (!M.anchorDate) {
    html += `<p>Chưa biết ngày của video mốc. ${ytOk ? `<button data-act="refAnchor">Lấy ngày video mốc</button>` : ""}</p>`;
  } else if (M.next) {
    const g = M.next;
    const u = usage();
    let fit = "";
    if (u.scanned && g.estGB) fit = g.estGB * 1e9 <= u.left ? `<span class="ok">Còn đủ chỗ (cần ~${g.estGB.toFixed(1)} GB)</span>` : `<span class="bad">Không đủ chỗ: cần ~${g.estGB.toFixed(1)} GB, còn ${fmtGB(Math.max(0, u.left))}</span>`;
    html += `<div class="nx-date">${fmtDate(g.date)} <span class="wd">${weekday(g.date)}</span>${g.isAnchor ? ` <span class="chip">mốc</span>` : ""}${g.approx ? ` <span class="chip warn" title="Ngày đoán theo vị trí trong danh sách. Bật VPN rồi bấm Lấy giờ chính xác trong Cài đặt.">ngày ước tính</span>` : ""}
        ${g.srcFiles.length ? `<span class="chip ok">Đã có video nguồn ${fmtGB(g.srcBytes)}</span>` : ""}${g.outFiles.length ? `<span class="chip ok">Đã có thành phẩm</span>` : ""}</div>
      <div class="nx-links">${groupLinks(g)}</div>
      <div class="row nx-act">${g.streams.length + g.md.length > 1 ? `<button data-act="copyDay" data-d="${g.date}">Chép tất cả link</button>` : ""}
        <button class="primary" data-act="mark" data-d="${g.date}" data-s="done">Đã làm xong ngày này</button>
        <button data-act="mark" data-d="${g.date}" data-s="skip" title="Không có đoạn talkshow: tính là xong">Bỏ qua (không có talkshow)</button>
        <span class="small">${fit}</span></div>`;
  } else if (M.undated.length) {
    html += `<p>Các ngày đã có trong hàng đợi đều xong. Còn ${M.undated.length} stream chưa có ngày.</p>${ytOk ? `<button class="primary" data-act="refMore">Lấy ngày thêm 40 stream</button>` : ""}`;
  } else {
    html += `<p>Không còn ngày nào cần làm phía trước mốc. 🎉</p>`;
  }
  el.innerHTML = html;
}

// ---------- hàng đợi ----------
function renderQueue() {
  const el = $("#queue");
  if (!M.anchorDate || !M.total) { el.innerHTML = ""; return; }
  const left = M.todo.length;
  if (folded("queue")) { el.innerHTML = `<div class="qhead"><div>${foldTitle("queue", "Hàng đợi")}</div><div class="muted small">${left} ngày cần làm</div></div>`; return; }
  let html = `<div class="qhead"><div>${foldTitle("queue", "Hàng đợi")} <span class="muted">từ mốc “${esc(M.anchorTitle)}” (${fmtDate(M.anchorDate)}${M.anchorExact ? "" : M.anchorApprox ? ", ngày ước tính" : ", ngày theo trang YouTube"}) lùi về trước</span></div>
    <div class="muted small">${left} ngày cần làm · ${M.doneCount} ngày đã xong${M.skipCount ? ` (trong đó ${M.skipCount} live-no-talkshow)` : ""}</div></div>`;
  if (M.list.length) html += sbox("queue", M.list, (g) => dlTag(rowHtml(g), g.date));
  if (M.undated.length) {
    html += `<div class="more"><span class="muted">Còn ${M.undated.length} stream chưa lấy được ngày.</span>
      ${ST.ytdlpFound ? `<button data-act="refMore" ${JOB.state === "running" ? "disabled" : ""}>Lấy ngày thêm 40 stream</button>` : ""}</div>`;
  } else if (!M.list.length) html += `<div class="empty">Chưa có ngày nào trong hàng đợi.</div>`;
  el.innerHTML = html;
  sboxFit(el, "queue");
}

// ---------- sau mốc đến nay ----------
function renderAfter() {
  const el = $("#after");
  const L = M.afterList || [];
  const und = M.afterUndated || [];
  if (!M.anchorDate || (!L.length && !und.length)) {
    el.innerHTML = M.anchorDate && M.total ? `<div class="qhead"><div><b>Sau mốc đến nay</b> <span class="muted">chưa có buổi live nào sau mốc. Nhập file dữ liệu mới hoặc bấm Cập nhật danh sách stream (cần VPN).</span></div></div>` : "";
    return;
  }
  const miss = L.filter((g) => g.state === "todo");
  const shown = UI.afterAll ? L : miss;
  const apx = L.reduce((a, g) => a + g.streams.filter((s) => s.approx).length, 0) + und.length;
  if (folded("after")) { el.innerHTML = `<div class="qhead"><div>${foldTitle("after", "Sau mốc đến nay")}</div><div class="muted small">${miss.length} ngày chưa có clip</div></div>`; return; }
  let html = `<div class="qhead"><div>${foldTitle("after", "Sau mốc đến nay")} <span class="muted">các buổi live PewPew và PewPewGame từ 20 phút trở lên, so với danh sách phát và kênh của bạn</span></div>
    <div class="muted small">${miss.length} ngày chưa có clip · ${L.length - miss.length} ngày đã có/đã đánh dấu${(() => { const k = L.filter((g) => g.state === "skip").length; return k ? ` (trong đó ${k} live-no-talkshow)` : ""; })()} ·
      <a data-act="afterAll">${UI.afterAll ? "Chỉ hiện ngày chưa có clip" : "Hiện tất cả"}</a>
      ${apx && ST.ytdlpFound ? ` · <a data-act="afterExact">Lấy giờ chính xác cho ${apx} buổi (cần VPN)</a>` : ""}</div></div>`;
  if (und.length) html += `<div class="small muted note-after">${und.length} buổi live sau mốc chưa có ngày nên chưa so được.</div>`;
  if (apx) html += `<div class="small muted note-after">Ngày có dấu ? là ước tính (sai vài ngày), nên một buổi có thể bị báo thiếu hoặc bị coi là đã có nhầm. Bật VPN rồi lấy giờ chính xác để so cho đúng.</div>`;
  html += shown.length ? sbox("after", shown, (g) => dlTag(rowHtml(g), g.date)) : `<div class="empty">Không có ngày nào bị thiếu.</div>`;
  el.innerHTML = html;
  sboxFit(el, "after");
}

// ---------- khung cuộn: hiện 10 dòng đầu, cuộn để xem tiếp (dựng thêm dòng khi cuộn gần cuối, cho nhẹ) ----------
const SB = {};
function sbox(id, list, fn) {
  let info = "";
  if (UI.q) {
    list = list.filter((x) => norm(fn(x).replace(/<[^>]+>/g, " ")).includes(UI.q));
    info = `<div class="small muted sb-q">Tìm “${esc(UI.qRaw)}”: ${list.length ? `${list.length} kết quả` : "không có kết quả"}</div>`;
  }
  return info + sboxInner(id, list, fn);
}
function sboxInner(id, list, fn) {
  const prev = SB[id];
  const n = Math.min(list.length, Math.max(30, (prev && prev.n) || 0));
  SB[id] = { list, fn, n, top: prev ? prev.top : 0 };
  return `<div class="sbox" data-sb="${id}">${list.slice(0, n).map(fn).join("")}</div>`;
}
function sboxFit(el, id) {
  const box = el.querySelector(`.sbox[data-sb="${id}"]`), S = SB[id];
  if (!box || !S) return;
  const k = box.children;
  if (k.length > 10) { const h = k[10].offsetTop - k[0].offsetTop; if (h > 0) box.style.maxHeight = h + "px"; }
  box.scrollTop = S.top;
  KB.apply();
  box.onscroll = () => {
    S.top = box.scrollTop;
    if (S.n < S.list.length && box.scrollTop + box.clientHeight > box.scrollHeight - 400) {
      const more = S.list.slice(S.n, S.n + 30);
      S.n += more.length;
      box.insertAdjacentHTML("beforeend", more.map(S.fn).join(""));
    }
  };
}
// trạng thái người tải đánh dấu trên web (Đã tải, Bỏ qua, Đã làm xong): chỉ để bạn theo dõi
const DL_NAME = { tai: "Đã tải", bo: "Bỏ qua", xong: "Đã làm" };
// khoá theo dõi của một mục trên Lịch đăng (video đã có trên kênh, đã hẹn, gợi ý)
function entKey(e) {
  if (e.key) return e.key;
  if (e.it) return e.it.key;
  if (e.g && e.type === "talk" && e.g.date) return e.g.date;
  if (e.clip) return (M.clipKey && M.clipKey.get(e.clip.id)) || (e.type === "talk" ? e.clip.date || "" : "clip:" + e.clip.id);
  return e.type === "talk" ? e.date || "" : "";
}
function dlTag(html, key) {
  const d = WEB.dl && WEB.dl[key];
  const tag = (d && DL_NAME[d.s] ? `<span class="chip dl-${d.s}" title="Người tải đánh dấu trên web">Người tải: ${DL_NAME[d.s]}</span>` : "") + dueChip(key);
  return tag ? html.replace('<div class="qx">', `<div class="qx">${tag}`) : html;
}
// ---------- tìm kiếm, thu gọn mục, phím tắt ----------
// bỏ dấu, bỏ số 0 đầu ngày tháng (06/06 tìm được 6/6)
const norm = (t) => String(t || "").toLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g, "").replace(/đ/g, "d").replace(/\s+/g, " ").replace(/(^|[^\d])0(\d)/g, "$1$2");
const FOLD = new Set(JSON.parse(localStorage.getItem("ppt-fold") || "[]"));
const folded = (id) => FOLD.has(id) && !UI.q;
const foldTitle = (id, name) => `<b class="fold" data-act="fold" data-id="${id}" title="Bấm để ${FOLD.has(id) ? "mở" : "thu gọn"}">${FOLD.has(id) ? "▸" : "▾"} ${name}</b>`;
function renderLists() { renderNeed(); renderAfter(); renderQueue(); }
let qTimer = 0;
function setQuery(v) {
  UI.qRaw = v.trim(); UI.q = norm(UI.qRaw);
  for (const id of ["need", "after", "queue"]) delete SB[id];
  KB.idx = -1; SEL.clear(); selAnchor = -1;
  renderLists();
}
// Chọn nhiều dòng: Ctrl+bấm thêm hoặc bớt một dòng, Shift+bấm (hoặc Shift+mũi tên) chọn cả đoạn; rồi đánh dấu một lần.
const SEL = new Map(); // key -> kind
let selAnchor = -1;
function selSet(rows, on) { for (const r of rows) { if (!r.dataset.key) continue; if (on) SEL.set(r.dataset.key, r.dataset.kind); else SEL.delete(r.dataset.key); } }
function selRange(a, b) { const R = KB.rows(); const [i, j] = a < b ? [a, b] : [b, a]; selSet(R.slice(i, j + 1), true); }
function selClear() { SEL.clear(); selAnchor = -1; KB.apply(); }
function selBar() {
  let bar = document.getElementById("selbar");
  if (!SEL.size) { if (bar) bar.remove(); return; }
  if (!bar) { bar = document.createElement("div"); bar.id = "selbar"; bar.className = "selbar"; document.body.appendChild(bar); }
  bar.innerHTML = `<b>Đã chọn ${SEL.size} video</b><button class="primary" data-act="selMark" data-s="done">Xong cả ${SEL.size} (Enter)</button><button data-act="selMark" data-s="skip" title="Không có đoạn talkshow: tính là xong">Bỏ qua cả ${SEL.size}</button><button data-act="selClear">Bỏ chọn (Esc)</button>`;
}
async function selMark(s) {
  const items = [...SEL.entries()], on = vnDate(Math.floor(Date.now() / 1000));
  let n = 0;
  for (const [key, kind] of items) {
    const cur = (ST.marks || {})[key];
    if (cur && cur.s === s) continue;
    await saveMark(key, s, s === "done" && kind === "non" ? { on } : null);
    n++;
  }
  SEL.clear(); selAnchor = -1;
  render();
  toast(n ? `Đã ${s === "done" ? "ghi xong" : "bỏ qua (nhãn live-no-talkshow, tính là xong)"} ${n} video.` : "Các video đã chọn đã được đánh dấu từ trước.", 4000);
}
document.addEventListener("click", (ev) => {
  if (!ev.target.closest || ev.target.closest("button, a, input, textarea, select, summary, .fold")) return;
  const r = ev.target.closest(".sbox .q");
  if (!r || !r.dataset.key) return;
  const R = KB.rows(), i = R.indexOf(r);
  if (ev.ctrlKey || ev.metaKey) { if (!SEL.size && KB.idx >= 0 && R[KB.idx] && R[KB.idx] !== r) SEL.set(R[KB.idx].dataset.key, R[KB.idx].dataset.kind); if (SEL.has(r.dataset.key)) SEL.delete(r.dataset.key); else SEL.set(r.dataset.key, r.dataset.kind); selAnchor = i; }
  else if (ev.shiftKey) { if (selAnchor < 0) selAnchor = KB.idx >= 0 ? KB.idx : i; selRange(selAnchor, i); try { getSelection().removeAllRanges(); } catch {} }
  else { SEL.clear(); selAnchor = i; }
  KB.idx = i;
  KB.apply();
});
// Mũi tên lên/xuống chọn dòng trong Cần làm, Sau mốc đến nay, Hàng đợi; Enter đánh dấu Xong (Non-Talkshow: Đã đăng).
const KB = {
  idx: -1,
  rows: () => [...document.querySelectorAll(".sbox .q")],
  apply() {
    const R = KB.rows();
    for (const r of R) r.classList.toggle("msel", SEL.has(r.dataset.key));
    selBar();
    for (const r of document.querySelectorAll(".q.sel")) r.classList.remove("sel");
    if (KB.idx < 0) return;
    if (KB.idx >= R.length) KB.idx = R.length - 1;
    const r = R[KB.idx];
    if (r) r.classList.add("sel");
    return r;
  },
  move(d, extend) {
    const n = KB.rows().length;
    if (!n) return;
    const from = KB.idx;
    KB.idx = Math.max(0, Math.min(n - 1, KB.idx < 0 ? 0 : KB.idx + d));
    if (extend) { if (selAnchor < 0) selAnchor = from >= 0 ? from : KB.idx; SEL.clear(); selRange(selAnchor, KB.idx); }
    const r = KB.apply();
    if (r) { r.scrollIntoView({ block: "nearest" }); const box = r.closest(".sbox"); if (box && box.onscroll) box.onscroll(); }
  },
};
function dlCount(keys) {
  if (!WEB.dl) return "";
  const c = { tai: 0, bo: 0, xong: 0 };
  for (const k of keys) { const d = WEB.dl[k]; if (d && c[d.s] !== undefined) c[d.s]++; }
  return Object.entries(c).filter(([, v]) => v).map(([s, v]) => `${v} ${DL_NAME[s].toLowerCase()}`).join(", ");
}

// ---------- Cần làm ----------
// Thứ tự kéo thả: các video bạn đã xếp giữ nguyên những chỗ của chúng trong thứ tự gốc nhưng đổi chỗ cho nhau
// theo thứ tự bạn xếp; video mới (live mới, buổi mới tìm thấy) vẫn vào đúng chỗ tự nhiên của nó.
function savedOrder(kind) { const o = (ST.settings || {}).order; return (o && Array.isArray(o[kind])) ? o[kind] : []; }
function applyOrder(list, kind, keyOf) {
  const ord = savedOrder(kind);
  if (!ord.length) return list;
  const rank = new Map(ord.map((k, i) => [k, i]));
  const slots = [], picked = [];
  list.forEach((x, i) => { if (rank.has(keyOf(x))) { slots.push(i); picked.push(x); } });
  picked.sort((a, b) => rank.get(keyOf(a)) - rank.get(keyOf(b)));
  const out = list.slice();
  slots.forEach((i, j) => (out[i] = picked[j]));
  return out;
}
const dragRow = (h) => h.replace('<div class="q', '<div draggable="true" title="Kéo lên xuống để đổi thứ tự" class="q').replace(/(<div class="qd">)/, '$1<span class="grip">⠿</span>');
const needKey = (x) => (x.kind === "non" ? x.it.key : x.g.date);
async function needDrop(dragKeys, kind, targetKey, after) {
  const L = M.need || [];
  const keys = L.filter((x) => x.kind === kind).map(needKey);
  const moving = keys.filter((k) => dragKeys.includes(k));
  if (!moving.length) return;
  const rest = keys.filter((k) => !moving.includes(k));
  // chỗ thả: trước video cùng loại đầu tiên nằm sau điểm thả (trong danh sách xen kẽ)
  let at = L.findIndex((x) => needKey(x) === targetKey);
  if (at < 0) return;
  if (after) at++;
  let ins = rest.length;
  for (let i = at; i < L.length; i++) if (L[i].kind === kind && !moving.includes(needKey(L[i]))) { ins = rest.indexOf(needKey(L[i])); break; }
  const next = [...rest.slice(0, ins), ...moving, ...rest.slice(ins)];
  if (next.join("|") === keys.join("|")) return;
  const order = Object.assign({ non: [], talk: [] }, (ST.settings || {}).order || {});
  order[kind] = next.slice(0, 600);
  await saveSettings({ order });
  render();
  const pos = next.indexOf(moving[0]) + 1;
  toast(`${moving.length > 1 ? `Đã chuyển ${moving.length} video` : "Đã chuyển"} lên vị trí ${pos} trong ${kind === "non" ? NON : "Talkshow"}. Lịch đăng xếp lại theo thứ tự mới.`, 3500);
  webPushSoon();
}
const DRAG = { keys: null, kind: "", over: null };
document.addEventListener("dragstart", (ev) => {
  const r = ev.target.closest && ev.target.closest('.sbox[data-sb="need"] .q');
  if (!r || ev.target !== r) return;
  const kind = r.dataset.kind, k = r.dataset.key;
  DRAG.kind = kind;
  DRAG.keys = SEL.has(k) && SEL.size > 1 ? [...SEL].filter(([, kd]) => kd === kind).map(([kk]) => kk) : [k];
  r.classList.add("dragging");
  try { ev.dataTransfer.effectAllowed = "move"; ev.dataTransfer.setData("text/plain", k); } catch {}
});
function dragClear() { for (const e of document.querySelectorAll(".drop-before,.drop-after,.dragging")) e.classList.remove("drop-before", "drop-after", "dragging"); }
document.addEventListener("dragover", (ev) => {
  if (!DRAG.keys) return;
  const r = ev.target.closest && ev.target.closest('.sbox[data-sb="need"] .q');
  if (!r) return;
  ev.preventDefault();
  const rc = r.getBoundingClientRect(), after = ev.clientY > rc.top + rc.height / 2;
  if (DRAG.over !== r || DRAG.after !== after) {
    for (const e of document.querySelectorAll(".drop-before,.drop-after")) e.classList.remove("drop-before", "drop-after");
    r.classList.add(after ? "drop-after" : "drop-before");
    DRAG.over = r; DRAG.after = after;
  }
});
document.addEventListener("drop", (ev) => {
  if (!DRAG.keys) return;
  const r = ev.target.closest && ev.target.closest('.sbox[data-sb="need"] .q');
  const d = { ...DRAG };
  DRAG.keys = null; DRAG.over = null; dragClear();
  if (!r) return;
  ev.preventDefault();
  const rc = r.getBoundingClientRect();
  needDrop(d.keys, d.kind, r.dataset.key, ev.clientY > rc.top + rc.height / 2).catch((e) => toast(e.message, 4000));
});
document.addEventListener("dragend", () => { DRAG.keys = null; DRAG.over = null; dragClear(); });
function renderNeed() {
  const el = $("#need");
  const L = M.need || [];
  if (!L.length) { el.innerHTML = M.total ? `<div class="qhead"><div><b>Cần làm</b> <span class="muted">không còn mục nào chưa làm</span></div></div>` : ""; return; }
  let html = `<div class="qhead"><div>${foldTitle("need", "Cần làm")}${folded("need") ? "" : ` <span class="muted">xen kẽ Non-Talkshow và Talkshow, Non-Talkshow trước. Non-Talkshow: PewPew Show trước, rồi buổi IRL (đăng không công khai). Talkshow: buổi gần đây còn thiếu, rồi từ mốc lùi về trước.</span>`}</div>
    <div class="small"><span class="tchip t-non">${NON} ${M.needNon}</span> <span class="tchip t-talk">Talkshow ${M.needTalk}</span></div></div>`;
  if (folded("need")) { el.innerHTML = html; return; }
  const dc = dlCount(L.map((x) => (x.kind === "non" ? x.it.key : x.g.date)));
  if (dc) html += `<div class="small muted note-after">Người tải trên web: ${dc}</div>`;
  if (webOn()) {
    const unk = vpnUnknownIds().length;
    const nd = dlPlan().length;
    const ne = vpnErrList().length;
    html += `<div class="small muted note-after">Thẻ Cần tải trên web chỉ có video bạn để "Cần VPN": ${nd} mục.${unk ? ` Còn ${unk} video sắp tới chưa kiểm tra, đang tính là không cần VPN: <a data-act="vpnCheck" title="Chỉ đọc thông tin, không tải">tắt VPN rồi bấm vào đây để kiểm tra</a>, hoặc bấm ô VPN ở từng video.` : " Bấm ô VPN ở từng video để đổi."}${ne ? ` <a data-act="vpnErrs">${UI.vpnErrs ? "Ẩn" : "Xem"} ${ne} video lỗi khi kiểm tra</a>` : ""}</div>`;
    if (ne && UI.vpnErrs) html += vpnErrHtml();
  }
  // 0.3.2: clip bạn đánh dấu Cần soát lại, để quay lại tìm buổi live đúng
  const rvs = Object.entries(ST.marks || {}).filter(([k, v]) => k.startsWith("review:") && v).map(([k, v]) => ({ id: k.slice(7), ...v }))
    .sort((a, b) => (a.stage || 9) - (b.stage || 9) || String(a.date || "").localeCompare(String(b.date || "")));
  if (rvs.length) {
    const cById = new Map(M.clips.map((c) => [c.id, c]));
    html += `<div class="small muted note-after">${rvs.length} clip cần soát lại. <a data-act="reviews">${UI.reviews ? "Ẩn" : "Xem danh sách"}</a></div>`;
    if (UI.reviews) html += `<div class="ytbox doubts">${rvs.slice(0, 80).map((r) => { const c = cById.get(r.id) || { id: r.id, title: r.title || r.id }; const by = [...M.list, ...M.afterList].find((g) => g.clips.some((x) => x.id === r.id));
      return `<div class="small near">Clip <a data-act="open" data-id="${esc(r.id)}" title="${esc(c.title || "")}">${c.date ? fmtDate(c.date) : esc(shortT(c.title || r.id, 40))}</a>${c.dur ? ` (${fmtDur(durSec(c.dur))})` : ""}${by ? `, đang ghép buổi ${fmtDate(by.date)}` : ", chưa gắn buổi nào"}: ${esc(r.note || "")} · <a data-act="unreview" data-id="${esc(r.id)}">Bỏ nhãn</a> · <a data-act="clipx" data-x="nolive" data-id="${esc(r.id)}" title="Clip của PewPew nhưng buổi live gốc không có trong dữ liệu: thôi ghép, thôi nhắc">Không có buổi gốc</a> · <a data-act="clipx" data-x="notpew" data-id="${esc(r.id)}" title="Clip từ live của người khác: thôi ghép, thôi nhắc">Không phải live của PewPew</a>${c.date ? " · " + liveAround(by ? by.date : c.date, c) : ""} · ${webOn() ? (xemOf(r) ? `<a data-act="xemOff" data-id="${esc(r.id)}" title="Bỏ clip này khỏi thẻ Cần xem trên web">Thôi nhờ người ở Việt Nam xem</a>` : `<a data-act="xemOn" data-id="${esc(r.id)}" title="Đưa clip này lên thẻ Cần xem trên web, kèm các buổi live quanh ngày clip">Nhờ người ở Việt Nam xem</a>`) : ""}${xaHtml(r)}</div>`; }).join("")}</div>`;
  }
  // 0.3.3: clip không đem đi ghép (không có buổi live gốc, hoặc không phải live của PewPew), bỏ nhãn được
  const xs = Object.entries(ST.marks || {}).filter(([k, v]) => k.startsWith("clipx:") && v && CLIPX[v.s]).map(([k, v]) => ({ id: k.slice(6), s: v.s }));
  if (xs.length) {
    const cById = new Map(M.clips.map((c) => [c.id, c]));
    const nl = xs.filter((x) => x.s === "nolive").length;
    html += `<div class="small muted note-after">${xs.length} clip không đem đi ghép (${nl} không có buổi live gốc, ${xs.length - nl} không phải live của PewPew). <a data-act="clipxs">${UI.clipxs ? "Ẩn" : "Xem"}</a></div>`;
    if (UI.clipxs) html += `<div class="ytbox doubts">${xs.map((x) => { const c = cById.get(x.id) || { title: x.id }; return `<div class="small near"><a data-act="open" data-id="${esc(x.id)}" title="${esc(c.title || "")}">${esc(shortT(c.title || x.id, 60))}</a>: ${CLIPX[x.s]} · <a data-act="unclipx" data-id="${esc(x.id)}">Bỏ nhãn</a></div>`; }).join("")}</div>`;
  }
  // 0.2.34: clip app ghép chưa chắc, để bạn xác nhận (các buổi này tạm tính là đã có clip)
  const doubt = [...M.list, ...M.afterList].filter((g) => g.state === "clip" && g.conf === "maybe" && !g.pinned && !reviewOf(g.clips[0].id));
  if (doubt.length) {
    html += `<div class="small muted note-after">${doubt.length} buổi đang tạm tính là đã có clip nhưng app chưa chắc. <a data-act="doubts">${UI.doubts ? "Ẩn" : "Xem và xác nhận"}</a></div>`;
    if (UI.doubts) html += `<div class="ytbox doubts">${doubt.slice(0, 40).map((g) => { const c = g.clips[0]; return `<div class="small near">Buổi <b>${fmtDate(g.date)}${g.approx ? "?" : ""}</b> (${esc(shortT(gTitle(g), 50))}) ← clip <a data-act="open" data-id="${c.id}" title="${esc(c.title)}">${fmtDate(c.date)}</a>${c.dur ? ` (${fmtDur(durSec(c.dur))})` : ""}: ${esc(g.why || "")} · <a data-act="pinClip" data-d="${g.date}" data-id="${c.id}">Đúng</a> · <a data-act="noClip" data-d="${g.date}" data-id="${c.id}">Không phải</a> · <a data-act="clipx" data-x="nolive" data-id="${c.id}">Không có buổi gốc</a> · <a data-act="clipx" data-x="notpew" data-id="${c.id}">Không phải live của PewPew</a> · ${liveAround(g.date, c)}</div>`; }).join("")}</div>`;
  }
  if (savedOrder("non").length || savedOrder("talk").length) html += `<div class="small muted note-after">Đang dùng thứ tự bạn kéo thả. <a data-act="orderReset">Về thứ tự gốc</a></div>`;
  // 0.3.2: Cần làm hiện 6 mục cho gọn; bấm Xem tất cả để thấy phần còn lại (dữ liệu không đổi)
  const NEED_N = 6, showAll = UI.needAll || UI.q;
  html += sbox("need", showAll ? L : L.slice(0, NEED_N), (x) => dragRow(dlTag(x.kind === "non" ? spRow(x.it) : rowHtml(x.g, true).replace('class="q', 'class="q talk'), x.kind === "non" ? x.it.key : x.g.date)));
  if (!UI.q && L.length > NEED_N) html += `<div class="small muted note-after">${UI.needAll ? `Đang hiện cả ${L.length} mục. <a data-act="needAll">Thu gọn</a>` : `Đang hiện ${NEED_N} trong ${L.length} mục. <a data-act="needAll">Xem tất cả</a>`}</div>`;
  el.innerHTML = html;
  sboxFit(el, "need");
}

// ---------- Non-Talkshow ----------
function spStatus(it, slot) {
  const k = esc(it.key);
  if (it.state === "clip") return it.clips.map((c) => `<a data-act="open" data-id="${c.id}" class="chip ok" title="${esc(c.title)}">${c.onChannel ? "Đã có trên kênh" : `Đã có clip #${c.idx}`}${it.g.nextDay || it.g.fuzzy ? ` (${fmtDate(it.g.nightOf).slice(0, -5)})` : ""}</a>`).join(" ");
  if (it.state === "done") return `<span class="chip ok">Đã xong${it.mark.on ? ` · đăng ${fmtDate(it.mark.on)}` : ""}</span> <a class="small" data-act="spMark" data-k="${k}" data-s="">Hoàn tác</a>`;
  if (it.state === "skip") return `<span class="chip nt" title="Bạn bấm Bỏ qua vì buổi này không có talkshow: tính là xong">live-no-talkshow</span> <a class="small" data-act="spMark" data-k="${k}" data-s="">Hoàn tác</a>`;
  if (slot) return `<button class="small primary" data-act="spMark" data-k="${k}" data-s="done" data-on="${slot}">Đã đăng/hẹn giờ ${fmtDate(slot).slice(0, -5)}</button>`;
  return `<button class="small" data-act="spMark" data-k="${k}" data-s="done" data-on="${vnDate(Math.floor(Date.now() / 1000))}" title="Ghi là đã đăng hôm nay">Đã đăng</button><button class="small" data-act="spMark" data-k="${k}" data-s="skip" title="Không có đoạn talkshow: tính là xong">Bỏ qua</button>`;
}
function spRow(it) {
  const cls = it.state === "todo" ? "" : it.state === "skip" ? " skip" : " done";
  return `<div class="q sp t-${it.type}${cls}" data-key="${esc(it.key)}" data-kind="non">
    <div class="qd"><span class="tchip t-non">${NON}</span>${it.date ? `<span class="dt">${it.approx ? "tháng " + fmtDate(it.date).replace(/^1\//, "") : fmtDate(it.date)}</span><span class="wd">${it.approx ? "" : weekday(it.date)}</span>` : `<span class="small muted">chưa rõ ngày</span>`}</div>
    <div class="qs">${it.onlyClip ? `<div class="st"><a class="t" data-act="open" data-id="${it.clips[0].id}">${esc(it.title)}</a></div>` : groupLinks(it.g)}</div>
    <div class="qx">${spStatus(it)}</div></div>`;
}
function renderSpecial() {
  const el = $("#special");
  const S = M.sp;
  if (!S || !S.n) { el.innerHTML = ""; return; }
  const pct = Math.round((S.done / S.n) * 100);
  let html = `<div class="qhead"><div><b class="sp-title">Non-Talkshow</b> <span class="muted">PewPew Show cũ, buổi IRL, bán hàng: đăng thứ 3 và thứ 5. Phần chưa làm nằm ở mục Cần làm.</span></div>
    <div class="small">Đã xong <b>${S.done}/${S.n}</b> · còn <b>${S.n - S.done}</b>${S.skip ? ` <span class="muted">(trong đó ${S.skip} live-no-talkshow)</span>` : ""}</div></div>
    <div class="spbar">${Object.entries(S.byType).map(([t, v]) => `<div class="t-${t}" style="width:${(v.done / S.n) * 100}%" title="${SP_NAME[t]} ${v.done}/${v.n}"></div>`).join("")}</div>
    <div class="sp-stats">${Object.entries(S.byType).filter(([, v]) => v.n).map(([t, v]) => `<span class="tchip t-${t}">${SP_NAME[t]} ${v.done}/${v.n}</span>`).join("")}</div>
`;
  const fin = S.items.filter((it) => it.state !== "todo").sort((a, b) => ((a.date || "") < (b.date || "") ? 1 : -1));
  if (fin.length) html += `<details class="sp-done"${UI.spDoneOpen ? " open" : ""}><summary>Đã xong (${fin.length})</summary>${fin.map(spRow).join("")}</details>`;
  el.innerHTML = html;
}

const CAL_NAME = { ...SP_NAME, talk: "Talkshow" };
const shortT = (t, n = 64) => { t = String(t || "").replace(/^\[pewpew\]\s*(reup\s*)?/i, ""); return t.length > n ? t.slice(0, n - 1) + "…" : t; };
const dm = (d) => fmtDate(d).slice(0, -5);
function calEntry(e, cls, extra, key) {
  const name = e.live ? "Live mới" : CAL_NAME[e.type];
  return `<div class="ce t-${e.type}${cls ? " " + cls : ""}"><span class="tchip t-${e.type}">${name}</span> <span class="ct" title="${esc(e.title)}">${esc(shortT(e.title))}</span>${e.date ? ` <span class="muted">(${fmtDate(e.date)})</span>` : ""}${extra || ""}</div>`;
}
function openBtn(g) {
  const id = g && ((g.streams[0] && g.streams[0].id) || (g.md[0] && g.md[0].links[0] && g.md[0].links[0].id));
  return id ? `<button class="small" data-act="open" data-id="${id}">Mở</button>` : "";
}
function renderCal() {
  const el = $("#cal");
  const C = M.cal;
  if (!C) { el.innerHTML = ""; return; }
  let html = `<div class="qhead"><div><b>Lịch đăng</b> <span class="muted">thứ 3 và thứ 5 cho Non-Talkshow, ngày khác đăng talkshow cũ</span></div>
    <div class="small">Đã hẹn đến <b>${weekday(C.lastTaken)} ${fmtDate(C.lastTaken)}</b>${C.newLives.length ? ` · <b>${C.newLives.length}</b> live mới chưa làm` : ""}</div></div>
    <div class="cal-yt small">YouTube: ${ytLine()}${(ST.youtube || {}).lastErr ? ` <span class="bad-t">${esc(ST.youtube.lastErr)}</span>` : ""} <button class="primary" data-act="scanAll"${JOB.state === "running" ? " disabled" : ""}>Quét lại</button> ${(ST.youtube || {}).connected ? "" : (ST.youtube || {}).expired ? `<button class="small primary" data-act="ytReconnect">Kết nối lại YouTube</button>` : `<button class="small" data-act="openSettings">Nối YouTube để tự điền lịch</button>`}</div>
    <div class="cal-legend">${["talk", "non"].map((t) => `<span class="tchip t-${t}">${CAL_NAME[t]}</span>`).join("")}<span class="small muted">Viền liền là đã hẹn hoặc đã đăng, viền đứt là gợi ý.</span></div>
    <div class="cal"><div class="cal-grid">${["T2", "T3", "T4", "T5", "T6", "T7", "CN"].map((w, i) => `<div class="cal-wd${i === 1 || i === 3 ? " slot" : ""}">${w}${i === 1 || i === 3 ? " · Non" : ""}</div>`).join("")}`;
  for (const x of C.days) {
    const cls = ["day", x.past ? "past" : "", x.today ? "today" : "", x.slot ? "slot" : ""];
    let body = "";
    if (x.live) {
      cls.push("live");
      body += calEntry({ type: "talk", live: true, title: gTitle(x.live), date: x.live.date }, "plan");
      if (x.bumped) body += x.bumped.map((e) => calEntry(e, "bumped", x.moveTo ? ` <span class="mv">dời sang ${weekday(x.moveTo)} ${dm(x.moveTo)}</span>` : ` <span class="mv">chưa có ngày trống để dời</span>`)).join("");
      body += `<div class="sa">${openBtn(x.live)}${ytOn() ? "" : `<button class="small primary" data-act="calLive" data-d="${x.date}">${x.bumped ? "Đã chèn và dời xong" : `Đã hẹn giờ ${dm(x.date)}`}</button>`}</div>`;
    } else if (x.items.length) {
      cls.push("taken");
      body += x.items.map((e) => {
        const st = `<span class="chip ok">${x.past || (e.clip && !e.sched) ? "Đã đăng" : "Đã hẹn"}</span>`;
        const undo = e.key ? ` <a class="small" data-act="calUndo" data-k="${esc(e.key)}">Bỏ hẹn</a>` : e.clip && (ST.marks || {})["pub:" + e.clip.id] ? ` <a class="small" data-act="calUndo" data-k="pub:${e.clip.id}">Hoàn tác dời</a>` : "";
        return calEntry(e, "", ` ${st}${undo}`, entKey(e));
      }).join("");
    } else if (x.moveIn) {
      cls.push("plan");
      body += x.moveIn.map((e) => calEntry(e, "plan", ` <span class="mv">dời tới đây</span>`)).join("");
    } else if (x.plan) {
      cls.push("plan");
      const p = x.plan;
      if (p.g) body += calEntry({ type: "talk", title: gTitle(p.g), date: p.g.date }, "plan", "", p.g.date) + `<div class="sa">${openBtn(p.g)}${ytOn() ? "" : `<button class="small" data-act="calSched" data-k="${p.g.date}" data-on="${x.date}">Đã hẹn giờ ${dm(x.date)}</button>`}</div>`;
      else body += calEntry({ type: p.type, title: p.it.title, date: p.it.date }, "plan", "", p.it.key) + `<div class="sa">${openBtn(p.it.g)}${ytOn() ? "" : spStatus(p.it, x.date)}</div>`;
    } else body += `<div class="ce empty muted">${x.past ? "Không có video" : x.slot ? "Hết mục Non-Talkshow" : "Hết talkshow trong hàng đợi"}</div>`;
    const t0 = x.live ? "talk" : x.items[0] ? x.items[0].type : x.moveIn ? "talk" : x.plan ? x.plan.type : "";
    // ngày còn phải làm (gợi ý, live mới, dời tới): tô màu theo số ngày còn lại
    const todo = !x.past && (x.live || x.moveIn || (x.plan && (x.plan.g || (x.plan.it && x.plan.it.state === "todo"))));
    const n = todo ? daysLeft(x.date) : 99;
    if (todo && dueCls(n)) cls.push(dueCls(n));
    html += `<div class="${cls.filter(Boolean).join(" ")}${t0 ? " t-" + t0 : ""}"><div class="dh">${weekday(x.date)} ${dm(x.date)}${x.today ? " · hôm nay" : ""}${todo && n > 0 && n <= 5 ? ` <span class="dleft">${leftTxt(n)}</span>` : ""}</div>${body}</div>`;
  }
  html += `</div></div><div class="small muted note-after">Có live mới thì app xếp nó vào ngày sau buổi live, talkshow đã hẹn ngày đó dời ra ngày trống đầu tiên sau ngày xa nhất đã hẹn. ${(ST.youtube || {}).connected ? "Hẹn giờ trên YouTube Studio xong, bấm Quét lại (hoặc quay lại cửa sổ app) là lịch tự cập nhật, không cần bấm Đã hẹn giờ." : "Chưa nối YouTube thì bấm Đã hẹn giờ sau khi bạn hẹn giờ trên YouTube để app ghi lại."}</div>`;
  el.innerHTML = html;
}

const dayNum = (d) => Math.round(Date.parse(d + "T00:00:00Z") / 86400000);
// 0.2.33: buổi live của PewPew (cả hai kênh) quanh ngày ghi trên clip, để đối chiếu mà không phải mở kênh.
// Ngày theo giờ Việt Nam; ngày còn ước tính có dấu "?". Bấm để mở hoặc đóng danh sách.
function liveNear(date, days = 2) {
  const out = [], n0 = dayNum(date);
  for (const [id, s] of Object.entries(ST.streams || {})) {
    const d = dateOf(s);
    if (!d || !s.src || Math.abs(dayNum(d) - n0) > days || (s.d && durSec(s.d) < MIN_SEC)) continue;
    out.push({ id, d, s, dd: dayNum(d) - n0, approx: isApprox(s) });
  }
  return out.sort((a, b) => a.d.localeCompare(b.d) || ((a.s.rts || a.s.ts || 0) - (b.s.rts || b.s.ts || 0)));
}
function liveAround(gdate, c) {
  const k = gdate + "|" + c.id, L = liveNear(c.date), open = UI.nearOpen && UI.nearOpen.has(k);
  const same = L.filter((x) => x.dd === 0 && !x.approx).length, sameApx = L.filter((x) => x.dd === 0 && x.approx).length;
  const sum = same ? `${same} buổi live đúng ngày ${dm(c.date)}` : sameApx ? `${sameApx} buổi live ngày ${dm(c.date)}? (ngày ước tính)` : `không có buổi live nào ngày ${dm(c.date)}`;
  let h = `<a data-act="nearLive" data-k="${esc(k)}" title="Buổi live trên kênh PewPew và PewPew Game trong 2 ngày trước và sau ngày ghi trên clip">${open ? "▾" : "▸"} Live quanh ngày này: ${sum}${L.length ? `, ${L.length} buổi trong ±2 ngày` : ""}</a>`;
  if (open) h += `<div class="nl">${L.length ? L.map((x) => `<div class="nl-r${x.dd === 0 ? (x.approx ? " apx" : " same") : ""}${x.id === g0(gdate, x.id) ? " me" : ""}"><span class="nl-d">${dm(x.d)}${x.approx ? "?" : ""} ${weekday(x.d)}</span><span class="nl-c">${/pewpewgame/i.test(x.s.src) ? "PewPew Game" : "PewPew"}</span><span class="nl-l">${x.s.d ? fmtDur(durSec(x.s.d)) : ""}</span><a class="nl-t" data-act="open" data-id="${x.id}" title="${esc(x.s.t || x.id)}">${esc(x.s.t || x.id)}</a>${x.dd === 0 && !x.approx ? `<span class="chip ok">trùng ngày</span>` : x.approx ? `<span class="chip ghost">ngày ước tính</span>` : ""}</div>`).join("") : `<div>Không có buổi live nào trong 2 ngày trước và sau ${fmtDate(c.date)}.</div>`}</div>`;
  return h;
}
// buổi live đang xem có trong danh sách không (để tô nhẹ dòng của chính nó)
function g0(gdate, id) {
  const g = (M.list || []).concat(M.afterList || []).find((x) => x.date === gdate);
  return g && g.streams.some((s) => s.id === id) ? id : "";
}
function rowHtml(g, chip) {
  const st = g.state;
  const cls = st === "todo" ? "" : st === "skip" ? " skip" : " done";
  let status = "";
  if (st === "clip") status = g.clips.map((c) => `<a data-act="open" data-id="${c.id}" class="chip ok" title="${esc(c.title)}${g.nightOf ? ` (clip ghi ngày ${fmtDate(g.nightOf)}${g.fuzzy ? `, lệch ${g.fuzzy} ngày so với ngày ${g.approx ? "ước tính" : "live"}` : g.nextDay ? ", giờ Việt Nam là hôm sau" : ", live qua đêm"})` : ""}">${c.onChannel ? "Đã có trên kênh" : `Đã có clip #${c.idx}`}${g.nightOf ? (g.nextDay || g.fuzzy ? ` (${fmtDate(g.nightOf).slice(0, -5)})` : " (đêm trước)") : ""}</a>`).join(" ");
  else if (st === "done") status = `<span class="chip ok">Đã xong</span> <a class="small" data-act="mark" data-d="${g.date}" data-s="">Hoàn tác</a>`;
  else if (st === "skip") status = `<span class="chip nt" title="Bạn bấm Bỏ qua vì buổi này không có talkshow: tính là xong">live-no-talkshow</span> <a class="small" data-act="mark" data-d="${g.date}" data-s="">Hoàn tác</a>`;
  else status = `<button class="small" data-act="mark" data-d="${g.date}" data-s="done">Xong</button><button class="small" data-act="mark" data-d="${g.date}" data-s="skip" title="Không có đoạn talkshow: tính là xong">Bỏ qua</button>`;
  if (st === "clip" && g.conf === "maybe" && !g.pinned) status += ` <span class="chip warn" title="${esc(g.why || "")}">chưa chắc</span> <a class="small" data-act="pinClip" data-d="${g.date}" data-id="${g.clips[0].id}" title="Clip này đúng là của buổi này">Đúng</a> <a class="small" data-act="noClip" data-d="${g.date}" data-id="${g.clips[0].id}" title="Clip này không phải của buổi này: buổi về Cần làm nếu không có clip nào khác">Không phải</a>`;
  if (st === "clip") { const rv = reviewOf(g.clips[0].id); status += rv ? ` <span class="chip warn" title="${esc(rv.note || "")}">cần soát lại</span>` : ` <a class="small" data-act="review" data-id="${g.clips[0].id}" title="Đánh dấu để soát lại sau, kèm ghi chú ngắn">Cần soát lại</a>`; }
  if (st === "clip" && g.pinned) status += ` <a class="small" data-act="mark" data-d="${g.date}" data-s="" title="Bạn đã gắn clip này cho buổi này; bỏ gắn thì app tự ghép lại">Bỏ gắn tay</a>`;
  // buổi chưa có clip: clip gần đó (±3 ngày) đang tính cho buổi nào, để bạn thấy và đổi nếu app ghép sai
  const near = st === "todo" && g.near && g.near.length ? g.near.map(({ c, by }) => `<div class="small muted near">Clip <a data-act="open" data-id="${c.id}" title="${esc(c.title)}">${fmtDate(c.date)}</a>${c.dur ? ` (${fmtDur(durSec(c.dur))})` : ""} ${by ? `đang tính cho buổi ${fmtDate(by.date)}${by.pinned ? " (bạn gắn)" : ""}` : "chưa gắn buổi nào"} · <a data-act="pinClip" data-d="${g.date}" data-id="${c.id}">Clip này của buổi này</a> · ${liveAround(g.date, c)}</div>`).join("") : "";
  const files = [g.srcFiles.length ? `<span class="chip info">Nguồn ${fmtGB(g.srcBytes)}</span>` : "", g.outFiles.length ? `<span class="chip info">Có thành phẩm</span>` : ""].join("");
  return `<div class="q${cls}${M.next === g ? " is-next" : ""}" data-key="${g.date}" data-kind="talk"${chip ? "" : ` id="d-${g.date}"`}>
    <div class="qd">${chip ? `<span class="tchip t-talk">Talkshow</span>` : ""}<span class="dt">${fmtDate(g.date)}${g.approx ? "?" : ""}</span><span class="wd">${weekday(g.date)}</span>${g.isAnchor ? `<span class="chip">mốc</span>` : ""}${g.approx ? `<span class="small muted">ước tính</span>` : ""}${g.after && g.recent && st === "todo" ? `<span class="small muted">mới live</span>` : ""}</div>
    <div class="qs">${groupLinks(g)}</div>
    <div class="qx">${files}${status}${st === "todo" && !g.isAnchor && !g.after ? `<a class="setanchor small" data-act="setAnchorDate" data-d="${g.date}" title="Bắt đầu hàng đợi từ ngày này">Đặt làm mốc</a>` : ""}</div>
    ${near ? `<div class="qn">${near}</div>` : ""}
  </div>`;
}

// ---------- 0.3.1: so phụ đề cho các lần ghép chưa chắc ----------
// Kết quả do app tính ở máy (store capm): điểm là tỉ lệ cụm 4 chữ của clip có trong phụ đề buổi live.
// Chắc khi buổi cao nhất từ 30% trở lên và gấp 2,5 lần buổi thứ hai.
function capVerdict(id) {
  const r = (ST.capm || {})[id];
  if (!r || r.err) return null;
  const sc = Object.entries(r.scores || {}).filter(([, v]) => v >= 0).sort((a, b) => b[1] - a[1]);
  if (!sc.length) return null;
  const [best, s1] = sc[0], s2 = sc[1] ? sc[1][1] : 0;
  return s1 >= 0.3 && s1 >= 2.5 * s2 ? { best, score: s1 } : { best: null, score: s1 };
}
function capWhy(id) {
  const r = (ST.capm || {})[id];
  if (!r) return "";
  if (r.err) return "phụ đề: " + r.err;
  const v = capVerdict(id), errs = Object.values(r.errs || {});
  if (v && v.score >= 0) return `phụ đề không trùng rõ buổi nào (cao nhất ${Math.round(v.score * 100)}%)` + (errs.length ? `; ${errs.length} buổi không đọc được phụ đề: ${errs[0]}` : "");
  return errs.length ? `không đọc được phụ đề buổi live: ${errs[0]}` : "";
}
const CAPM = { at: 0, timer: 0 };
// gửi các clip ghép chưa chắc (và clip chưa gắn buổi nào) cho app so phụ đề, tối đa 10 phút một lần
async function capmKick() {
  if (!(ST.youtube || {}).connected || Date.now() - CAPM.at < 600000) return;
  const day = Math.floor(Date.now() / 86400000), C = ST.capm || {};
  const fresh = (id) => { const r = C[id]; return r && (!r.err || Math.floor(r.at / 86400) === day) && Date.now() / 1000 - r.at < 14 * 86400; };
  const items = [], seen = new Set();
  const add = (c) => { if (!c || !c.date || seen.has(c.id) || fresh(c.id)) return; const lives = liveNear(c.date, 2).map((x) => x.id).slice(0, 12); if (lives.length) { seen.add(c.id); items.push({ clip: c.id, lives }); } };
  for (const g of [...M.list, ...M.afterList]) if (g.state === "clip" && g.conf === "maybe" && !g.pinned) add(g.clips[0]);
  for (const g of [...M.list, ...M.afterList]) if (g.state === "todo") for (const n of g.near || []) if (!n.by) add(n.c);
  if (!items.length) return;
  CAPM.at = Date.now();
  try { await api("/api/capm/run", { items: items.slice(0, 40) }); } catch { return; }
  clearInterval(CAPM.timer);
  CAPM.timer = setInterval(async () => {
    try {
      const s = await api("/api/capm/status", {});
      if (!s.running) { clearInterval(CAPM.timer); ST = await api("/api/state"); renderBg(); }
    } catch {}
  }, 15000);
}

// ---------- 0.2.34: tự tải stream cũ qua ChatOverlay ----------
// Mỗi ngày app gợi ý vài video cần tải tiếp theo Lịch đăng (bỏ video đã có trên máy), trong giới hạn dung lượng.
// Bạn xem, bỏ video sai, rồi bấm Duyệt: app ghi danh sách cho ChatOverlay trên cùng máy, ChatOverlay tải video,
// tiếng và chat vào thư mục video nguồn. Không có gì được tải trước khi bạn bấm Duyệt.
const AUTO = { st: null, timer: 0, done: "" };
const autoOn = () => !!settings().autoDl;
function autoCfg() { const s = settings(); return { count: Math.max(1, Math.min(10, +s.autoCount || 3)) }; }
function vpnIsOn() { const a = (ST.access || {})[settings().vpnRefId]; return !!(a && a.s === "ok" && Date.now() / 1000 - a.at < 3 * 3600); }
function onDiskIds() {
  const ids = new Set();
  for (const f of (SCAN.src && SCAN.src.files) || []) { const m = /\[([A-Za-z0-9_-]{11})\]/.exec(f.name); if (m) ids.add(m[1]); }
  return ids;
}
// video của một mục cần tải: bản chính (không lấy bản dự phòng), kèm ngày thật hay ước tính, kênh, thời lượng
function autoVideos(g) {
  const gbh = M.cfg.gbPerHour || 2, out = [];
  for (const l of webLinks(g)) {
    if (l.alt || !(g.streams.length || g.md.length)) continue;
    const s = (ST.streams || {})[l.id] || {};
    const md = g.md.find((e) => e.links.some((x) => x.id === l.id));
    const d = s.src ? dateOf(s) : md ? md.date : g.date;
    const approx = s.src ? isApprox(s) : !!(md && md.approx);
    out.push({ id: l.id, label: l.label, min: l.min, gb: Math.round((l.min / 60) * gbh * 10) / 10, date: d, approx, ch: s.src ? (/pewpewgame/i.test(s.src) ? "PewPew Game" : "PewPew") : "kênh khác", need: vpnOf(l.id) === "need" });
  }
  return out;
}
function autoList() {
  if (!autoOn() || !M.cal) return { rows: [], left: 0 };
  const st = AUTO.st || {}, S = st.status || {}, queued = new Set((st.items || []).map((i) => i.id));
  const skip = new Set(settings().autoSkip || []), disk = onDiskIds(), u = usage(), vpn = vpnIsOn();
  let left = u.scanned ? u.left - 5e9 : Infinity; // chừa 5 GB
  const rows = [];
  for (const r of planRows(300)) {
    if (rows.length >= autoCfg().count) break;
    if (skip.has(r.key)) continue;
    const vids = autoVideos(r.g).filter((v) => !disk.has(v.id) && (S[v.id] || {}).state !== "done");
    if (!vids.length) continue;
    const isQ = vids.some((v) => queued.has(v.id));
    const take = vids.filter((v) => !v.need || vpn);
    const gb = take.reduce((a, v) => a + v.gb, 0);
    if (!isQ && gb * 1e9 > left) { rows.push({ ...r, vids, gb, noRoom: true }); break; }
    if (!isQ) left -= gb * 1e9;
    rows.push({ ...r, vids, gb, queued: isQ });
  }
  return { rows, left, vpn };
}
const AUTO_ST = { queued: "chờ tải", running: "đang tải", done: "đã tải xong", retry: "lỗi, chờ thử lại", failed: "lỗi, đã thử 2 lần" };
function renderAuto() {
  const el = $("#autodl");
  if (!el) return;
  if (!autoOn()) { el.classList.add("hidden"); el.innerHTML = ""; return; }
  el.classList.remove("hidden");
  const L = autoList(), st = AUTO.st || {}, S = st.status || {}, queued = new Set((st.items || []).map((i) => i.id));
  const fresh = L.rows.filter((r) => !r.queued && !r.noRoom && r.vids.some((v) => !v.need || L.vpn));
  const nGB = fresh.reduce((a, r) => a + r.gb, 0);
  let h = `<div class="qhead"><div><b>Tải hôm nay</b> <span class="muted">theo Lịch đăng, bỏ video đã có trên máy. Xem và bỏ video sai trước khi duyệt.</span></div>
    <div class="small">${L.left !== Infinity ? `còn trống khoảng ${fmtGB(Math.max(0, L.left))} sau các video này` : ""}</div></div>`;
  if (!settings().srcFolder) h += `<p class="small warn">Chọn thư mục video nguồn trong Cài đặt để ChatOverlay biết tải vào đâu.</p>`;
  if (!L.rows.length) h += `<p class="small muted">Không có video nào cần tải: các mục sắp tới đã có trên máy, hoặc bạn đã bỏ.</p>`;
  for (const r of L.rows) {
    h += `<div class="ad-item${r.noRoom ? " noroom" : ""}"><div class="ad-h"><span class="tchip t-${r.t === "non" ? "non" : "talk"}">${esc(r.name)}</span> <b>Đăng ${weekday(r.postOn)} ${dm(r.postOn)}</b> <span class="small muted">${esc(shortT(gTitle(r.g) || (r.vids[0] && r.vids[0].label) || "", 70))}</span>
      ${r.noRoom ? `<span class="chip warn">không đủ chỗ (~${r.gb.toFixed(1)} GB)</span>` : `<span class="small muted">~${r.gb.toFixed(1)} GB</span>`}
      ${r.vids.some((v) => ["failed", "retry"].includes((S[v.id] || {}).state)) ? `<a class="small" data-act="autoRetry" data-k="${esc(r.key)}" title="ChatOverlay thử tải lại video lỗi của mục này">Thử lại</a>` : ""}
      <a class="small" data-act="autoSkip" data-k="${esc(r.key)}" title="Bỏ mục này khỏi danh sách tự tải (đang tải thì dừng); mục tiếp theo được đưa lên">Bỏ</a></div>`;
    for (const v of r.vids) {
      const s = S[v.id] || {}, state = queued.has(v.id) ? s.state || "queued" : "";
      h += `<div class="ad-v"><span class="ad-d">${v.date ? dm(v.date) + (v.approx ? "?" : "") + " " + weekday(v.date) : "chưa rõ ngày"}</span><span class="ad-c">${v.ch}</span><span class="ad-l">${v.min ? fmtDur(v.min * 60) : ""} · ~${v.gb} GB</span>
        <a class="ad-t" data-act="open" data-id="${v.id}" title="${esc(v.label)}">${esc(v.label)}</a>
        ${v.approx ? `<span class="chip ghost" title="Ngày đoán theo thứ tự trong danh sách, chưa lấy được giờ phát thật">ngày ước tính</span>` : `<span class="chip ok" title="Ngày giờ phát thật, giờ Việt Nam">ngày thật</span>`}
        ${v.need ? `<span class="chip ${L.vpn ? "warn" : "bad"}" title="${L.vpn ? "VPN đang bật: tải được" : "Cần bật VPN; không thì để người tải hộ trên web"}">${L.vpn ? "Cần VPN, VPN đang bật" : "Cần VPN, chưa bật"}</span>` : ""}
        ${state ? `<span class="chip ${state === "done" ? "ok" : state === "failed" || state === "retry" ? "bad" : "info"}" title="${esc(s.err || "")}">${AUTO_ST[state] || state}${state === "running" && s.pct != null ? ` ${Math.round(s.pct)}%` : ""}</span>` : ""}</div>`;
    }
    h += `</div>`;
  }
  const skipped = (settings().autoSkip || []).length;
  h += `<div class="row" style="margin-top:8px">${fresh.length ? `<button class="primary" data-act="autoGo">Duyệt và tải ${fresh.length} mục (~${nGB.toFixed(1)} GB)</button>` : ""}${st.enabled && (st.items || []).length ? `<button data-act="autoStop" title="ChatOverlay dừng video đang tải, phần đã tải giữ lại để lần sau tải tiếp">Dừng tải</button>` : ""}
    ${skipped ? `<a class="small" data-act="autoUnskip">Hiện lại ${skipped} mục đã bỏ</a>` : ""}</div>`;
  if (st.enabled && (st.items || []).length && !st.coOpen) h += `<p class="small warn">Mở ChatOverlay (bản 1.3.3 trở lên) để bắt đầu tải. ChatOverlay tải khi cửa sổ đang mở và không bận việc khác.</p>`;
  if (L.rows.some((r) => r.vids.some((v) => v.need)) && !L.vpn) h += `<p class="small muted">Video cần VPN chỉ được tải khi app thấy VPN đang bật (bấm Kiểm tra VPN ở thanh trên). Không thì để người tải hộ trên web.</p>`;
  setHtml(el, h);
  // báo mỗi ngày một lần khi có danh sách mới chưa duyệt
  const today = vnDate(Math.floor(Date.now() / 1000));
  if (fresh.length && localStorage.getItem("ppt-autonotify") !== today) {
    localStorage.setItem("ppt-autonotify", today);
    toast(`Danh sách tải hôm nay đã sẵn sàng: ${fresh.length} mục. Xem ở đầu trang rồi bấm Duyệt.`, 8000);
    api("/api/attention", {}).catch(() => {});
  }
}
async function autoGo() {
  const L = autoList(), st = AUTO.st || {}, S = st.status || {};
  // giữ các video đã duyệt mà chưa xong, thêm video mới duyệt (video cần VPN chỉ khi VPN đang bật)
  const keep = (st.items || []).filter((i) => (S[i.id] || {}).state !== "done");
  const add = [];
  for (const r of L.rows) if (!r.noRoom) for (const v of r.vids) if ((!v.need || L.vpn) && !keep.some((k) => k.id === v.id) && !add.some((a) => a.id === v.id)) add.push({ id: v.id, title: v.label });
  try { AUTO.st = await api("/api/auto/queue", { enabled: true, items: [...keep.map((i) => ({ id: i.id, title: i.title })), ...add] }); }
  catch (e) { toast(e.message, 6000); return; }
  renderAuto();
  toast(`Đã duyệt ${add.length} video. ChatOverlay tải lần lượt khi cửa sổ đang mở.`, 6000);
}
async function autoPoll() {
  clearTimeout(AUTO.timer);
  if (!autoOn()) return;
  try {
    const st = await api("/api/auto/status", {});
    const sig = JSON.stringify(st);
    if (sig !== AUTO.sig) {
      AUTO.sig = sig; AUTO.st = st;
      // video vừa tải xong: quét thư mục để app nhận tệp mới
      const doneN = Object.values(st.status || {}).filter((x) => x && x.state === "done").length;
      if (String(doneN) !== AUTO.done) { if (AUTO.done !== "") scan(true); AUTO.done = String(doneN); }
      renderAuto();
    }
  } catch {}
  AUTO.timer = setTimeout(autoPoll, (AUTO.st && AUTO.st.enabled && (AUTO.st.items || []).length) ? 5000 : 60000);
}

// ---------- kiểm tra VPN ----------
function renderVpn() {
  const el = $("#vpn");
  if (!el) return;
  const id = M.cfg.vpnRefId;
  const a = (ST.access || {})[id];
  let txt = "VPN: chưa kiểm tra";
  let cls = "";
  if (a) {
    if (a.s === "ok") { txt = `VPN: tải được · ${ago(a.at)}`; cls = "ok"; }
    else if (a.s === "region" || a.s === "unavailable") { txt = `VPN: đang bị chặn · ${ago(a.at)}`; cls = "bad"; }
    else { txt = `VPN: ${(ACCESS[a.s] || ACCESS.error)[1].toLowerCase()} · ${ago(a.at)}`; cls = "warn"; }
  }
  el.innerHTML = `<span class="vpn-st ${cls}" title="${esc(a ? a.msg || "" : "Bấm Kiểm tra VPN để thử đọc video mốc bị chặn theo vùng")}">${txt}</span>${ST.ytdlpFound ? `<button class="small" data-act="checkVpn" ${JOB.state === "running" ? "disabled" : ""} title="Chỉ đọc thông tin video mốc, không tải">Kiểm tra VPN</button>` : ""}`;
}

// ---------- trạng thái lấy dữ liệu ----------
function renderJob() {
  const el = $("#job");
  const sb = $("#scanAll"); if (sb) sb.disabled = JOB.state === "running";
  if (JOB.state === "running") {
    const name = { playlist: "Đang đọc danh sách phát của bạn", channel: "Đang đọc video trên kênh của bạn", streams: "Đang đọc danh sách stream", details: "Đang lấy ngày stream", check: "Đang kiểm tra truy cập (chỉ đọc, không tải)", rescan: "Đang quét lại (chỉ đọc, không tải)" }[JOB.kind] || "Đang chạy";
    setHtml(el, `${name}… ${JOB.done}${JOB.total ? "/" + JOB.total : ""} <a data-act="cancel">Dừng</a>`);
    el.classList.remove("hidden");
  } else if (JOB.state === "error" || JOB.msg) {
    setHtml(el, `${esc(JOB.msg || "Có lỗi khi đọc dữ liệu.")} <a data-act="hideJob">Ẩn</a>`);
    el.classList.remove("hidden");
  } else el.classList.add("hidden");
}

// ---------- cài đặt ----------
function renderSettings() {
  const c = M.cfg;
  const th = localStorage.getItem("ppt-theme") || "auto";
  $("#settingsBody").innerHTML = `<div class="kv">
    <label>Giao diện</label><div class="row"><select id="s-theme">${[["auto", "Theo Windows (sáng hoặc tối)"], ["dark", "Luôn tối"], ["light", "Luôn sáng"]].map(([v, n]) => `<option value="${v}"${th === v ? " selected" : ""}>${n}</option>`).join("")}</select><span class="small muted">đổi ngay, không cần bấm Lưu</span></div>
    <label>Thư mục video nguồn</label><div class="row"><input id="s-src" value="${esc(c.srcFolder)}" placeholder="nơi để stream đã tải"><button data-act="pickInput" data-k="s-src">Chọn…</button></div>
    <label>Thư mục thành phẩm</label><div class="row"><input id="s-out" value="${esc(c.outFolder)}" placeholder="nơi để clip đã dựng"><button data-act="pickInput" data-k="s-out">Chọn…</button></div>
    <label>Giới hạn dung lượng (GB)</label><input id="s-budget" type="number" min="1" value="${c.budgetGB}" style="width:110px">
    <label>Tự tải stream cũ</label><div><label class="small"><input type="checkbox" id="s-autodl"${settings().autoDl ? " checked" : ""}> Mỗi ngày gợi ý video cần tải theo Lịch đăng; bạn duyệt rồi ChatOverlay mới tải</label>
      <div class="row small" style="margin-top:4px">Tối đa <input id="s-autocount" type="number" min="1" max="10" value="${autoCfg().count}" style="width:60px"> video mỗi ngày, trong giới hạn dung lượng ở trên</div></div>
    <label>GB cho mỗi giờ video</label><div class="row"><input id="s-gbh" type="number" min="0" step="0.1" value="${c.gbPerHour}" style="width:110px"><span class="small muted">để ước tính chỗ cần cho stream sắp tải</span></div>
    <label>Video mốc</label><div class="row"><input id="s-anchor" value="${esc(watch(c.anchorId))}"><span class="small muted">hàng đợi bắt đầu từ video này, lùi về trước</span></div>
    <label>Video kiểm tra VPN</label><div class="row"><input id="s-vpn" value="${esc(watch(c.vpnRefId))}"><span class="small muted">một video bị chặn ngoài Việt Nam; tải được video này nghĩa là VPN đang chạy</span></div>
    <label>Danh sách phát của bạn</label><input id="s-pl" value="${esc(c.playlistUrl || SEED.playlistUrl)}">
    <label>Kênh của bạn</label><input id="s-ch" value="${esc(c.channelUrl)}">
    <label>Kênh nguồn</label><textarea id="s-srcs" rows="2">${esc(c.sources.join("\n"))}</textarea>
    <label>Link Google Drive cho người tải</label><div class="row"><input id="s-drive" value="${esc(c.driveUrl || "")}" placeholder="https://drive.google.com/drive/folders/…"><span class="small muted">hiện trên trang web cho người tải bấm mở để tải video lên</span></div>
    <label>Mẫu mô tả khi video chưa có mô tả</label><div><textarea id="s-yttpl" rows="4" placeholder="Timeline:&#10;{timeline}">${esc(c.ytTpl || "")}</textarea><span class="small muted">chỗ {timeline} được thay bằng timeline từ PewHauKy; để trống thì mô tả chỉ có timeline</span></div>
    <label>yt-dlp.exe</label><div class="row"><input id="s-ytdlp" value="${esc(c.ytdlp)}" placeholder="${esc(ST.ytdlpFound || "chưa tìm thấy")}"><button data-act="pickYtdlp">Chọn…</button></div>
  </div>
  <div class="row" style="margin-top:12px"><button class="primary" data-act="saveSettings">Lưu</button><button data-act="closeSettings">Đóng không lưu</button><span class="small muted">bấm ra ngoài hộp này là tự lưu rồi đóng</span></div>
  <h4>Phiên bản</h4>
  ${updSettings()}
  <h4>Kết nối YouTube (tuỳ chọn)</h4>
  ${ytSettings()}
  <h4>Lịch trên web (tuỳ chọn, miễn phí)</h4>
  ${webSettings()}
  <h4>Dữ liệu từ YouTube</h4>
  <div class="data">
    <div>Danh sách phát của bạn: ${ST.myClips ? `${ST.myClips.length} video, cập nhật ${ago(ST.myClipsUpdated)}` : `${SEED.playlist.length} video (dữ liệu có sẵn)`}<br>
      Video trên kênh của bạn: ${ST.myVideos ? `${ST.myVideos.length} video, ${ST.myVideosFromFile ? "từ file dữ liệu" : "cập nhật"} ${ago(ST.myVideosUpdated)}` : "chưa đọc"}<br>
      Stream nguồn: ${M.total} stream, cập nhật ${ago(ST.streamsUpdated)}</div><button class="primary" data-act="scanAll">Quét lại</button>
    <div>Stream chưa có ngày sau mốc: ${M.undated.length}</div><button data-act="refMore">Lấy ngày thêm 40</button>
    <div>File dữ liệu: ${ST.importInfo ? `đã nhập ${ago(ST.importInfo.at)} (${ST.importInfo.streams} stream, ${ST.importInfo.episodes} tập từ kênh khác)` : "chưa nhập"}</div><button data-act="import">Nhập file dữ liệu…</button>
    <div>Khôi phục toàn bộ dữ liệu từ một tệp data.json (sao lưu dữ liệu hiện có trước)</div><button data-act="restore">Khôi phục dữ liệu…</button>
    <div>Stream có ngày ước tính: ${approxIds().length}</div><button data-act="refExact" ${approxIds().length ? "" : "disabled"}>Lấy giờ chính xác cho ${approxIds().length} stream ${(ST.youtube || {}).connected ? "(qua YouTube đã nối)" : "(cần bật VPN)"}</button>
  </div>
  <p class="small muted">App đọc tiêu đề, ngày, thời lượng bằng yt-dlp (luôn kèm --skip-download) và không xoá tệp. Video chỉ được tải khi bạn bật Tự tải stream cũ và bấm Duyệt: ChatOverlay tải đúng những video đó vào thư mục video nguồn. Ngày tính theo giờ Việt Nam. Dữ liệu lưu ở ${esc(ST.dataDir || "")}.</p>`;
}

// Lưu hộp Cài đặt (nút Lưu, hoặc bấm ra ngoài hộp: 0.2.23). Trả về false nếu có ô sai, hộp vẫn mở.
async function saveSettingsForm(auto) {
  const c = settings();
  const anchor = parseId($("#s-anchor").value);
  if (!anchor) { toast("Link video mốc không hợp lệ, chưa lưu.", 4000); return false; }
  const p = {
    srcFolder: $("#s-src").value.trim(), outFolder: $("#s-out").value.trim(),
    budgetGB: Math.max(1, +$("#s-budget").value || 150), gbPerHour: Math.max(0, +$("#s-gbh").value || 0),
    anchorId: anchor, playlistUrl: $("#s-pl").value.trim(), ytdlp: $("#s-ytdlp").value.trim(),
    sources: $("#s-srcs").value.split(/\s+/).map((s) => s.trim()).filter(Boolean),
    channelUrl: $("#s-ch").value.trim(), ppgAdded: true,
  };
  const vpn = parseId($("#s-vpn").value);
  if (!vpn) { toast("Link video kiểm tra VPN không hợp lệ, chưa lưu.", 4000); return false; }
  p.vpnRefId = vpn;
  const drive = $("#s-drive").value.trim();
  if (drive && !/^https:\/\/(drive|docs)\.google\.com\/[^\s"'<>]*$/.test(drive)) { toast("Link Google Drive phải bắt đầu bằng https://drive.google.com/, chưa lưu.", 5000); return false; }
  p.driveUrl = drive;
  const tpl = $("#s-yttpl").value.replace(/\r\n/g, "\n");
  if (/[<>]/.test(tpl) || tpl.length > 4000) { toast("Mẫu mô tả không được có dấu < > và dài tối đa 4000 ký tự, chưa lưu.", 5000); return false; }
  p.ytTpl = tpl;
  // bấm ra ngoài mà không đổi gì: chỉ đóng
  if (auto && Object.keys(p).every((k) => JSON.stringify(p[k]) === JSON.stringify(k === "ppgAdded" ? true : c[k] ?? "")) ) { $("#settings").classList.add("hidden"); return true; }
  const anchorChanged = anchor !== c.anchorId;
  await saveSettings(p); ST = await api("/api/state");
  $("#settings").classList.add("hidden"); toast(auto ? "Đã tự lưu cài đặt." : "Đã lưu."); UI.limit = 60; delete SB.queue;
  await scan(true);
  if (anchorChanged && ST.ytdlpFound && !(ST.streams && ST.streams[anchor] && exactDate(ST.streams[anchor]))) startJob({ kind: "details", ids: [anchor] });
  if (driveChanged(p)) webPushSoon();
  return true;
}
const driveChanged = (p) => !!webOn();
// bấm ra ngoài hộp Cài đặt: tự lưu thay đổi rồi đóng
document.addEventListener("mousedown", (ev) => { if (ev.target && ev.target.id === "settings") saveSettingsForm(true); });

// ---------- Lịch trên web (Cloudflare, tuỳ chọn) ----------
// App đẩy Lịch đăng và mục Cần làm lên trang của bạn; thay đổi bạn làm trên trang (Xong, Bỏ qua,
// Đã hẹn giờ) được app lấy về và ghi như khi bấm trong app. Không gửi mã Google/YouTube lên trang.
// sent: bản lịch đã đẩy lần cuối (bỏ giờ tạo), để chỉ đẩy khi lịch thật sự đổi (gói miễn phí: 1.000 lượt ghi mỗi ngày)
const WEB = { busy: false, timer: 0, keys: new Set(), lastPull: 0, sent: "", sentAt: 0, fail: 0, dl: null, xa: null };
const webOn = () => !!(ST && ST.web && ST.web.configured);
function webLinks(g) {
  if (!g) return [];
  const out = g.streams.map((s) => ({ id: s.id, label: s.title || s.id, min: Math.round(durSec(s.dur) / 60) || 0 }));
  // alt: bản dự phòng (bản reup khi đã có bản gốc, hoặc link thứ hai trở đi của một tập)
  for (const e of g.md) for (const l of e.links) out.push({ id: l.id, label: `${[e.label, e.guest].filter(Boolean).join(" · ")}${l.label ? ` (${l.label})` : ""}`, min: l.min || mdMinutes(e) || 0, alt: out.length > 0 });
  if (!out.length && g.clips && g.clips[0]) out.push({ id: g.clips[0].id, label: g.clips[0].title || g.clips[0].id, min: 0 });
  return out.slice(0, 8);
}
const webIds = (g) => webLinks(g).map((l) => l.id);
// 0.3.3: thẻ Cần xem trên web. Clip Cần soát lại mà bạn nhờ người ở Việt Nam xem (mark có vn), hoặc clip bị chặn
// ở nước bạn. Buổi live gợi ý lấy từ mark (cands), không có thì lấy các buổi trong 2 ngày quanh ngày clip.
// cands rỗng: người xem chỉ mô tả clip.
const blockedHere = (id) => vpnOf(id) === "need" || ((ST.access || {})[id] || {}).s === "region";
function xemOf(r) {
  if (!r || (ST.marks || {})["clipx:" + r.id]) return false;
  if (r.vn === false) return false;
  return !!r.vn || blockedHere(r.id) || (Array.isArray(r.cands) && r.cands.some(blockedHere));
}
function xemList() {
  const cById = new Map((M.clips || []).map((c) => [c.id, c]));
  const out = [];
  for (const [k, v] of Object.entries(ST.marks || {})) {
    if (!k.startsWith("review:") || !v) continue;
    const r = { id: k.slice(7), ...v };
    if (!xemOf(r)) continue;
    const c = cById.get(r.id) || { id: r.id, title: r.title || "", date: r.date || null };
    const date = c.date || r.date || "";
    const ids = Array.isArray(r.cands) ? r.cands : date ? liveNear(date, 2).map((x) => x.id).slice(0, 8) : [];
    const cands = ids.map((id) => { const st = (ST.streams || {})[id] || {}; const d = dateOf(st); return { id, label: `${d ? fmtDate(d) + " " : ""}${st.t || ""}`.trim() || id, min: st.d ? Math.round(durSec(st.d) / 60) : 0 }; });
    out.push({ id: r.id, title: c.title || "", date, min: c.dur ? Math.round(durSec(c.dur) / 60) : 0, hint: r.hint || "", blocked: blockedHere(r.id) ? "clip" : cands.some((x) => blockedHere(x.id)) ? "lives" : "", cands, stage: r.stage || 9 });
  }
  return out.sort((a, b) => a.stage - b.stage || String(a.date).localeCompare(String(b.date))).slice(0, 60).map(({ stage, ...x }) => x);
}
// Câu trả lời của người xem trên web (kéo về cùng lúc với thay đổi từ web). Bạn bấm Nhận thì app mới ghim clip
// hoặc ghi "Không có buổi gốc"; app không tự làm theo câu trả lời.
const XA_TXT = { live: "clip của buổi", none: "không buổi nào trong các buổi gợi ý", unsure: "chưa chắc", note: "mô tả" };
const groupOfLive = (id) => [...(M.list || []), ...(M.afterList || [])].find((g) => (g.streams || []).some((s) => s.id === id));
function xaHtml(r) {
  const a = (WEB.xa || {})[r.id];
  if (!a || !xemOf(r)) return "";
  const who = a.by === "owner" ? "Chủ kênh (trên web)" : "Người ở Việt Nam";
  const lives = (a.pick || []).map((id) => { const g = groupOfLive(id), st = (ST.streams || {})[id] || {}, d = g ? g.date : dateOf(st); return `<a data-act="open" data-id="${esc(id)}" title="${esc(st.t || id)}">${d ? fmtDate(d) : esc(id)}</a>`; }).join(", ");
  const take = a.s === "live" && (a.pick || []).length ? `<a data-act="xaTake" data-id="${esc(r.id)}" title="Ghim clip vào buổi đã chọn">Nhận: ghim vào buổi ${(a.pick || []).length > 1 ? "đã chọn" : "này"}</a>` : a.s === "none" ? `<a data-act="xaTake" data-id="${esc(r.id)}" title="Ghi nhãn Không có buổi gốc">Nhận: Không có buổi gốc</a>` : "";
  return `<div class="xa-ans"><b>${who} trả lời</b> (${ago(a.at)}): ${esc(XA_TXT[a.s] || a.s)}${lives ? " " + lives : ""}${a.note ? `. Ghi chú: “${esc(a.note)}”` : ""}${take ? " · " + take : ""}</div>`;
}
function webSnapshot() {
  const C = M.cal;
  if (!C) return null;
  const keys = new Set();
  const days = C.days.map((x) => {
    const entries = [];
    let kind = "empty", planKey = "";
    if (x.live) {
      kind = "plan";
      entries.push({ t: "talk", name: "Live mới", title: gTitle(x.live), date: x.live.date, st: "Gợi ý", ids: webIds(x.live) });
      for (const e of x.bumped || []) entries.push({ t: e.type, name: CAL_NAME[e.type], title: e.title, date: e.date, st: x.moveTo ? `dời sang ${dm(x.moveTo)}` : "chưa có ngày để dời", ids: e.clip ? [e.clip.id] : webIds(e.g || (e.it && e.it.g)) });
    } else if (x.items.length) {
      kind = "taken";
      for (const e of x.items) entries.push({ t: e.type, name: CAL_NAME[e.type], title: e.title, date: e.date, st: x.past || (e.clip && !e.sched) ? "Đã đăng" : "Đã hẹn", ids: e.clip ? [e.clip.id] : webIds(e.g || (e.it && e.it.g)) });
    } else if (x.moveIn) {
      kind = "plan";
      for (const e of x.moveIn) entries.push({ t: e.type, name: CAL_NAME[e.type], title: e.title, date: e.date, st: "dời tới đây", ids: e.clip ? [e.clip.id] : webIds(e.g || (e.it && e.it.g)) });
    } else if (x.plan) {
      kind = "plan";
      const p = x.plan;
      if (p.g) { entries.push({ t: "talk", name: "Talkshow", title: gTitle(p.g), date: p.g.date, st: "Gợi ý", ids: webIds(p.g) }); planKey = p.g.date; }
      else { entries.push({ t: p.type, name: CAL_NAME[p.type], title: p.it.title, date: p.it.date, st: "Gợi ý", ids: webIds(p.it.g) }); if (p.it.state === "todo") planKey = p.it.key; }
    }
    if (planKey) keys.add(planKey);
    return { d: x.date, slot: !!x.slot, kind, entries, planKey, empty: x.slot ? "Hết mục Non-Talkshow" : "Hết talkshow trong hàng đợi" };
  });
  const need = (M.need || []).slice(0, 120).map((x) => {
    if (x.kind === "non") { const it = x.it; keys.add(it.key); return { t: "non", key: it.key, title: it.title || gTitle(it.g), date: it.date, approx: !!it.approx, links: webLinks(it.g) }; }
    const g = x.g; keys.add(g.date);
    return { t: "talk", key: g.date, title: gTitle(g), date: g.date, approx: !!g.approx, links: webLinks(g) };
  });
  // Cần tải: video chưa làm, xếp theo ngày đăng dự kiến (lịch hiện tại, rồi tiếp tục thứ 3, thứ 5 cho
  // Non-Talkshow, ngày khác cho talkshow), để người tải ở Việt Nam biết tải gì trước.
  const dl = [];
  const gbh = M.cfg.gbPerHour || 2;
  const dlRow = (g, t, name, key, postOn) => {
    let links = dlLinks(g);
    // chỉ còn link dự phòng được đánh dấu: với người tải, đó là bản chính
    if (!links.some((l) => !l.alt)) links = links.map((l, i) => ({ ...l, alt: i > 0 }));
    const main = links.filter((l) => !l.alt);
    return { key, t, name, title: gTitle(g) || (links[0] && links[0].label) || "", date: g.date || "", postOn, links, gb: Math.round(main.reduce((a, l) => a + (l.min / 60) * gbh, 0) * 10) / 10 };
  };
  for (const r of dlPlan()) dl.push(dlRow(r.g, r.t, r.name, r.key, r.postOn));
  WEB.keys = keys;
  // 0.2.30: bỏ ba ô Thumbnail, Tiêu đề, Timeline. Trang web cũ (trước bản 8) vẫn vẽ ba ô,
  // nên vẫn gửi dấu đã lưu cho trang cũ để trang không hiện "Chưa" ở mọi video cho tới khi bạn tải mã mới lên.
  const prog = {}, all = ((ST.web || {}).remoteVersion || 0) < 8 ? ST.prog || {} : {};
  const addP = (k) => { if (k && all[k]) prog[k] = all[k]; };
  for (const x of need) addP(x.key);
  for (const x of dl) addP(x.key);
  // trang web bản cũ (trước bản 7) lưu nguyên lịch công khai, nên chỉ gửi link Drive khi trang đã lên bản 7
  const rv = (ST.web || {}).remoteVersion || 0;
  // trang bản 9 trở lên giữ danh sách Cần xem riêng (chỉ người tải và chủ kênh đọc); trang cũ thì không gửi
  const xem = rv >= 9 ? { xem: xemList() } : {};
  return { v: 1, ...xem, dl, drive: rv >= 7 ? M.cfg.driveUrl || "" : "", at: Math.floor(Date.now() / 1000), app: ST.appVersion || "", yt: ytOn(), lastTaken: C.lastTaken, counts: { non: M.needNon || 0, talk: M.needTalk || 0 }, days, need, prog };
}
// 0.2.33: thẻ Cần tải trên web chỉ có video đang hiện "Cần VPN" trong app, xét từng video (kể cả link thứ hai
// của một tập). Mục có ít nhất một video như vậy thì lên web, và chỉ các video đó được liệt kê.
const dlLinks = (g) => webLinks(g).filter((l) => vpnOf(l.id) === "need");
function dlNeedsHelper(g) {
  return dlLinks(g).length > 0;
}
// Các mục lên thẻ Cần tải: trước hết theo ngày đăng dự kiến, rồi các mục còn lại trong Cần làm có video "Cần VPN".
function dlPlan() {
  const out = [], seen = new Set();
  for (const r of planRows(300)) { if (out.length >= 120) break; if (!seen.has(r.key) && dlNeedsHelper(r.g)) { seen.add(r.key); out.push(r); } }
  for (const x of M.need || []) {
    if (out.length >= 120) break;
    const g = x.kind === "non" ? x.it.g : x.g, key = x.kind === "non" ? x.it.key : x.g.date;
    if (seen.has(key) || !dlNeedsHelper(g)) continue;
    seen.add(key);
    out.push({ g, t: x.kind === "non" ? "non" : "talk", name: x.kind === "non" ? "Non-Talkshow" : "Talkshow", key, postOn: (M.postOn && M.postOn.get(key)) || "" });
  }
  return out;
}
// Video của các mục sắp tải mà chưa rõ có cần VPN không (bản chính).
function vpnUnknownIds() {
  const ids = [];
  for (const r of planRows(80)) for (const l of webLinks(r.g)) if (!l.alt && !vpnOf(l.id) && !ids.includes(l.id)) ids.push(l.id);
  return ids;
}
async function vpnSave(map) {
  ST.vpn = { ...(ST.vpn || {}) };
  for (const [k, v] of Object.entries(map)) { if (v) ST.vpn[k] = v; else delete ST.vpn[k]; }
  await api("/api/save", { vpn: map });
  webPushSoon();
}
// Kiểm tra khi đã TẮT VPN: đọc thông tin (không tải) video mốc kiểm tra VPN và các video chưa rõ. Video mốc bị chặn
// nghĩa là VPN đang tắt, nên video nào đọc được là không cần VPN, video bị chặn vùng là cần VPN.
function vpnCheck() {
  const ref = settings().vpnRefId;
  const ids = vpnUnknownIds().slice(0, 60);
  if (!ids.length) { toast("Các video sắp tải đều đã rõ có cần VPN hay không."); return; }
  if (!ST.ytdlpFound) { toast("Cần yt-dlp để kiểm tra (xem Cài đặt)."); return; }
  const t0 = Math.floor(Date.now() / 1000) - 5;
  startJob({ kind: "check", ids: [ref, ...ids] }, async () => {
    const A = ST.access || {};
    const r = A[ref];
    if (!r || r.at < t0 || r.s === "net" || r.s === "bot") { toast("Không đọc được video mốc kiểm tra VPN, chưa ghi gì. Thử lại sau.", 6000); return; }
    if (r.s === "ok") { toast("VPN đang bật nên không phân biệt được. Tắt VPN rồi bấm lại.", 6000); return; }
    const map = {};
    let need = 0, free = 0;
    for (const id of ids) {
      const a = A[id];
      if (!a || a.at < t0) continue;
      if (a.s === "ok") { map[id] = "free"; free++; }
      else if (a.s === "region" || (a.s === "unavailable" && isGeo(id))) { map[id] = "need"; need++; }
      // "Video unavailable" mà chưa từng bị báo chặn vùng: chưa chắc, ghi "có thể cần", bật VPN thử lại mới chắc
      else if (a.s === "unavailable") map[id] = "maybe";
    }
    await vpnSave(map);
    render();
    const left = ids.length - need - free;
    toast(`Đã kiểm tra: ${need} video cần VPN (lên web), ${free} video không cần.${left ? ` ${left} video lỗi khác, không lên web: xem ở đầu mục Cần làm.` : ""}`, 8000);
    if (left) { UI.vpnErrs = true; renderNeed(); }
  });
}
// Video sắp tải đã kiểm tra mà lỗi (không phải "tải được"), chưa rõ có cần VPN không.
function vpnErrList() {
  const A = ST.access || {}, out = [], seen = new Set();
  for (const r of planRows(80)) for (const l of webLinks(r.g)) {
    if (l.alt || seen.has(l.id) || vpnOf(l.id)) continue;
    const a = A[l.id];
    if (a && a.s !== "ok") { seen.add(l.id); out.push({ id: l.id, label: l.label || r.g && gTitle(r.g) || l.id, a }); }
  }
  return out;
}
function vpnErrHtml() {
  const L = vpnErrList();
  if (!L.length) return "";
  const maybe = L.filter((x) => (ST.vpn || {})[x.id] === "maybe").length;
  return `<div class="ytbox vpnerrs"><div class="small"><b>${L.length} video lỗi khi kiểm tra</b> (chưa lên web). Lý do lấy từ lần kiểm tra gần nhất.</div>
    ${L.map((x) => `<div class="st"><a class="t" data-act="open" data-id="${x.id}" title="Mở trên YouTube">${esc(x.label)}</a>
      <span class="note small warn" title="${esc(x.a.msg || "")}">${esc(accessWhy(x.a))} · ${ago(x.a.at)}</span>
      <span class="btns">${vpnChip(x.id)}<button class="small" data-act="open" data-id="${x.id}">Mở</button><button class="small" data-act="copy" data-id="${x.id}">Chép link</button></span></div>`).join("")}
    ${maybe ? `<div class="row" style="margin-top:6px"><button class="primary small" data-act="vpnConfirm" title="Chỉ đọc thông tin, không tải">Bật VPN rồi bấm: thử lại ${maybe} video YouTube báo không xem được</button><span class="small muted">đọc được khi bật VPN nghĩa là chắc chắn cần VPN, app tự đánh dấu và đưa lên web</span></div>` : ""}
  </div>`;
}
// Bật VPN rồi thử lại các video "có thể cần VPN": video kiểm tra VPN đọc được (VPN đang bật) và video đó cũng đọc
// được thì chắc chắn video cần VPN. Vẫn không đọc được thì giữ nguyên (có thể đã bị ẩn hay xoá).
function vpnConfirm() {
  const ref = settings().vpnRefId;
  const ids = vpnErrList().filter((x) => (ST.vpn || {})[x.id] === "maybe").map((x) => x.id);
  if (!ids.length) { toast("Không còn video nào cần thử lại."); return; }
  if (!ST.ytdlpFound) { toast("Cần yt-dlp để kiểm tra (xem Cài đặt)."); return; }
  const t0 = Math.floor(Date.now() / 1000) - 5;
  startJob({ kind: "check", ids: [ref, ...ids] }, async () => {
    const A = ST.access || {};
    const r = A[ref];
    if (!r || r.at < t0 || r.s !== "ok") { toast("VPN chưa bật (video kiểm tra VPN vẫn không đọc được), chưa ghi gì. Bật VPN rồi bấm lại.", 7000); return; }
    const map = {};
    let yes = 0;
    for (const id of ids) { const a = A[id]; if (a && a.at >= t0 && a.s === "ok") { map[id] = "need"; yes++; } }
    if (yes) await vpnSave(map);
    render();
    const no = ids.length - yes;
    toast(`${yes} video đọc được khi bật VPN: đã đánh dấu cần VPN và đưa lên web.${no ? ` ${no} video vẫn không xem được, có thể đã bị ẩn hay xoá.` : ""}`, 8000);
  });
}

// Ngày đăng dự kiến của các video chưa làm: các ngày gợi ý trên Lịch đăng, rồi kéo dài tiếp theo cùng quy tắc
// (thứ 3, thứ 5 Non-Talkshow, ngày khác talkshow). Dùng cho thẻ Cần tải trên web và màu đếm ngược trong app.
function planRows(max) {
  const C = M.cal, out = [];
  if (!C) return out;
  for (const x of C.days) {
    if (x.past) continue;
    if (x.live) out.push({ g: x.live, t: "talk", name: "Live mới", key: x.live.date, postOn: x.date });
    else if (x.plan && x.plan.g) out.push({ g: x.plan.g, t: "talk", name: "Talkshow", key: x.plan.g.date, postOn: x.date });
    else if (x.plan && x.plan.it && x.plan.it.state === "todo") out.push({ g: x.plan.it.g, t: "non", name: "Non-Talkshow", key: x.plan.it.key, postOn: x.date });
  }
  if (C.rest && C.days.length) {
    const R = C.rest;
    let d = addDays(C.days[C.days.length - 1].date, 1), i = 0, j = 0;
    for (let n = 0; out.length < max && n < 400 && (i < R.specQ.length || j < R.talkQ.length); n++, d = addDays(d, 1)) {
      if (isSlotDay(d)) { const it = R.specQ[i++]; if (it) out.push({ g: it.g, t: "non", name: "Non-Talkshow", key: it.key, postOn: d }); }
      else { const g = R.talkQ[j++]; if (g) out.push({ g, t: "talk", name: "Talkshow", key: g.date, postOn: d }); }
    }
  }
  return out.slice(0, max);
}
// Đếm ngược tới ngày đăng: còn 2 ngày trở xuống đỏ, còn 5 ngày trở xuống vàng
const daysLeft = (d) => Math.round((Date.parse(d + "T00:00:00Z") - Date.parse(vnDate(Math.floor(Date.now() / 1000)) + "T00:00:00Z")) / 86400000);
const dueCls = (n) => (n <= 2 ? "due-red" : n <= 5 ? "due-yellow" : "");
const leftTxt = (n) => (n <= 0 ? "hôm nay" : n === 1 ? "ngày mai" : `còn ${n} ngày`);
function dueChip(key) {
  const d = M.postOn && M.postOn.get(key);
  if (!d) return "";
  const n = daysLeft(d);
  return `<span class="chip due ${dueCls(n)}" title="Ngày đăng dự kiến theo Lịch đăng">Đăng ${weekday(d)} ${dm(d)} · ${leftTxt(n)}</span>`;
}
const OK_DATE = /^\d{4}-\d{2}-\d{2}$/;
// Lấy thay đổi làm từ xa về, ghi vào app, rồi đẩy lịch mới lên trang.
async function webSync(pull = true, force = false) {
  if (!webOn()) return;
  // đang đồng bộ: ghi nhớ để đẩy lại ngay khi xong, không bỏ mất thay đổi vừa bấm
  if (WEB.busy) { WEB.again = true; return; }
  WEB.busy = true;
  try {
    let applied = 0;
    if (pull) {
      WEB.lastPull = Date.now();
      if (!WEB.keys.size) webSnapshot();
      const r = await api("/api/web/pull", {});
      // trang vừa được tải lên bản mới: biết ngay để gửi link Drive (bản 7 trở lên)
      if (r && r.version && ST.web && r.version !== ST.web.remoteVersion) ST.web = { ...ST.web, remoteVersion: r.version };
      const done = [];
      for (const o of r.ops || []) {
        done.push(o.id);
        if (!WEB.keys.has(o.key) || !["done", "skip", ""].includes(o.s) || (o.on && !OK_DATE.test(o.on))) continue;
        await saveMark(o.key, o.s, o.s === "done" && o.on ? { on: o.on, note: "Từ web" } : null);
        applied++;
      }
      if (done.length) await api("/api/web/ack", { ids: done });
      if (r.dl && typeof r.dl === "object" && JSON.stringify(r.dl) !== JSON.stringify(WEB.dl || {})) { WEB.dl = r.dl; if (!applied) renderBg(() => { renderNeed(); renderAfter(); }); }
      if (r.xa && typeof r.xa === "object" && JSON.stringify(r.xa) !== JSON.stringify(WEB.xa || {})) {
        const prev = WEB.xa; WEB.xa = r.xa;
        if (!applied) renderBg(() => renderNeed());
        if (prev) { const n = Object.keys(r.xa).filter((k) => JSON.stringify(r.xa[k]) !== JSON.stringify((prev || {})[k])).length; if (n) toast(`Có ${n} câu trả lời mới ở thẻ Cần xem trên web: xem trong danh sách Cần soát lại.`, 6000); }
      }
      if (applied) { renderBg(); toast(`Đã ghi ${applied} thay đổi bạn làm trên web.`, 5000); }
    }
    const snap = webSnapshot();
    if (snap) {
      const { at, ...rest } = snap;
      const sig = JSON.stringify(rest);
      // đẩy khi lịch đổi; ngoài ra 6 giờ một lần cho chắc (ví dụ khi trang vừa được tải lên lại)
      if (force || sig !== WEB.sent || Date.now() - WEB.sentAt > 6 * 3600 * 1000) {
        ST.web = await api("/api/web/push", { snap });
        WEB.sent = sig; WEB.sentAt = Date.now();
      }
    }
    WEB.fail = 0;
  } catch (e) {
    WEB.fail++;
    try { ST.web = (await api("/api/state")).web; } catch {}
  } finally {
    WEB.busy = false;
    if (WEB.again) { WEB.again = false; webPushSoon(); }
    if (!$("#settings").classList.contains("hidden")) renderSettings();
  }
}
function webPushSoon() {
  if (!webOn()) return;
  clearTimeout(WEB.timer);
  WEB.timer = setTimeout(() => webSync(false), 4000);
}
function webSettings() {
  const w = (ST && ST.web) || {};
  let html = `<div class="ytbox">`;
  if (!w.configured) {
    html += `<div>Lịch trên web: chưa nối</div>
      <div class="row" style="margin-top:6px"><button data-act="webFolder">Mở thư mục tải lên</button><span class="small muted">kéo thả thư mục cloudflare-pages lên Cloudflare Pages (mục 15 trong HUONG-DAN.txt)</span></div>
      <div class="kv" style="margin-top:6px"><label>Địa chỉ trang</label><input id="web-url" placeholder="https://pewpew-lich.pages.dev"></div>
      <div class="row" style="margin-top:6px"><button class="primary" data-act="webSet">Nối trang</button></div>`;
  } else {
    html += `<div>Lịch trên web: <b>${esc(w.url)}</b>${w.lastPush ? `, cập nhật lên web ${ago(w.lastPush)}` : ""}</div>
      ${w.lastErr ? `<div class="small bad-t">${esc(w.lastErr)}</div>` : ""}
      ${w.remoteVersion && w.remoteVersion < w.appWorkerVersion ? `<div class="small warn">Mã trên Cloudflare cũ hơn app: bấm Mở thư mục tải lên, rồi trên Cloudflare Pages bấm Create a new deployment và kéo thả thư mục đó lên lại.</div>` : ""}
      <div class="row" style="margin-top:6px"><button class="primary" data-act="webNow">Cập nhật lên web</button><button data-act="webCopy">Chép link xem</button><button data-act="webOwner">Chép link chủ kênh</button>${w.helperLink ? `<button data-act="webHelper">Chép link người tải</button>` : ""}<button data-act="webFolder">Mở thư mục tải lên</button><button data-act="webOff">Thôi nối</button></div>
      <p class="small muted">Link xem: ai có link đều xem được lịch và mục Cần làm, mở và chép được link video, nhưng không sửa được. Link chủ kênh có mã riêng của bạn: mở một lần trên điện thoại hoặc máy khác là đăng nhập, rồi bấm Xong, Bỏ qua hoặc Đã hẹn giờ ngay trên web. Đừng gửi link chủ kênh cho người khác. Link người tải dành cho người tải video ở Việt Nam: họ thấy thẻ Cần tải và chỉ đánh dấu được Đã tải, Đã làm xong.</p>`;
  }
  html += `<p class="small muted">App gửi lên trang: Lịch đăng và mục Cần làm (tiêu đề, ngày, link video). Không gửi mã Google, YouTube hay thư mục trên máy. Thay đổi làm trên web được ghi vào app khi app mở hoặc khi bấm Quét lại.</p></div>`;
  return html;
}


// ---------- cập nhật bản mới (0.2.23) ----------
// App xem trang Releases trên GitHub (repo chung Friendzoner49/PewHauKy từ 0.3.2, thẻ tracker-v…), mỗi ngày tối đa một lần khi mở app, hoặc khi bạn bấm
// Kiểm tra bản mới. Có bản mới thì hỏi bạn trước; đồng ý thì app tải gói, đối chiếu mã SHA-256 GitHub ghi cho gói đó,
// thay tệp của app (dữ liệu của bạn ở thư mục khác, không đụng tới) rồi tự mở lại. Có lỗi thì giữ nguyên bản cũ.
const UPD = { st: null, timer: 0 };
function updLine() {
  const u = UPD.st || {};
  const cur = ST.appVersion || "";
  if (u.state === "downloading") return `Đang tải bản ${esc(u.latest)}… ${u.total ? Math.round(((u.done || 0) / u.total) * 100) + "%" : fmtGB(u.done || 0)}`;
  if (u.state === "installing") return `Đang cài bản ${esc(u.latest)}…`;
  if (u.state === "restarting") return `Đã cài bản ${esc(u.latest)}, app đang mở lại…`;
  if (u.state === "error") return `<span class="bad-t">${esc(u.err || "Cập nhật lỗi")}</span>`;
  if (u.ready && u.ready === u.latest) return `Đang dùng ${esc(cur)}. Đã tải sẵn bản <b>${esc(u.ready)}</b>: app tự cài khi bạn đóng app, lần mở sau là bản mới.`;
  if (u.newer) return `Đang dùng ${esc(cur)}. Có bản mới <b>${esc(u.latest)}</b>.`;
  if (u.err) return `Đang dùng ${esc(cur)}. <span class="bad-t">${esc(u.err)}</span>`;
  if (u.checkedAt) return `Đang dùng ${esc(cur)}, là bản mới nhất (kiểm tra ${ago(u.checkedAt)}).`;
  return `Đang dùng ${esc(cur)}.`;
}
function updSettings() {
  const u = UPD.st || {};
  const busy = ["downloading", "installing", "restarting"].includes(u.state);
  return `<div class="ytbox" id="updBox"><div>${updLine()}</div>
    ${u.newer && u.notes ? `<details class="small"><summary>Có gì mới trong ${esc(u.latest)}</summary><pre class="updnotes">${esc(u.notes)}</pre></details>` : ""}
    <div class="row" style="margin-top:6px"><button data-act="updCheck" ${busy ? "disabled" : ""}>Kiểm tra bản mới</button>${u.newer ? `<button class="primary" data-act="updInstall" ${busy ? "disabled" : ""}>${u.ready === u.latest ? "Cài ngay và mở lại" : `Cập nhật lên ${esc(u.latest)}`}</button>` : ""}</div>
    <label class="small" style="display:block;margin-top:6px"><input type="checkbox" id="s-autoupd"${settings().autoUpdate === false ? "" : " checked"}> Tự tải bản mới và cài khi đóng app (không hỏi, không ngắt việc đang làm)</label>
    <p class="small muted">App tự kiểm tra mỗi ngày một lần khi mở. Cập nhật chỉ thay tệp của app, không đụng tới dữ liệu, lịch, kết nối YouTube hay trang web của bạn. Gói tải về được đối chiếu mã SHA-256 trước khi cài; cài lỗi thì tệp cũ được trả lại.</p></div>`;
}
function renderUpd() {
  const b = $("#updBtn");
  const u = UPD.st || {};
  if (b) {
    const busy = ["downloading", "installing", "restarting"].includes(u.state);
    const ready = u.ready && u.ready === u.latest;
    // đang tải sẵn ngầm thì không hiện nút trên đầu cho đỡ rối, chỉ hiện trong Cài đặt
    b.classList.toggle("hidden", !(u.newer || busy) || (UPD.bg && u.state === "downloading"));
    b.textContent = ready ? `Bản ${u.ready} cài khi đóng app` : busy ? (u.state === "downloading" && u.total ? `Đang tải ${Math.round(((u.done || 0) / u.total) * 100)}%` : "Đang cập nhật…") : `Có bản mới ${u.latest || ""}`;
    b.disabled = busy;
  }
  // chỉ vẽ lại ô Phiên bản, để không xoá những gì bạn đang gõ dở trong Cài đặt
  const box = $("#updBox");
  if (box && !$("#settings").classList.contains("hidden")) box.outerHTML = updSettings();
}
async function updCheck(force, quiet) {
  try { UPD.st = await api("/api/update/check", { force: !!force }); }
  catch (e) { UPD.st = { ...(UPD.st || {}), err: e.message }; if (!quiet) toast(e.message, 5000); }
  renderUpd();
  if (!quiet) updAuto();
  if (!quiet && UPD.st && !UPD.st.err) toast(UPD.st.newer ? `Có bản mới ${UPD.st.latest}.` : "Bạn đang dùng bản mới nhất.", 4000);
}
// Có bản mới mà bạn để bật tự cập nhật: tải sẵn ngầm, cài khi đóng app.
async function updAuto() {
  const u = UPD.st || {};
  if (settings().autoUpdate === false || !u.newer || u.err || (u.ready && u.ready === u.latest)) return;
  if (["downloading", "installing", "restarting"].includes(u.state)) return;
  try { UPD.st = await api("/api/update/prepare", {}); UPD.bg = true; } catch { return; }
  renderUpd(); updPoll();
}
async function updInstall() {
  const u = UPD.st || {};
  if (!u.newer) return;
  if (u.ready && u.ready === u.latest) {
    if (!confirm(`Cài bản ${u.latest} ngay và mở lại app?\n\nBản này đã tải sẵn và đã kiểm tra. Dữ liệu của bạn giữ nguyên.`)) return;
    try { UPD.st = await api("/api/update/install", {}); } catch (e) { toast(e.message, 6000); return; }
    UPD.bg = false; renderUpd(); updPoll(); return;
  }
  if (!confirm(`Cập nhật PewPew Tracker lên ${u.latest}?\n\nApp sẽ tải gói khoảng ${fmtGB(u.size || 0)} từ GitHub, kiểm tra mã SHA-256, thay tệp của app rồi tự mở lại. Dữ liệu của bạn giữ nguyên.`)) return;
  try { UPD.st = await api("/api/update/install", {}); } catch (e) { toast(e.message, 6000); return; }
  UPD.bg = false; renderUpd(); updPoll();
}
async function updPoll() {
  clearTimeout(UPD.timer);
  try { UPD.st = await api("/api/update/status"); } catch { /* app đang mở lại */ }
  renderUpd();
  const s = (UPD.st || {}).state;
  if (s === "downloading" || s === "installing" || s === "restarting") UPD.timer = setTimeout(updPoll, 1000);
  else if (s === "error") toast(UPD.st.err || "Cập nhật lỗi, bản cũ vẫn giữ nguyên.", 8000);
  else if (s === "ready" && UPD.bg) { UPD.bg = false; toast(`Đã tải sẵn bản ${UPD.st.ready}. App tự cài khi bạn đóng app.`, 6000); }
}

// ---------- kết nối YouTube ----------
const ytOn = () => !!(ST.youtube || {}).connected;
function ytLine() {
  const y = ST.youtube || {};
  if (y.syncing) return "đang đọc lịch trên YouTube…";
  if (y.connected) return `đã kết nối${y.channel ? ` kênh <b>${esc(y.channel)}</b>` : ""}${y.lastSync ? `, đọc ${ago(y.lastSync)} (${y.count || 0} video, ${y.scheduled || 0} video hẹn giờ)` : ""}`;
  if (y.configured) return "đã có Client ID, chưa kết nối";
  return "chưa kết nối";
}
function ytSettings() {
  const y = ST.youtube || {};
  const form = `<div class="kv"><label>Client ID</label><input id="yt-id" placeholder="….apps.googleusercontent.com">
    <label>Client secret</label><input id="yt-secret" placeholder="GOCSPX-…"></div>
    <div class="row" style="margin-top:6px"><button data-act="ytClient">Lưu Client ID</button>${ST.dialogs ? `<button data-act="ytClientFile">Chọn file client_secret….json</button>` : ""}</div>`;
  let html = `<div class="ytbox"><div>YouTube: ${ytLine()}</div>${y.lastErr ? `<div class="small bad-t">${esc(y.lastErr)}</div>` : ""}`;
  if (!y.configured || UI.ytEdit) html += form;
  if (y.configured && !y.connected) html += `<div class="row" style="margin-top:6px"><button class="primary" data-act="ytConnect">Kết nối YouTube</button>${UI.ytEdit ? "" : `<button data-act="ytEdit">Đổi Client ID</button>`}</div>`;
  if (y.connected) html += `<div class="row" style="margin-top:6px"><button class="primary" data-act="scanAll">Quét lại</button><button data-act="ytDisconnect">Ngắt kết nối</button></div>`;
  if (y.connected && !y.canWrite) html += `<div class="pub-note">Kết nối này chỉ có quyền đọc. Nối lại một lần để lấy phụ đề cho PewHauKy và thay tiêu đề, mô tả trên YouTube. Lịch đăng vẫn chạy bình thường khi chưa nối lại. <button class="primary small" data-act="ytConnect">Nối lại YouTube</button></div>`;
  if (y.connected && y.canWrite) html += `<div class="small muted" style="margin-top:6px">Lấy phụ đề và thay tiêu đề, mô tả: đã bật.${PUB.d.seen ? ` PewHauKy gọi lần cuối ${ago(PUB.d.seen)}.` : ""}</div>`;
  html += `<p class="small muted">App đọc video trên kênh của bạn, kể cả video hẹn giờ, để tự điền lịch đăng, và tải phụ đề khi PewHauKy hỏi. App chỉ thay tiêu đề và mô tả của một video khi bạn xem bản cũ, bản mới rồi bấm nút. App không đăng video, không xoá, không đổi chế độ riêng tư. Quyền của Google rộng hơn các việc này, vì Google không có quyền nhỏ hơn. Cách tạo Client ID: mục 13 trong HUONG-DAN.txt.</p></div>`;
  return html;
}
// Hết hạn quyền (7 ngày ở chế độ Testing): tự hiện bảng để bạn xác nhận lại, mỗi lần mở app
function ytExpCheck() {
  const y = (ST && ST.youtube) || {};
  $("#ytExp").classList.toggle("hidden", !(y.expired && !y.connected && !y.syncing && !UI.ytLater && !UI.ytConnecting));
}
// Quét lại: đọc lịch hẹn giờ trên YouTube, điền vào Lịch đăng
async function ytScan(quiet) {
  const pubs = () => new Map((ST.myVideos || []).filter((v) => v.pub).map((v) => [v.id, v.pub]));
  const before = pubs(), ap0 = approxIds().length;
  if (!quiet) toast("Đang quét lịch trên YouTube…", 30000);
  ST.youtube = { ...(ST.youtube || {}), syncing: true }; renderCal();
  try { await api("/api/yt/sync", {}); } catch (e) { /* lỗi hiện ở dòng YouTube */ }
  ST = await api("/api/state"); render(); if (!$("#settings").classList.contains("hidden")) renderSettings();
  const y = ST.youtube || {};
  const after = pubs();
  let added = 0, moved = 0;
  for (const [id, d] of after) { if (!before.has(id)) added++; else if (before.get(id) !== d) moved++; }
  // 0.2.32: lần đọc YouTube cũng lấy giờ phát thật cho stream đang có ngày ước tính
  const fixed = Math.max(0, ap0 - approxIds().length);
  if (y.lastErr) toast(y.lastErr, 6000);
  else if (!quiet || added || moved || fixed) toast(`Đã quét: ${y.scheduled || 0} video hẹn giờ${added ? `, ${added} video mới hẹn` : ""}${moved ? `, ${moved} video đổi ngày` : ""}${!added && !moved ? ", lịch không đổi" : ""}${fixed ? `. ${fixed} stream có ngày ước tính đã có ngày phát thật` : ""}.`, 6000);
  webSync();
}
// Nút "Quét lại" duy nhất: thư mục trên máy + một lần quét song song ở app (lịch YouTube, live mới,
// danh sách phát, kênh của bạn khi chưa nối YouTube, ngày của live mới, VPN). Chỉ đọc, không tải.
async function scanAll() {
  if (JOB.state === "running") return toast("Đang quét, chờ chút.", 3000);
  const c = settings();
  const pubs = () => new Map((ST.myVideos || []).filter((v) => v.pub).map((v) => [v.id, v.pub]));
  const before = pubs();
  scan(true);
  if (ytOn()) { ST.youtube = { ...ST.youtube, syncing: true }; }
  await startJob({ kind: "rescan", urls: c.sources, playlist: c.playlistUrl || SEED.playlistUrl, channel: c.channelUrl, vpnId: c.vpnRefId }, () => {
    const after = pubs();
    let added = 0, moved = 0;
    for (const [id, d] of after) { if (!before.has(id)) added++; else if (before.get(id) !== d) moved++; }
    if (added || moved) toast(`Lịch đăng: ${added ? `${added} video mới hẹn` : ""}${added && moved ? ", " : ""}${moved ? `${moved} video đổi ngày` : ""}.`, 6000);
    webSync();
  });
}
async function ytWait(maxSec, until) {
  for (let i = 0; i < maxSec / 2; i++) {
    await new Promise((r) => setTimeout(r, 2000));
    ST = await api("/api/state");
    const y = ST.youtube || {};
    if (until(y)) { renderBg(); return y; }
  }
  renderBg();
  return ST.youtube || {};
}

// ---------- Chờ lên YouTube (0.3.0): tiêu đề và timeline đã duyệt, PewHauKy gửi sang ----------
// PewHauKy chỉ gửi được đề xuất. App thay trên YouTube đúng bản bạn đang xem trong bảng này, khi bạn bấm nút.
const PUB = { d: { rev: -1, props: [], hist: [] }, known: null, open: null, pv: null, err: "", busy: false, done: null, readyAt: 0, all: false };
const pubWrite = () => !!(ST && (ST.youtube || {}).canWrite);
const HIST = { done: ["ok", "Đã thay"], undone: ["", "Đã hoàn tác"], failed: ["bad", "Không thay được"], unsure: ["warn", "Chưa rõ, cần xem lại"], sending: ["info", "Đang gửi…"] };
async function pubPoll() {
  try {
    const d = await api("/api/pub/list");
    if (d.rev !== PUB.d.rev || JSON.stringify(d.props) !== JSON.stringify(PUB.d.props)) {
      const fresh = PUB.known ? d.props.filter((p) => !PUB.known.has(p.ref)) : [];
      PUB.d = d; PUB.known = new Set(d.props.map((p) => p.ref));
      renderPub();
      // đang mở bản xem trước của mục vừa bị thay hoặc rút lại: báo, không để bấm nhầm bản cũ
      if (PUB.open && PUB.open.ref && !PUB.busy && !PUB.done && !PUB.known.has(PUB.open.ref)) {
        const p = d.props.find((x) => x.id === PUB.open.id);
        if (p) pubOpen({ ref: p.ref, id: p.id }); else { PUB.pv = null; PUB.err = "PewHauKy đã rút lại bản này."; renderPubDlg(); }
      }
      if (fresh.length && !PUB.open && $("#settings").classList.contains("hidden") && $("#ytExp").classList.contains("hidden")) {
        const p = fresh[fresh.length - 1];
        if (pubWrite()) pubOpen({ ref: p.ref, id: p.id }); else toast("PewHauKy vừa gửi một bản chờ lên YouTube.", 5000);
      }
    }
  } catch { /* app đang đóng */ }
}
function renderPub() {
  const el = $("#pub"), { props, hist } = PUB.d;
  if (!props.length && !hist.length) { el.innerHTML = ""; return; }
  let h = `<div class="qhead"><h2>Chờ lên YouTube${props.length ? ` (${props.length})` : ""}</h2><span class="muted small">Bản đã duyệt trong PewHauKy. Xem cũ và mới rồi bạn bấm thì mới thay.</span></div>`;
  if (!pubWrite()) h += `<div class="pub-note">${(ST.youtube || {}).connected ? "Kết nối YouTube hiện chỉ có quyền đọc. Nối lại một lần để thay được tiêu đề và mô tả." : "Tracker chưa nối YouTube."} <button class="primary small" data-act="${(ST.youtube || {}).configured ? "ytConnect" : "openSettings"}">${(ST.youtube || {}).configured ? "Nối lại YouTube" : "Mở Cài đặt"}</button></div>`;
  for (const p of [...props].reverse()) h += `<div class="pubrow"><div class="t"><div>${esc(p.title)}</div><div class="small muted">${p.tl.split("\n").length} mốc · gửi ${ago(p.at)} · <a data-act="open" data-id="${esc(p.id)}">mở video</a></div></div>
    <button class="primary" data-act="pubOpen" data-ref="${esc(p.ref)}" data-id="${esc(p.id)}">Xem và thay</button><button data-act="pubDrop" data-ref="${esc(p.ref)}" title="Không đưa bản này lên YouTube">Bỏ</button></div>`;
  if (!props.length) h += `<div class="small muted">Không có bản nào đang chờ.</div>`;
  if (hist.length) {
    const last = new Set();
    h += `<details class="pub-hist"${PUB.all ? " open" : ""}><summary>Đã gửi lên YouTube (${hist.length})</summary>`;
    for (const x of hist) {
      const [c, t] = HIST[x.s] || ["", x.s];
      // chỉ lần thay mới nhất của mỗi video mới có nút Hoàn tác
      const newest = !last.has(x.id);
      if (x.s === "done" || x.s === "unsure") last.add(x.id);
      h += `<div class="pubrow"><div class="t"><div>${x.undo ? "Hoàn tác về: " : ""}${esc(x.title)}</div><div class="small muted"><span class="chip ${c}">${t}</span> ${ago(x.at)} · trước đó: ${esc(x.oldTitle)} · <a data-act="open" data-id="${esc(x.id)}">mở video</a></div></div>
        ${x.s === "done" && !x.undo && newest ? `<button data-act="pubUndo" data-hid="${esc(x.hid)}" data-id="${esc(x.id)}">Hoàn tác…</button>` : ""}${x.s === "unsure" ? `<button data-act="pubCheck" data-hid="${esc(x.hid)}">Xem lại</button>` : ""}</div>`;
    }
    h += `</details>`;
  }
  setHtml(el, h);
}
// các dòng giống nhau giữa hai bản, để tô màu chỗ khác
function lineDiff(a, b) {
  const n = a.length, m = b.length, w = m + 1, t = new Uint16Array((n + 1) * w);
  for (let i = n - 1; i >= 0; i--) for (let j = m - 1; j >= 0; j--) t[i * w + j] = a[i] === b[j] ? t[(i + 1) * w + j + 1] + 1 : Math.max(t[(i + 1) * w + j], t[i * w + j + 1]);
  const A = new Set(), B = new Set();
  for (let i = 0, j = 0; i < n && j < m;) { if (a[i] === b[j]) { A.add(i++); B.add(j++); } else if (t[(i + 1) * w + j] >= t[i * w + j + 1]) i++; else j++; }
  return [A, B];
}
async function pubOpen(o) {
  PUB.open = o; PUB.pv = null; PUB.err = ""; PUB.done = null; PUB.busy = false;
  renderPubDlg();
  try {
    const v = await api("/api/pub/preview", o.hid ? { hid: o.hid } : { ref: o.ref });
    if (PUB.open !== o) return;
    PUB.pv = v;
    // cửa sổ có thể vừa tự hiện lên: chờ một chút mới nhận bấm, để không bấm nhầm
    PUB.readyAt = Date.now() + 900;
    setTimeout(() => { if (PUB.open === o) renderPubDlg(); }, 920);
  } catch (e) { if (PUB.open !== o) return; PUB.err = e.message; ST = await api("/api/state").catch(() => ST); renderPub(); }
  renderPubDlg();
}
function pubClose() { if (PUB.busy) return; PUB.open = null; PUB.pv = null; renderPubDlg(); }
const HOW = { replace: "Timeline cũ trong mô tả được thay bằng timeline mới, các chữ khác giữ nguyên.", insert: "Timeline được chèn dưới dòng Timeline có sẵn, các chữ khác giữ nguyên.", append: "Mô tả chưa có timeline nên app thêm vào cuối, các chữ khác giữ nguyên.", template: "Mô tả đang trống nên app dùng mẫu mô tả trong Cài đặt.", undo: "Trả lại tiêu đề và mô tả đã lưu trước lần thay đó." };
function renderPubDlg() {
  const dlg = $("#pubDlg"), box = $("#pubBody"), o = PUB.open, v = PUB.pv;
  dlg.classList.toggle("hidden", !o);
  if (!o) { box.innerHTML = ""; return; }
  let h = `<h2>${o.hid ? "Hoàn tác trên YouTube" : "Thay tiêu đề và mô tả trên YouTube"}</h2>`;
  if (PUB.done) {
    const ok = PUB.done.s === "done";
    h += `<p class="${ok ? "ok" : "warn"}">${ok ? (o.hid ? "Đã trả lại bản cũ trên YouTube." : "Đã lên YouTube. App đã đọc lại và thấy đúng bản mới.") : "Đã gửi, nhưng đọc lại chưa thấy bản mới. YouTube có khi cập nhật chậm, bấm Xem lại sau ít phút."}</p>
      <div class="row"><button class="primary" data-act="pubClose">Xong</button><button data-act="open" data-id="${esc(o.id)}">Mở video</button>${ok ? "" : `<button data-act="pubCheck" data-hid="${esc(PUB.done.hid)}">Xem lại</button>`}</div>`;
  } else if (PUB.err) {
    const re = !pubWrite() && (ST.youtube || {}).configured;
    h += `<p class="bad-t">${esc(PUB.err)}</p><div class="row">${re ? `<button class="primary" data-act="ytConnect">Nối lại YouTube</button>` : `<button class="primary" data-act="pubRetry">Xem lại từ đầu</button>`}<button data-act="pubClose">Đóng</button></div>`;
  } else if (!v) {
    h += `<p class="muted">Đang đọc bản hiện có trên YouTube…</p><div class="row"><button data-act="pubClose">Đóng</button></div>`;
  } else {
    const pr = { private: v.publishAt ? "Riêng tư, đã hẹn giờ đăng" : "Riêng tư", unlisted: "Không công khai", public: "Đang công khai: người xem thấy thay đổi ngay" }[v.privacy] || "";
    const a = v.old.desc.split("\n"), b = v.new.desc.split("\n"), [A, B] = lineDiff(a, b);
    const col = (l, keep, cls) => l.map((x, i) => `<div class="${keep.has(i) ? "" : cls}">${esc(x) || "&nbsp;"}</div>`).join("");
    const tdiff = v.old.title !== v.new.title;
    h += `<div class="row small"><span class="chip ${v.privacy === "public" ? "warn" : "info"}">${esc(pr)}</span><span class="muted">Kênh ${esc(v.channel)}</span><a data-act="open" data-id="${esc(v.id)}">mở video</a></div>`;
    for (const w of v.warn) h += `<div class="pub-note">${esc(w)}</div>`;
    h += `<div class="pub2"><div><h4>${o.hid ? "Đang có trên YouTube" : "Bản cũ trên YouTube"}</h4><div class="pt ${tdiff ? "del" : ""}">${esc(v.old.title)}</div><div class="pd">${v.old.desc ? col(a, A, "del") : `<span class="muted">Mô tả trống</span>`}</div></div>
      <div><h4>${o.hid ? "Bản trả lại" : "Bản mới"}</h4><div class="pt ${tdiff ? "add" : ""}">${esc(v.new.title)}</div><div class="pd">${v.new.desc ? col(b, B, "add") : `<span class="muted">Mô tả trống</span>`}</div></div></div>`;
    h += `<p class="small muted">${v.same ? "Trên YouTube đã đúng như vậy, bấm nút là ghi xong, không sửa gì." : HOW[v.how] || ""} Tiêu đề ${[...v.new.title].length}/100, mô tả ${[...v.new.desc].length}/5000 ký tự. Bản cũ được lưu lại để hoàn tác.</p>`;
    h += `<div class="row"><button class="primary" id="pubGo" data-act="pubApply" ${PUB.busy || Date.now() < PUB.readyAt ? "disabled" : ""}>${PUB.busy ? "Đang gửi lên YouTube…" : v.same ? "Ghi là xong" : o.hid ? "Hoàn tác trên YouTube" : "Thay trên YouTube"}</button><button data-act="pubClose" ${PUB.busy ? "disabled" : ""}>Để sau</button></div>`;
  }
  const sc = [...box.querySelectorAll(".pd")].map((e) => e.scrollTop);
  box.innerHTML = h;
  box.querySelectorAll(".pd").forEach((e, i) => { e.scrollTop = sc[i] || 0; });
}
async function pubApply() {
  const v = PUB.pv;
  if (!v || PUB.busy || Date.now() < PUB.readyAt) return;
  PUB.busy = true; renderPubDlg();
  try { PUB.done = await api("/api/pub/apply", { nonce: v.nonce }); PUB.done = { ...PUB.done }; }
  catch (e) { PUB.err = e.message; }
  PUB.busy = false; renderPubDlg();
  await pubPoll();
  ST = await api("/api/state").catch(() => ST); render();
}
document.addEventListener("click", async (ev) => {
  const el = ev.target.closest("[data-act]");
  if (!el || !el.dataset.act.startsWith("pub")) return;
  const a = el.dataset.act;
  if (a === "pubOpen") pubOpen({ ref: el.dataset.ref, id: el.dataset.id });
  else if (a === "pubUndo") pubOpen({ hid: el.dataset.hid, id: el.dataset.id });
  else if (a === "pubRetry") { const p = PUB.d.props.find((x) => x.id === PUB.open.id); pubOpen(PUB.open.hid || !p ? PUB.open : { ref: p.ref, id: p.id }); }
  else if (a === "pubClose") pubClose();
  else if (a === "pubApply") pubApply();
  else if (a === "pubDrop") { if (confirm("Bỏ bản này? Trên YouTube không đổi gì, bạn gửi lại từ PewHauKy được.")) { await api("/api/pub/drop", { ref: el.dataset.ref }); pubPoll(); } }
  else if (a === "pubCheck") {
    el.disabled = true;
    try {
      const r = await api("/api/pub/check", { hid: el.dataset.hid });
      toast({ done: "YouTube đã có bản mới.", failed: "YouTube vẫn là bản cũ, chưa thay. Bạn mở lại để thử lần nữa.", undone: "Đã hoàn tác." }[r.s] || "Bản trên YouTube khác cả bản cũ lẫn bản mới. Mở video để xem.", 6000);
      if (PUB.done) { if (r.s === "failed") { PUB.done = null; pubClose(); } else { PUB.done.s = r.s; renderPubDlg(); } }
    } catch (e) { toast(e.message, 6000); }
    pubPoll();
  }
});
document.addEventListener("toggle", (ev) => { if (ev.target.classList && ev.target.classList.contains("pub-hist")) PUB.all = ev.target.open; }, true);

// ---------- vẽ ----------
function render() {
  build();
  M.postOn = new Map(planRows(200).map((r) => [r.key, r.postOn]));
  M.clipKey = new Map();
  for (const g of [...M.list, ...M.afterList]) for (const c of g.clips) M.clipKey.set(c.id, g.date);
  for (const it of M.sp.items) for (const c of it.clips || []) if (!M.clipKey.has(c.id)) M.clipKey.set(c.id, it.key);
  renderUsage();
  renderNext();
  renderAuto();
  renderVpn();
  renderCal();
  renderNeed();
  renderSpecial();
  renderAfter();
  renderQueue();
  renderJob();
  renderPub();
  ytExpCheck();
  if (!$("#settings").classList.contains("hidden")) renderSettings();
  saveView();
}

async function copyText(t) {
  try { await navigator.clipboard.writeText(t); }
  catch { const a = document.createElement("textarea"); a.value = t; document.body.appendChild(a); a.select(); document.execCommand("copy"); a.remove(); }
}

const reviewOf = (id) => (ST.marks || {})["review:" + id] || null;
// 0.3.3: nhãn cho clip không đem đi ghép: "nolive" (clip của PewPew nhưng buổi live gốc không có trong dữ liệu), "notpew" (không phải live của PewPew)
const CLIPX = { nolive: "không có buổi live gốc", notpew: "không phải live của PewPew" };
const clipX = (id) => { const m = ((ST && ST.marks) || {})["clipx:" + id]; return m && CLIPX[m.s] ? m.s : null; };
const pinIds = (mk) => !mk ? [] : [...new Set([...(Array.isArray(mk.clips) ? mk.clips : []), ...(mk.clip ? [mk.clip] : [])])];
// 0.3.2: bấm không ăn ngay lần đầu: các vòng kiểm tra chạy ngầm vẽ lại cả trang, thay mất nút đúng lúc bạn đang bấm.
// Giờ chỉ thay khi nội dung đổi, và việc vẽ lại do chạy ngầm chờ bạn nhả chuột (cộng 0,7 giây) mới vẽ.
function setHtml(el, h) { if (el._h === h && el._hv === el.innerHTML) return; el.innerHTML = h; el._h = h; el._hv = el.innerHTML; }
let ptrDown = false, lastPtr = 0;
document.addEventListener("pointerdown", () => { ptrDown = true; lastPtr = Date.now(); }, { capture: true, passive: true });
document.addEventListener("pointerup", () => { ptrDown = false; lastPtr = Date.now(); }, { capture: true, passive: true });
document.addEventListener("pointercancel", () => { ptrDown = false; }, { capture: true, passive: true });
function bgReady() { return !ptrDown && Date.now() - lastPtr > 700 && !DRAG.keys; }
function renderBg(f = render) { if (!bgReady()) { setTimeout(() => renderBg(f), 300); return; } f(); }
async function saveMark(key, s, extra) {
  ST.marks = ST.marks || {};
  const val = s ? { s, ...(extra || {}) } : null;
  if (val) ST.marks[key] = val; else delete ST.marks[key];
  await api("/api/save", { marks: { [key]: val } });
  webPushSoon();
}

async function saveSettings(p) {
  ST.settings = Object.assign({}, ST.settings || {}, p);
  await api("/api/save", { settings: p });
}

async function scan(quiet) {
  const c = settings();
  const before = JSON.stringify(SCAN);
  for (const [k, f] of [["src", c.srcFolder], ["out", c.outFolder]]) {
    if (!f) { SCAN[k] = null; continue; }
    try { SCAN[k] = await api("/api/scan", { folder: f }); }
    catch (e) { SCAN[k] = null; if (!quiet) toast(e.message, 4000); }
  }
  if (!quiet || JSON.stringify(SCAN) !== before) renderBg();
}

async function pick(kind) {
  try { return (await api("/api/pick", { kind })).path; } catch (e) { toast(e.message, 4000); return ""; }
}

// Stream chỉ có ngày ước tính (hoặc chưa có ngày) từ file dữ liệu, chưa có giờ thật.
function approxIds() {
  return Object.entries(ST.streams || {}).filter(([, s]) => s.ik !== undefined && !exactDate(s) && (s.ik === "approx" || !s.idate)).map(([id]) => id);
}

// 0.3.2: thay toàn bộ dữ liệu bằng một tệp data.json (ví dụ bản dữ liệu chuẩn sau khi cài lại); app sao lưu tệp cũ trước
async function restoreData() {
  if (!confirm("Thay toàn bộ dữ liệu của app bằng tệp bạn chọn? App sao lưu dữ liệu hiện có thành một tệp riêng trước khi thay.")) return;
  let body = {};
  if (!ST.dialogs) { const p = prompt("Đường dẫn tới tệp data.json:"); if (!p) return; body = { path: p }; }
  try {
    const r = await api("/api/restore", body);
    if (r.cancelled) return;
    ST = await api("/api/state");
    UI.limit = 60; delete SB.queue;
    render();
    toast(`Đã khôi phục dữ liệu${r.backup ? `. Dữ liệu cũ được sao lưu ở ${r.backup}` : ""}.`, 7000);
  } catch (e) { toast(e.message, 6000); }
}

async function importData() {
  let body = {};
  if (!ST.dialogs) {
    const p = prompt("Đường dẫn tới file dữ liệu (.json):");
    if (!p) return;
    body = { path: p };
  }
  try {
    const r = await api("/api/import", body);
    if (r.cancelled) return;
    ST = await api("/api/state");
    UI.limit = 60; delete SB.queue;
    render();
    toast(`Đã nhập ${r.streams} stream, ${r.episodes} tập từ kênh khác${r.myVideos ? `, ${r.myVideos} video trên kênh của bạn` : ""}.`, 4000);
  } catch (e) { toast(e.message, 5000); }
}

// Lấy ngày: video mốc (nếu chưa có) + các stream chưa có ngày ngay sau mốc.
function detailIds(n = 40) {
  const ids = [];
  const a = (ST.streams || {})[M.anchorId];
  if (!a || !exactDate(a)) ids.push(M.anchorId);
  for (const id of M.undated) { if (ids.length >= n) break; if (!ids.includes(id)) ids.push(id); }
  return ids;
}

let afterJob = null;
async function startJob(body, then) {
  try {
    await api("/api/refresh", body);
    afterJob = then || null;
    JOB = { state: "running", kind: body.kind, done: 0, total: (body.ids || []).length };
    renderJob(); pollJob();
  } catch (e) { toast(e.message, 5000); }
}
async function pollJob() {
  clearTimeout(pollJob._t);
  JOB = await api("/api/job").catch(() => JOB);
  if (JOB.state === "running") {
    if (JOB.kind === "details" && Date.now() - (pollJob._last || 0) > 8000) { pollJob._last = Date.now(); ST = await api("/api/state"); renderBg(); } else renderJob();
    pollJob._t = setTimeout(pollJob, 1000);
  } else {
    ST = await api("/api/state");
    render();
    const f = afterJob; afterJob = null;
    if (f && JOB.state !== "error") f();
  }
}
function fetchDates() {
  build();
  const ids = detailIds();
  if (ids.length) startJob({ kind: "details", ids }); else toast("Không có stream nào cần lấy ngày.");
}

document.addEventListener("click", async (ev) => {
  const el = ev.target.closest("[data-act]");
  if (!el) return;
  const a = el.dataset.act;
  const c = settings();
  if (a === "open") { try { await api("/api/open", { url: watch(el.dataset.id) }); } catch (e) { toast(e.message); } }
  else if (a === "copy") { await copyText(watch(el.dataset.id)); toast("Đã chép link."); }
  else if (a === "copyDay") {
    const g = M.list.find((x) => x.date === el.dataset.d);
    const ids = [...g.streams.map((s) => s.id), ...g.md.flatMap((e) => e.links.map((l) => l.id))];
    await copyText(ids.map(watch).join("\n")); toast(`Đã chép ${ids.length} link.`);
  }
  else if (a === "mark") {
    await saveMark(el.dataset.d, el.dataset.s);
    render();
    if (el.dataset.s) toast(el.dataset.s === "done" ? `Đã gạch ngày ${fmtDate(el.dataset.d)}.` : `Đã bỏ qua ngày ${fmtDate(el.dataset.d)}: gắn nhãn live-no-talkshow, tính là xong.`);
  }
  else if (a === "setAnchorDate") {
    const g = M.list.find((x) => x.date === el.dataset.d);
    const id = g.streams.length ? g.streams[0].id : g.md[0].links[0].id;
    await saveSettings({ anchorId: id }); UI.limit = 60; delete SB.queue; render(); toast(`Mốc mới: ${fmtDate(g.date)}.`);
  }
  else if (a === "moreRows") { UI.limit += 60; renderQueue(); }
  else if (a === "vpnCheck") vpnCheck();
  else if (a === "autoGo") autoGo();
  else if (a === "autoStop") { try { AUTO.st = await api("/api/auto/queue", { enabled: false, items: [] }); } catch {} renderAuto(); toast("Đã dừng: ChatOverlay dừng video đang tải, phần đã tải giữ lại.", 5000); }
  else if (a === "autoSkip" || a === "autoRetry") {
    const k = el.dataset.k, r = autoList().rows.find((x) => x.key === k), ids = new Set(r ? r.vids.map((v) => v.id) : []);
    const st = AUTO.st || {};
    if (a === "autoSkip") await saveSettings({ autoSkip: [...new Set([...(settings().autoSkip || []), k])].slice(-200) });
    // đã duyệt: bỏ khỏi danh sách của ChatOverlay (đang tải thì dừng), hoặc đánh dấu thử lại
    if (st.enabled && (st.items || []).some((i) => ids.has(i.id))) {
      const now = Math.floor(Date.now() / 1000);
      const items = (st.items || []).filter((i) => a === "autoRetry" || !ids.has(i.id)).map((i) => ({ id: i.id, title: i.title, ...(a === "autoRetry" && ids.has(i.id) ? { retry: now } : i.retry ? { retry: i.retry } : {}) }));
      try { AUTO.st = await api("/api/auto/queue", { enabled: true, items }); } catch (e) { toast(e.message, 5000); }
    }
    renderAuto();
  }
  else if (a === "autoUnskip") { await saveSettings({ autoSkip: [] }); renderAuto(); }
  else if (a === "doubts") { UI.doubts = !UI.doubts; renderNeed(); }
  else if (a === "needAll") { UI.needAll = !UI.needAll; delete SB.need; renderNeed(); }
  else if (a === "reviews") { UI.reviews = !UI.reviews; renderNeed(); }
  else if (a === "clipxs") { UI.clipxs = !UI.clipxs; renderNeed(); }
  else if (a === "clipx") {
    const x = el.dataset.x, id = el.dataset.id;
    if (!CLIPX[x]) return;
    await saveMark("clipx:" + id, x, { at: Math.floor(Date.now() / 1000) });
    if (reviewOf(id)) await saveMark("review:" + id, null);
    render(); toast(`Đã ghi: ${CLIPX[x]}. App thôi ghép clip này và thôi nhắc. Bỏ nhãn ở mục "clip không đem đi ghép" dưới Cần làm.`, 6000);
  }
  else if (a === "unclipx") { await saveMark("clipx:" + el.dataset.id, null); render(); toast("Đã bỏ nhãn: app ghép lại clip này.", 4000); }
  else if (a === "review") {
    const note = prompt("Ghi chú ngắn: cần soát lại điều gì?", "");
    if (note === null) return;
    const c = M.clips.find((x) => x.id === el.dataset.id);
    await saveMark("review:" + el.dataset.id, "review", { note: note.trim().slice(0, 300), at: Math.floor(Date.now() / 1000), date: c ? c.date : null });
    render(); toast("Đã đánh dấu clip cần soát lại. Danh sách nằm dưới mục Cần làm.", 4000);
  }
  else if (a === "unreview") { await saveMark("review:" + el.dataset.id, null); render(); }
  else if (a === "xemOn" || a === "xemOff") {
    const r = reviewOf(el.dataset.id);
    if (!r) return;
    const { s: _s, ...rest } = r;
    await saveMark("review:" + el.dataset.id, "review", { ...rest, vn: a === "xemOn" });
    render(); webPushSoon();
    toast(a === "xemOn" ? "Đã đưa clip lên thẻ Cần xem trên web (vài giây sau)." : "Đã bỏ clip khỏi thẻ Cần xem trên web.", 5000);
  }
  else if (a === "xaTake") {
    const id = el.dataset.id, x = (WEB.xa || {})[id];
    if (!x) return;
    if (x.s === "none") {
      await saveMark("clipx:" + id, "nolive", { at: Math.floor(Date.now() / 1000), note: "Người ở Việt Nam xem: không buổi nào" });
      await saveMark("review:" + id, null);
      render(); webPushSoon(); toast("Đã ghi: Không có buổi gốc.", 4000); return;
    }
    const days = [];
    for (const lid of x.pick || []) { const g = groupOfLive(lid), d = g ? g.date : dateOf((ST.streams || {})[lid] || {}); if (d && !days.includes(d)) days.push(d); }
    if (!days.length) { toast("Không tìm thấy buổi live đã chọn trong dữ liệu.", 5000); return; }
    for (const d of days) {
      const prev = (ST.marks || {})[d];
      const ids = [...new Set([...pinIds(prev && prev.s === "done" ? prev : null), id])];
      await saveMark(d, "done", { clip: ids[0], clips: ids, note: `Bạn gắn clip theo câu trả lời trên web` });
    }
    await saveMark("review:" + id, null);
    render(); webPushSoon();
    toast(`Đã ghim clip vào buổi ${days.map(fmtDate).join(", ")}.`, 5000);
  }
  else if (a === "noClip") {
    const k = "noclip:" + el.dataset.d, prev = ((ST.marks || {})[k] || {}).ids || [];
    await saveMark(k, "no", { ids: [...new Set([...prev, el.dataset.id])].slice(-20) });
    render();
    toast(`Đã ghi: clip đó không phải của buổi ${fmtDate(el.dataset.d)}. App ghép lại; không có clip nào khác thì buổi về Cần làm.`, 6000);
  }
  else if (a === "nearLive") {
    UI.nearOpen = UI.nearOpen || new Set();
    const k = el.dataset.k;
    if (UI.nearOpen.has(k)) UI.nearOpen.delete(k); else UI.nearOpen.add(k);
    renderLists();
  }
  else if (a === "pinClip") {
    const c = M.clips && M.clips.find ? M.clips.find((x) => x.id === el.dataset.id) : null;
    const prev = (ST.marks || {})[el.dataset.d];
    const ids = [...new Set([...pinIds(prev && prev.s === "done" ? prev : null), el.dataset.id])];
    await saveMark(el.dataset.d, "done", { clip: ids[0], clips: ids, note: `Bạn gắn ${ids.length > 1 ? ids.length + " clip" : "clip" + (c && c.date ? " " + fmtDate(c.date) : "")} cho buổi này` });
    render();
    toast(`Đã gắn clip cho buổi ${fmtDate(el.dataset.d)}. Buổi đang giữ clip đó (nếu có) sẽ được ghép lại hoặc về Cần làm.`, 6000);
  }
  else if (a === "vpnConfirm") vpnConfirm();
  else if (a === "vpnErrs") { UI.vpnErrs = !UI.vpnErrs; renderNeed(); }
  else if (a === "vpnMark") {
    const id = el.dataset.id, v = vpnOf(id);
    const nx = v === "need" ? "free" : "need";
    await vpnSave({ [id]: nx });
    render();
    toast(nx === "need" ? "Đã đánh dấu cần VPN: video này có trên thẻ Cần tải của web." : "Đã đánh dấu không cần VPN: video này không lên web, bạn tự tải.", 4000);
  }
  else if (a === "spMark") {
    const k = el.dataset.k, s2 = el.dataset.s;
    await saveMark(k, s2, s2 === "done" && el.dataset.on ? { on: el.dataset.on } : null);
    render();
    if (s2) toast(s2 === "done" ? "Đã ghi là xong." : "Đã bỏ qua: gắn nhãn live-no-talkshow, tính là xong.");
  }
  else if (a === "calSched") {
    await saveMark(el.dataset.k, "done", { on: el.dataset.on });
    render(); toast(`Đã ghi hẹn giờ ${fmtDate(el.dataset.on)}.`);
  }
  else if (a === "calUndo") { await saveMark(el.dataset.k, ""); render(); toast("Đã bỏ."); }
  else if (a === "calLive") {
    const x = M.cal.days.find((d) => d.date === el.dataset.d);
    if (!x || !x.live) return;
    await saveMark(x.live.date, "done", { on: x.date, note: "Live mới" });
    if (x.bumped && x.moveTo) for (const e of x.bumped) {
      if (e.clip) await saveMark("pub:" + e.clip.id, "pub", { on: x.moveTo });
      else if (e.key) await saveMark(e.key, "done", { ...((ST.marks || {})[e.key] || {}), s: "done", on: x.moveTo });
    }
    render(); toast(x.bumped && x.moveTo ? `Đã ghi: live mới đăng ${dm(x.date)}, talkshow dời sang ${dm(x.moveTo)}.` : `Đã ghi hẹn giờ ${dm(x.date)}.`, 4000);
  }
  else if (a === "ytClient" || a === "ytClientFile") {
    try {
      const r = await api("/api/yt/client", a === "ytClientFile" ? { file: true } : { clientId: $("#yt-id").value, clientSecret: $("#yt-secret").value });
      if (r.cancelled) return;
      UI.ytEdit = false; ST = await api("/api/state"); render(); renderSettings(); toast("Đã lưu Client ID. Bấm Kết nối YouTube.", 4000);
    } catch (e) { toast(e.message, 5000); }
  }
  else if (a === "ytEdit") { UI.ytEdit = true; renderSettings(); }
  else if (a === "ytLater") { UI.ytLater = true; ytExpCheck(); }
  else if (a === "ytConnect" || a === "ytReconnect") {
    UI.ytConnecting = true; ytExpCheck();
    try {
      await api("/api/yt/connect", {});
      toast("Đã mở trang đăng nhập Google trong trình duyệt. Chọn kênh của bạn rồi bấm Cho phép.", 15000);
      const t0 = Date.now() / 1000 - 5, w0 = !!(ST.youtube || {}).canWrite;
      // đang nối sẵn (nối lại để thêm quyền) thì chờ tới lần đọc lịch sau khi cho phép
      const y = await ytWait(300, (y) => y.connected && !y.syncing && y.lastSync && (w0 || y.canWrite || y.lastSync > t0));
      if (!$("#settings").classList.contains("hidden")) renderSettings();
      if (y.canWrite && PUB.open && PUB.err) pubOpen(PUB.open);
      toast(y.connected && !y.canWrite ? "Vẫn chỉ có quyền đọc. Bấm Nối lại YouTube và cho phép ở trang Google." : y.connected ? `Đã kết nối YouTube${y.channel ? `, kênh ${y.channel}` : ""}. Đã đọc ${y.count || 0} video, ${y.scheduled || 0} video hẹn giờ.` : "Chưa kết nối được. Bấm Kết nối YouTube để thử lại.", 6000);
    } catch (e) { toast(e.message, 5000); }
    UI.ytConnecting = false; ytExpCheck();
  }
  else if (a === "ytSync" || a === "scanAll") await scanAll();
  else if (a === "selMark") await selMark(el.dataset.s);
  else if (a === "updCheck") await updCheck(true, false);
  else if (a === "updInstall") await updInstall();
  else if (a === "selClear") selClear();
  else if (a === "fold") { const id = el.dataset.id; if (FOLD.has(id)) FOLD.delete(id); else FOLD.add(id); localStorage.setItem("ppt-fold", JSON.stringify([...FOLD])); KB.idx = -1; renderLists(); }
  else if (a === "ytDisconnect") {
    await api("/api/yt/disconnect", {}); ST = await api("/api/state"); render(); renderSettings(); toast("Đã ngắt kết nối YouTube.");
  }
  else if (a === "spMore") { UI.spLimit += 20; renderSpecial(); }

  else if (a === "orderReset") { if (confirm("Bỏ thứ tự bạn đã kéo thả, quay về thứ tự gốc?")) { await saveSettings({ order: null }); render(); webPushSoon(); toast("Đã về thứ tự gốc."); } }
  else if (a === "needMore") { UI.needLimit += 20; renderNeed(); }
  else if (a === "webFolder") { try { const r = await api("/api/web/folder", {}); toast(ST.dialogs ? "Đã mở thư mục cloudflare-pages. Kéo thả cả thư mục này lên Cloudflare Pages." : "Thư mục: " + r.path, 6000); } catch (e) { toast(e.message, 6000); } }
  else if (a === "webSet") {
    const u = $("#web-url").value.trim();
    if (!u) return toast("Dán địa chỉ trang workers.dev của bạn vào ô trước.");
    toast("Đang nối trang…", 20000);
    try { ST.web = await api("/api/web/set", { url: u }); toast("Đã nối Lịch trên web.", 4000); WEB.sent = ""; await webSync(false, true); } catch (e) { toast(e.message, 8000); }
    renderSettings();
  }
  else if (a === "webNow") { toast("Đang cập nhật lên web…", 20000); await webSync(true, true); toast((ST.web || {}).lastErr ? ST.web.lastErr : "Đã cập nhật lên web.", 5000); }
  else if (a === "webCopy") { await copyText(ST.web.url); toast("Đã chép link xem."); }
  else if (a === "webHelper") { await copyText(ST.web.helperLink); toast("Đã chép link người tải. Gửi link này cho người tải video ở Việt Nam.", 5000); }
  else if (a === "webOwner") { await copyText(ST.web.ownerLink); toast("Đã chép link chủ kênh. Đừng gửi link này cho người khác.", 5000); }
  else if (a === "webOff") { if (confirm("Thôi nối Lịch trên web? Trang trên Cloudflare vẫn giữ lịch cũ.")) { ST.web = await api("/api/web/off", {}); renderSettings(); } }
  else if (a === "checkVpn") startJob({ kind: "check", ids: [c.vpnRefId] }, () => { const r = (ST.access || {})[c.vpnRefId]; toast(JOB.msg || (r && r.s === "ok" ? "VPN đang chạy." : "Chưa tải được video mốc."), 5000); });
  else if (a === "checkOne") startJob({ kind: "check", ids: [el.dataset.id] }, () => toast(JOB.msg || "Đã kiểm tra.", 5000));
  else if (a === "reveal") { await api("/api/reveal", { path: el.dataset.p }).catch(() => {}); }
  else if (a === "pick") {
    const p = await pick(el.dataset.k === "srcFolder" ? "src" : "out");
    if (p) { await saveSettings({ [el.dataset.k]: p }); await scan(); }
  }
  else if (a === "pickInput") { const p = await pick(el.dataset.k === "s-src" ? "src" : "out"); if (p) $("#" + el.dataset.k).value = p; }
  else if (a === "pickYtdlp") { const p = await pick("ytdlp"); if (p) $("#s-ytdlp").value = p; }
  else if (a === "openSettings") { $("#settings").classList.remove("hidden"); renderSettings(); }
  else if (a === "closeSettings") { $("#settings").classList.add("hidden"); }
  else if (a === "saveSettings") await saveSettingsForm();
  else if (a === "refPlaylist") startJob({ kind: "playlist", url: c.playlistUrl || SEED.playlistUrl });
  else if (a === "refChannel") startJob({ kind: "channel", url: c.channelUrl });
  else if (a === "afterAll") { UI.afterAll = !UI.afterAll; renderAfter(); }
  else if (a === "afterMore") { UI.afterLimit += 60; renderAfter(); }
  else if (a === "afterExact") { const ids = [...M.afterUndated, ...M.afterList.flatMap((g) => g.streams.filter((s) => s.approx).map((s) => s.id))]; if (ids.length) startJob({ kind: "details", ids }); }
  else if (a === "refAll") startJob({ kind: "streams", urls: c.sources }, fetchDates);
  else if (a === "refMore" || a === "refAnchor") fetchDates();
  else if (a === "import") await importData();
  else if (a === "restore") await restoreData();
  else if (a === "refExact") {
    // đã nối YouTube: đọc bằng YouTube (đọc được cả video giới hạn độ tuổi); còn sót thì mới dùng yt-dlp (cần VPN)
    if ((ST.youtube || {}).connected) await ytScan(false);
    else { const ids = approxIds(); if (ids.length) startJob({ kind: "details", ids }); }
  }
  else if (a === "cancel") { afterJob = null; await api("/api/cancel", {}); }
  else if (a === "hideJob") { JOB = { state: "idle" }; renderJob(); }
});

document.addEventListener("toggle", (ev) => { if (ev.target.classList && ev.target.classList.contains("sp-done")) UI.spDoneOpen = ev.target.open; }, true);

document.addEventListener("change", (ev) => { if (ev.target.id === "s-theme") { localStorage.setItem("ppt-theme", ev.target.value); applyTheme(); } });
// 0.2.34: ô tự tải lưu ngay
document.addEventListener("change", async (ev) => {
  if (ev.target.id === "s-autodl") {
    await saveSettings({ autoDl: ev.target.checked });
    if (!ev.target.checked) { try { AUTO.st = await api("/api/auto/queue", { enabled: false, items: [] }); } catch {} }
    else autoPoll();
    renderAuto();
    toast(ev.target.checked ? "Đã bật tự tải: danh sách tải hiện ở đầu trang, bạn duyệt rồi mới tải." : "Đã tắt tự tải: ChatOverlay dừng video đang tải, phần đã tải giữ lại.", 5000);
  } else if (ev.target.id === "s-autocount") {
    await saveSettings({ autoCount: Math.max(1, Math.min(10, +ev.target.value || 3)) });
    renderAuto();
  }
});
// ô tự cập nhật lưu ngay, không cần bấm Lưu
document.addEventListener("change", async (ev) => {
  if (ev.target.id !== "s-autoupd") return;
  await saveSettings({ autoUpdate: ev.target.checked });
  toast(ev.target.checked ? "Đã bật tự cập nhật." : "Đã tắt tự cập nhật: có bản mới app chỉ báo, bạn tự bấm cài.", 4000);
  if (ev.target.checked) updAuto();
});
// ô tìm kiếm
$("#q").addEventListener("input", (ev) => { clearTimeout(qTimer); qTimer = setTimeout(() => setQuery(ev.target.value), 150); });
// phím tắt
let lastInput = Date.now(), blurAt = 0;
for (const e of ["keydown", "mousedown", "wheel", "touchstart"]) document.addEventListener(e, () => { lastInput = Date.now(); }, { passive: true, capture: true });
window.addEventListener("blur", () => { blurAt = Date.now(); });
window.addEventListener("focus", () => { blurAt = 0; lastInput = Date.now(); });
document.addEventListener("keydown", (ev) => {
  const k = ev.key, ctrl = ev.ctrlKey || ev.metaKey;
  const inField = ev.target.closest && ev.target.closest("input, textarea, select");
  const overlay = !$("#settings").classList.contains("hidden") || !$("#ytExp").classList.contains("hidden") || !$("#pubDlg").classList.contains("hidden");
  if (k === "Escape" && PUB.open) { pubClose(); return; }
  if ((ctrl && (k === "r" || k === "R")) || k === "F5") { ev.preventDefault(); if (!overlay && ST) scanAll(); return; }
  if (ctrl && (k === "f" || k === "F")) { ev.preventDefault(); if (!overlay) { $("#q").focus(); $("#q").select(); } return; }
  if (k === "Escape" && ev.target.id === "q") { ev.target.value = ""; setQuery(""); ev.target.blur(); return; }
  if (inField || overlay || ctrl || ev.altKey || !M) return;
  if (k === "ArrowDown" || k === "ArrowUp") { ev.preventDefault(); KB.move(k === "ArrowDown" ? 1 : -1, ev.shiftKey); return; }
  if (k === "Escape") { if (SEL.size) return selClear(); KB.idx = -1; KB.apply(); return; }
  if (k === "Enter" && SEL.size && !(ev.target.closest && ev.target.closest("button, a"))) { ev.preventDefault(); selMark("done"); return; }
  if (k === "Enter" && KB.idx >= 0 && !(ev.target.closest && ev.target.closest("button, a"))) {
    const r = KB.rows()[KB.idx];
    const b = r && r.querySelector('button[data-s="done"]');
    if (b) { ev.preventDefault(); b.click(); }
  }
});
$("#q").addEventListener("keydown", (ev) => { if (ev.key === "Enter" || ev.key === "ArrowDown") { ev.preventDefault(); ev.target.blur(); KB.idx = -1; KB.move(1); } });
// nhịp kiểm tra web: đang dùng 20 giây; thu nhỏ hoặc rời app quá 2 phút, hay để yên 10 phút: 60 giây; để yên 1 giờ hoặc cửa sổ bị ẩn: 2 phút
function webGap() {
  const idle = Date.now() - lastInput;
  let g = 20000;
  if ((blurAt && Date.now() - blurAt > 120000) || idle > 600000) g = 60000;
  if (document.hidden || idle > 3600000) g = 120000;
  return Math.max(g, Math.min(120000, 20000 * (1 + WEB.fail)));
}
// lưu khung hình đã vẽ để lần mở sau hiện ngay
let viewTimer = 0;
function saveView() { if (viewTimer) return; viewTimer = setTimeout(() => { viewTimer = 0; if (UI.q) return saveView(); try {
    // chỉ giữ 12 dòng đầu mỗi khung cuộn cho nhẹ
    const c = $(".main").cloneNode(true);
    for (const box of c.querySelectorAll(".sbox")) while (box.children.length > 12) box.lastElementChild.remove();
    for (const r of c.querySelectorAll(".q.sel")) r.classList.remove("sel");
    localStorage.setItem("ppt-view", c.innerHTML);
  } catch {} }, 2000); }

let lastFocusScan = 0;
let lastFocusYt = 0;
window.addEventListener("focus", () => {
  if (ST) pubPoll();
  if (webOn() && Date.now() - WEB.lastPull > 10000) webSync();
  if (ST && Date.now() - lastFocusScan > 15000) { lastFocusScan = Date.now(); scan(true); }
  // quay lại app sau khi hẹn giờ trên YouTube Studio: tự quét lại (tối đa 1 lần mỗi 2 phút)
  const y = ST && ST.youtube;
  if (y && y.connected && !y.syncing && Date.now() - lastFocusYt > 120000 && Date.now() / 1000 - (y.lastSync || 0) > 120) { lastFocusYt = Date.now(); ytScan(true); }
});

(async function init() {
  // mở app: hiện ngay khung hình lần trước (mờ, chưa bấm được) trong lúc đọc dữ liệu
  try { const v = localStorage.getItem("ppt-view"); if (v) { $(".main").innerHTML = v; document.body.classList.add("booting"); } } catch {}
  try {
    [SEED, ST] = await Promise.all([api("/api/seed"), api("/api/state")]);
    JOB = await api("/api/job");
    render();
    document.body.classList.remove("booting");
    lastFocusScan = Date.now();
    // việc chạy ngầm sau khi đã hiện lịch: đếm thư mục, kéo thay đổi từ web
    setTimeout(() => scan(true), 300);
    if (JOB.state === "running") pollJob();
    if ((ST.youtube || {}).syncing) ytWait(120, (y) => !y.syncing);
    setTimeout(() => webSync(), 1500);
    pubPoll(); setInterval(pubPoll, 2000);
    setTimeout(autoPoll, 2000); // 0.2.34: tiến độ tự tải
    setTimeout(capmKick, 20000); setInterval(capmKick, 600000); // 0.3.1: so phụ đề
    // 0.2.23: kiểm tra bản mới trên GitHub (mỗi ngày tối đa một lần, app tự nhớ lần kiểm tra trước)
    setTimeout(async () => { await updCheck(false, true); if ((UPD.st || {}).state && UPD.st.state !== "idle" && UPD.st.state !== "error") updPoll(); else updAuto(); }, 4000);
    // Gần thời gian thực: khi app đang chạy, kéo thay đổi từ web và đẩy lịch nếu lịch đổi, nhịp theo webGap()
    setInterval(() => { if (Date.now() - WEB.lastPull > webGap() - 1000) webSync(); }, 5000);
  } catch (e) {
    document.body.innerHTML = `<div class="empty">Không mở được dữ liệu: ${esc(e.message)}</div>`;
  }
})();
