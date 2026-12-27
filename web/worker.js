// PewPew Tracker – Lịch trên web. Tệp _worker.js cho Cloudflare Pages (gói miễn phí, kéo thả trong trang quản lý).
// Cần một KV namespace gắn vào dự án Pages với tên biến LICH, rồi tải lên lại một lần để có hiệu lực.
// Ai có link đều XEM được lịch, mục Cần làm và thẻ Cần tải. Người có mã chủ (app trên máy tạo ra) ghi được
// Xong, Bỏ qua, Đã hẹn giờ. Người có link người tải chỉ ghi được Đã tải, Bỏ qua, Đã làm ở thẻ Cần tải.
// Trang này không lưu mật khẩu Google hay YouTube, chỉ lưu lịch do app gửi lên.
// v7 (app 0.2.23): link Google Drive để người tải tải video lên; chỉ người có link người tải hoặc chủ kênh đọc được.
// v9 (app 0.3.3): thẻ Cần xem. App gửi danh sách clip cần người ở Việt Nam xem; danh sách và câu trả lời
// giữ riêng như link Drive, chỉ người có link người tải hoặc chủ kênh đọc được, không nằm trong lịch công khai.
const WORKER_VERSION = 9;
const MAX_BODY = 1_500_000;

const json = (v, status = 200) =>
  new Response(JSON.stringify(v), { status, headers: { "content-type": "application/json; charset=utf-8", "cache-control": "no-store" } });

async function sha256(s) {
  const b = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(s));
  return [...new Uint8Array(b)].map((x) => x.toString(16).padStart(2, "0")).join("");
}
function bearer(req) {
  const h = req.headers.get("authorization") || "";
  return h.startsWith("Bearer ") ? h.slice(7).trim() : "";
}
async function role(req, env) {
  const k = bearer(req);
  if (k.length < 32 || k.length > 200) return "";
  const h = await sha256(k);
  // đọc ít nhất có thể (gói miễn phí: 100.000 lượt đọc KV mỗi ngày)
  const own = await env.LICH.get("keyhash");
  if (own && own === h) return "owner";
  const help = await env.LICH.get("helperhash");
  return help && help === h ? "helper" : "";
}
async function readBody(req) {
  const t = await req.text();
  if (t.length > MAX_BODY) throw new Error("quá lớn");
  return t ? JSON.parse(t) : {};
}
async function getOps(env) {
  return (await env.LICH.get("ops", "json")) || [];
}
const DATE = /^\d{4}-\d{2}-\d{2}$/;
const KEY = /^[\w:.\-]{1,80}$/;
const YID = /^[\w-]{11}$/;
// Danh sách Cần xem do app gửi: chỉ giữ các trường cần thiết, cắt độ dài.
function cleanXem(a) {
  if (!Array.isArray(a)) return [];
  const str = (v, n) => String(v == null ? "" : v).slice(0, n);
  return a.slice(0, 60).filter((x) => x && YID.test(String(x.id))).map((x) => ({
    id: x.id, title: str(x.title, 200), date: DATE.test(String(x.date || "")) ? x.date : "", min: Math.max(0, Math.min(1e4, +x.min || 0)),
    hint: str(x.hint, 400), blocked: x.blocked === "lives" ? "lives" : x.blocked ? "clip" : "",
    cands: (Array.isArray(x.cands) ? x.cands : []).slice(0, 12).filter((c) => c && YID.test(String(c.id))).map((c) => ({ id: c.id, label: str(c.label, 200), min: Math.max(0, Math.min(1e4, +c.min || 0)) })),
  }));
}
const DRIVE = /^https:\/\/(drive|docs)\.google\.com\/[^\s"'<>]{1,400}$/;

export default {
  async fetch(req, env) {
    const url = new URL(req.url);
    const p = url.pathname;
    if (!env.LICH) return new Response("Chưa gắn KV namespace tên biến LICH, hoặc gắn rồi nhưng chưa tải lên lại (xem HUONG-DAN mục 15).", { status: 500 });
    try {
      if (req.method === "GET" && (p === "/" || p === "/index.html"))
        return new Response(PAGE, { headers: { "content-type": "text/html; charset=utf-8", "cache-control": "no-store", "x-frame-options": "DENY", "referrer-policy": "no-referrer" } });
      if (req.method === "GET" && p === "/api/state") {
        const [state, ops, dl] = await Promise.all([env.LICH.get("state", "json"), getOps(env), env.LICH.get("dl", "json")]);
        return json({ version: WORKER_VERSION, state, ops: ops.map(({ id, key, s, on, title, at }) => ({ id, key, s, on, title, at })), dl: dl || {} });
      }
      // Trang tự kiểm tra vài giây một lần: chỉ đọc dấu thời gian lịch, thay đổi chờ máy nhà và trạng thái tải.
      // Lịch đầy đủ chỉ tải lại khi dấu thời gian đổi.
      if (req.method === "GET" && p === "/api/live") {
        const [stamp, ops, dl] = await Promise.all([env.LICH.get("stamp"), getOps(env), env.LICH.get("dl", "json")]);
        return json({ version: WORKER_VERSION, stamp: +stamp || 0, ops: ops.map(({ id, key, s, on, title, at }) => ({ id, key, s, on, title, at })), dl: dl || {} });
      }
      if (req.method !== "POST" && !(req.method === "GET" && p === "/api/ops")) return json({ error: "không có" }, 404);

      // App trên máy nhận chủ trang lần đầu (chỉ được một lần; muốn đổi thì xoá mục keyhash trong KV).
      if (p === "/api/claim") {
        const k = bearer(req);
        if (k.length < 32 || k.length > 200) return json({ error: "mã không hợp lệ" }, 400);
        const h = await sha256(k);
        const cur = await env.LICH.get("keyhash");
        if (cur && cur !== h) return json({ error: "Trang này đã được một app khác nhận làm chủ." }, 403);
        if (!cur) await env.LICH.put("keyhash", h);
        return json({ ok: true, version: WORKER_VERSION });
      }
      const who = await role(req, env);
      if (!who) return json({ error: "Sai mã, hoặc link đã cũ." }, 403);
      if (p === "/api/check") return json({ ok: true, role: who, version: WORKER_VERSION });
      if (p === "/api/drive") return json({ drive: (await env.LICH.get("drive")) || "" });
      if (p === "/api/xem") {
        const [xem, xa] = await Promise.all([env.LICH.get("xem", "json"), env.LICH.get("xa", "json")]);
        return json({ xem: xem || [], xa: xa || {}, version: WORKER_VERSION });
      }
      if (p === "/api/xa") {
        // người tải hoặc chủ kênh trả lời một clip: s = "live" (kèm pick: các buổi đúng), "none", "unsure", "" (xoá câu trả lời)
        const b = await readBody(req);
        const xem = (await env.LICH.get("xem", "json")) || [];
        const it = xem.find((x) => x.id === b.id);
        if (!it || !["live", "none", "unsure", "note", ""].includes(b.s)) return json({ error: "câu trả lời không hợp lệ" }, 400);
        const ok = new Set(it.cands.map((c) => c.id));
        const pick = (Array.isArray(b.pick) ? b.pick : []).filter((x) => ok.has(x)).slice(0, 12);
        if (b.s === "live" && !pick.length) return json({ error: "Hãy chọn ít nhất một buổi live." }, 400);
        const xa = (await env.LICH.get("xa", "json")) || {};
        if (b.s) xa[b.id] = { s: b.s, pick: b.s === "live" ? pick : [], note: String(b.note || "").slice(0, 500), at: Math.floor(Date.now() / 1000), by: who };
        else delete xa[b.id];
        const ks = Object.keys(xa);
        if (ks.length > 300) ks.sort((a, c) => xa[a].at - xa[c].at).slice(0, ks.length - 300).forEach((k) => delete xa[k]);
        await env.LICH.put("xa", JSON.stringify(xa));
        return json({ ok: true, xa });
      }
      if (p === "/api/dl") {
        // người tải hoặc chủ kênh: "" (hoàn tác, chưa làm), "tai" (đã tải), "bo" (bỏ qua), "xong" (đã làm)
        const b = await readBody(req);
        if (!KEY.test(String(b.key || "")) || !["", "tai", "bo", "xong"].includes(b.s)) return json({ error: "thay đổi không hợp lệ" }, 400);
        const dl = (await env.LICH.get("dl", "json")) || {};
        if (b.s) dl[b.key] = { s: b.s, at: Math.floor(Date.now() / 1000), by: who };
        else delete dl[b.key];
        const ks = Object.keys(dl);
        if (ks.length > 1500) ks.sort((a, c) => dl[a].at - dl[c].at).slice(0, ks.length - 1500).forEach((k) => delete dl[k]);
        await env.LICH.put("dl", JSON.stringify(dl));
        return json({ ok: true, dl });
      }
      if (who !== "owner") return json({ error: "Link người tải chỉ ghi được Đã tải, Bỏ qua, Đã làm." }, 403);
      // app trên máy kéo cả trạng thái người tải đánh dấu, để chủ kênh theo dõi trong app
      if (p === "/api/ops") { const [ops, dl, xa] = await Promise.all([getOps(env), env.LICH.get("dl", "json"), env.LICH.get("xa", "json")]); return json({ ops, dl: dl || {}, xa: xa || {}, version: WORKER_VERSION }); }
      const b = await readBody(req);
      if (p === "/api/push") {
        if (!b || typeof b !== "object" || !Array.isArray(b.days) || !Array.isArray(b.need)) return json({ error: "dữ liệu lịch không hợp lệ" }, 400);
        if (/^[0-9a-f]{64}$/.test(String(b.helperHash || "")) && (await env.LICH.get("helperhash")) !== b.helperHash) await env.LICH.put("helperhash", b.helperHash);
        delete b.helperHash;
        // link Drive không nằm trong lịch công khai: giữ riêng, chỉ trả cho người tải và chủ kênh
        const drive = DRIVE.test(String(b.drive || "")) ? b.drive : "";
        if (((await env.LICH.get("drive")) || "") !== drive) { if (drive) await env.LICH.put("drive", drive); else await env.LICH.delete("drive"); }
        delete b.drive;
        // Cần xem: cũng giữ riêng; app chỉ gửi khi trang đã lên bản 9
        if (Array.isArray(b.xem)) { const x = JSON.stringify(cleanXem(b.xem)); if (((await env.LICH.get("xem")) || "[]") !== x) await env.LICH.put("xem", x); }
        delete b.xem;
        b.pushedAt = Math.floor(Date.now() / 1000);
        await env.LICH.put("state", JSON.stringify(b));
        await env.LICH.put("stamp", String(b.pushedAt));
        return json({ ok: true, version: WORKER_VERSION });
      }
      if (p === "/api/op") {
        let ops = await getOps(env);
        if (b.cancel) ops = ops.filter((o) => o.id !== b.cancel);
        else {
          if (!KEY.test(String(b.key || "")) || !["done", "skip", ""].includes(b.s) || (b.on && !DATE.test(b.on))) return json({ error: "thay đổi không hợp lệ" }, 400);
          if (ops.length >= 300) return json({ error: "Có quá nhiều thay đổi chưa về máy nhà." }, 400);
          ops = ops.filter((o) => o.key !== b.key);
          ops.push({ id: Date.now() * 1000 + Math.floor(Math.random() * 1000), key: b.key, s: b.s, on: b.on || "", title: String(b.title || "").slice(0, 200), at: Math.floor(Date.now() / 1000) });
        }
        await env.LICH.put("ops", JSON.stringify(ops));
        return json({ ok: true, ops });
      }
      if (p === "/api/ack") {
        const ids = new Set(Array.isArray(b.ids) ? b.ids : []);
        const ops = (await getOps(env)).filter((o) => !ids.has(o.id));
        await env.LICH.put("ops", JSON.stringify(ops));
        return json({ ok: true, left: ops.length });
      }
      return json({ error: "không có" }, 404);
    } catch (e) {
      return json({ error: String((e && e.message) || e).slice(0, 200) }, 400);
    }
  },
};

const PAGE = `<!doctype html>
<html lang="vi"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<meta name="robots" content="noindex"><title>Lịch đăng PewPew</title>
<style>
:root{--bg:#14161b;--pn:#1d2027;--bd:#2c313b;--tx:#e8eaee;--mu:#98a0ad;--talk:#4c8dff;--non:#e86bb0;--ok:#3fbf7f;--wa:#ffb347}
*{box-sizing:border-box}body{margin:0;background:var(--bg);color:var(--tx);font:14px/1.45 system-ui,Segoe UI,Roboto,sans-serif}
header{position:sticky;top:0;background:var(--bg);border-bottom:1px solid var(--bd);padding:10px 14px;display:flex;flex-wrap:wrap;gap:8px;align-items:center;z-index:2}
header b{font-size:16px}.mu{color:var(--mu)}.sm{font-size:12px}main{padding:12px 14px;max-width:1100px;margin:auto}
h2{font-size:15px;margin:18px 0 8px}button{background:#2a2f39;color:var(--tx);border:1px solid var(--bd);border-radius:6px;padding:4px 9px;font:inherit;cursor:pointer}
button.pr{background:#2f6fe0;border-color:#2f6fe0}button.on{background:#3a4150;border-color:#8db7ff}a{color:#8db7ff}
.tabs{display:flex;gap:6px;margin:4px 0 10px}.tabs button{padding:6px 14px;font-weight:600}
.chip{display:inline-block;border-radius:10px;padding:0 7px;font-size:12px;color:#fff}.t-talk{background:var(--talk)}.t-non{background:var(--non)}
.s-tai{background:#2b6e4f}.s-xong{background:var(--ok);color:#06240f}.s-no{background:#4a3a20;color:#ffd9a0}.alt{background:#3a3f4a;color:#cfd5df}
.cal{display:grid;grid-template-columns:repeat(7,minmax(0,1fr));gap:6px}.wd{font-size:12px;color:var(--mu);text-align:center}
.day{background:var(--pn);border:1px solid var(--bd);border-radius:8px;padding:6px;min-height:84px;font-size:12px;overflow:hidden}
.day.past{opacity:.5}.day.today{outline:2px solid #ffd257}.day.slot{background:#24202a}
.day.taken.k-talk{border-color:var(--talk)}.day.taken.k-non{border-color:var(--non)}
.day.plan.k-talk{border:1px dashed var(--talk)}.day.plan.k-non{border:1px dashed var(--non)}
.dh{font-weight:600;margin-bottom:3px}.ce{margin:3px 0;word-break:break-word}.st{color:var(--ok)}
.row{display:flex;gap:10px;align-items:flex-start;background:var(--pn);border:1px solid var(--bd);border-left:4px solid var(--talk);border-radius:8px;padding:8px 10px;margin:6px 0}
.row.k-non{border-left-color:var(--non)}.row .d{min-width:104px}.row .m{flex:1;min-width:0;word-break:break-word}.row .x{display:flex;gap:6px;flex-wrap:wrap;align-items:center}
.lk{display:flex;gap:6px;align-items:center;flex-wrap:wrap;margin:2px 0}.pend{opacity:.55;text-decoration:line-through}.dim{opacity:.6}.strike .m>div:first-child{text-decoration:line-through}.s-bo{background:#4a3a20;color:#ffd9a0}
.note{background:#2a2418;border:1px solid #5a4a22;border-radius:8px;padding:8px 10px;margin:8px 0}.late{color:var(--wa);font-weight:600}
.hidden{display:none}
.xc{background:var(--pn);border:1px solid var(--bd);border-radius:10px;padding:10px;margin:10px 0}.xc.done{border-color:#2b6e4f}
.xh{display:flex;flex-wrap:wrap;gap:6px;align-items:center;margin-bottom:6px}.xg{display:grid;grid-template-columns:repeat(auto-fill,minmax(250px,1fr));gap:10px;margin-top:8px}
.xcl{max-width:520px}.vb{background:#0c0d10;border:1px solid var(--bd);border-radius:8px;overflow:hidden}.vb.on{border-color:#3fbf7f;box-shadow:0 0 0 2px #3fbf7f inset}
.vp{position:relative;aspect-ratio:16/9;background:#000 center/cover no-repeat;cursor:pointer}.vp iframe{position:absolute;inset:0;width:100%;height:100%;border:0}
.vp .pl{position:absolute;inset:0;margin:auto;width:58px;height:40px;border-radius:10px;background:rgba(0,0,0,.65);color:#fff;font-size:20px;display:flex;align-items:center;justify-content:center}
.vi{padding:6px 8px;display:flex;flex-direction:column;gap:5px}.vi .ln{display:flex;gap:6px;flex-wrap:wrap;align-items:center}
.ans{display:flex;flex-wrap:wrap;gap:6px;align-items:center;margin-top:8px}textarea{width:100%;min-height:56px;background:#11131a;color:var(--tx);border:1px solid var(--bd);border-radius:6px;padding:6px;font:inherit}
.ok-t{color:var(--ok)}.bad-t{color:#ff8a8a}button.big{padding:7px 12px}

@media(max-width:760px){.xg{grid-template-columns:1fr}button{padding:7px 11px}.cal{grid-template-columns:1fr}.wd{display:none}.day{min-height:0}.day.past{display:none}.row{flex-wrap:wrap}}
</style></head><body>
<header><b>Lịch đăng PewPew</b><span id="upd" class="mu sm"></span><span id="chk" class="mu sm"></span><span style="flex:1"></span><span id="who" class="sm"></span></header>
<main><div class="tabs"><button id="tab-cal" data-tab="cal">Lịch</button><button id="tab-dl" data-tab="dl">Cần tải</button><button id="tab-xem" data-tab="xem" class="hidden">Cần xem</button></div>
<section id="p-cal"><div id="pend"></div><h2>Lịch đăng <span class="sm mu">thứ 3 và thứ 5 cho Non-Talkshow, ngày khác đăng talkshow cũ</span></h2><div id="cal" class="cal"></div>
<h2>Cần làm <span id="cnt" class="sm mu"></span></h2><div id="need"></div><div id="more"></div></section>
<section id="p-dl" class="hidden"><div class="note sm">Video cần tải, xếp theo ngày đăng dự kiến: tải trước ngày đăng. Link đầu là bản chính; link ghi "dự phòng" chỉ dùng khi bản chính lỗi. Ngày đăng có thể đổi khi chủ kênh hẹn giờ khác hoặc có live mới.</div>
<div id="drive"></div><div id="co"></div><div id="dlsum" class="sm"></div><div class="lk" id="dlf"></div><div id="dl"></div><div id="dlmore"></div></section>
<section id="p-xem" class="hidden"><div class="note sm">Các clip dưới đây chủ kênh không xem được từ nước mình đang ở. Bạn xem clip, rồi xem các buổi live gợi ý, và cho biết clip được cắt từ buổi nào. Bấm vào ảnh để xem ngay trên trang; video không phát thì bấm <b>Mở trên YouTube</b>.</div><div id="xem"></div></section></main>
<script>
"use strict";
const $=(s)=>document.querySelector(s);
const esc=(s)=>String(s==null?"":s).replace(/[&<>"']/g,(c)=>({"&":"&amp;","<":"&lt;",">":"&gt;",'"':"&quot;","'":"&#39;"}[c]));
const WD=["CN","T2","T3","T4","T5","T6","T7"];
const fd=(d)=>{if(!d)return"";const[y,m,dd]=d.split("-");return +dd+"/"+(+m)+"/"+y;};
const dm=(d)=>fd(d).replace(/\\/\\d+$/,"");
const wd=(d)=>WD[new Date(d+"T00:00:00Z").getUTCDay()];
const yt=(id)=>"https://www.youtube.com/watch?v="+encodeURIComponent(id);
const today=()=>new Date(Date.now()+7*3600e3).toISOString().slice(0,10);
const dayDiff=(a,b)=>Math.round((Date.parse(a)-Date.parse(b))/864e5);
let K=localStorage.getItem("ppk")||"",R=localStorage.getItem("ppr")||"",S=null,OPS=[],DL={},LIM=30,DLIM=40,F=localStorage.getItem("ppf2")||"all";
let TAB=localStorage.getItem("pptab")||"",DRV="",XEM=null,XA={},XD={};
async function call(p,b){const r=await fetch(p,{method:"POST",headers:{"authorization":"Bearer "+K,"content-type":"application/json"},body:JSON.stringify(b||{})});const j=await r.json().catch(()=>({}));if(!r.ok)throw new Error(j.error||("Lỗi "+r.status));return j;}
async function login(){const m=location.hash.match(/(k|h)=([0-9a-f]{32,200})/);if(!m)return;history.replaceState(null,"",location.pathname);K=m[2];
 try{const j=await call("/api/check");R=j.role;localStorage.setItem("ppk",K);localStorage.setItem("ppr",R);if(R==="helper"&&!localStorage.getItem("pptab"))TAB="dl";}
 catch(e){K="";R="";localStorage.removeItem("ppk");localStorage.removeItem("ppr");alert("Link không đúng hoặc đã cũ: "+e.message);}}
const owner=()=>!!K&&R==="owner",helper=()=>!!K&&(R==="helper"||R==="owner");
async function loadXem(){if(!helper())return;try{const j=await call("/api/xem");XEM=Array.isArray(j.xem)?j.xem:[];XA=j.xa||{};}catch(e){XEM=null;}tabs();drawXem();}
async function drive(){if(!helper())return;loadXem();try{const j=await call("/api/drive");DRV=/^https:\\/\\/(drive|docs)\\.google\\.com\\//.test(j.drive||"")?j.drive:"";}catch(e){DRV="";}if(S)drawDl();}
async function load(){try{const r=await fetch("/api/state",{cache:"no-store"});const j=await r.json();S=j.state;OPS=j.ops||[];DL=j.dl||{};draw();}catch(e){$("#upd").textContent="Không tải được lịch";}}
const opOf=(k)=>OPS.find((o)=>o.key===k);
function links(ls,dlMode){return(ls||[]).map((l)=>'<div class="lk"><a href="'+yt(l.id)+'" target="_blank" rel="noopener noreferrer">'+esc(l.label||l.id)+'</a>'+(l.min?' <span class="mu sm">'+l.min+' phút</span>':"")+(dlMode&&l.alt?' <span class="chip alt">dự phòng</span>':"")+' <button class="sm" data-copy="'+esc(l.id)+'">Chép link</button>'+(dlMode?' <a href="chatoverlay://download?url='+encodeURIComponent(yt(l.id))+'" title="Mở ChatOverlay với link này dán sẵn ở tab Tải video, rồi bấm Tải video"><button class="sm pr">Mở trong ChatOverlay</button></a>':"")+'</div>').join("");}
function opBtns(key,title,on,label,t){if(!owner()||!key)return"";const o=opOf(key);if(o)return'<span class="sm mu">'+(o.s==="done"?"Đã ghi xong":o.s==="skip"?"Đã ghi bỏ qua":"Đã ghi bỏ")+', chờ máy nhà</span> <button class="sm" data-cancel="'+o.id+'">Huỷ</button>';
 if(on)return'<button class="sm pr" data-op="done" data-k="'+esc(key)+'" data-on="'+on+'" data-t="'+esc(title)+'">'+esc(label)+'</button>';
 return'<button class="sm pr" data-op="done" data-k="'+esc(key)+'"'+(t==="non"?' data-t="'+esc(title)+'" data-on="'+today()+'" title="Ghi là đã đăng hôm nay">Đã đăng':' data-t="'+esc(title)+'">Xong')+'</button><button class="sm" data-op="skip" data-k="'+esc(key)+'" data-t="'+esc(title)+'">Bỏ qua</button>';}
const DLN={tai:"Đã tải",bo:"Bỏ qua",xong:"Đã làm"};
// Chưa làm: để nguyên. Đã tải: còn Đã làm, Bỏ qua. Đã làm hoặc Bỏ qua: chỉ còn Hoàn tác.
function dlBtns(key){if(!helper())return"";const s=(DL[key]||{}).s||"",k=esc(key),b=(v,n,c)=>'<button class="sm'+(c?" pr":"")+'" data-dl="'+v+'" data-k="'+k+'">'+n+'</button>';
 return s==="xong"||s==="bo"?b("","Hoàn tác"):(s?"":b("tai","Đã tải",1))+b("xong","Đã làm",s==="tai")+b("bo","Bỏ qua")+(s?b("","Hoàn tác"):"");}
function tabs(){if(!TAB||(TAB==="xem"&&!helper()))TAB="cal";for(const t of["cal","dl","xem"]){$("#p-"+t).classList.toggle("hidden",TAB!==t);$("#tab-"+t).classList.toggle("on",TAB===t);}
 const left=(XEM||[]).filter((x)=>!XA[x.id]).length;$("#tab-xem").classList.toggle("hidden",!helper()||!XEM||!XEM.length);$("#tab-xem").textContent="Cần xem ("+left+")";}
function draw(){
 tabs();
 if(!S){$("#upd").textContent="Chưa có lịch. Mở app trên máy và bấm Quét lại.";$("#cal").innerHTML="";$("#need").innerHTML="";$("#dl").innerHTML="";return;}
 const t=new Date((S.pushedAt||S.at)*1000);
 $("#upd").textContent="Cập nhật "+t.toLocaleString("vi-VN",{timeZone:"Asia/Ho_Chi_Minh",hour:"2-digit",minute:"2-digit",day:"numeric",month:"numeric"})+" (giờ Việt Nam)";
 $("#who").innerHTML=K?(R==="owner"?"Chủ kênh":"Người tải")+' <button class="sm" id="out">Đăng xuất</button>':'<span class="mu">Chỉ xem</span>';
 $("#pend").innerHTML=owner()&&OPS.length?'<div class="note">'+OPS.length+' thay đổi đang chờ máy nhà. Máy nhà mở app là tự cập nhật.</div>':"";
 let h=["T2","T3","T4","T5","T6","T7","CN"].map((w,i)=>'<div class="wd">'+w+(i===1||i===3?" · Non":"")+'</div>').join("");
 const td=today();
 for(const x of S.days){const k=x.entries[0]?x.entries[0].t:"";x.today=x.d===td;x.past=x.d<td;
  h+='<div class="day '+x.kind+(x.past?" past":"")+(x.today?" today":"")+(x.slot?" slot":"")+(k?" k-"+k:"")+'"><div class="dh">'+wd(x.d)+" "+dm(x.d)+(x.today?" · hôm nay":"")+'</div>';
  if(!x.entries.length)h+='<div class="mu">'+esc(x.empty||"")+'</div>';
  for(const e of x.entries){h+='<div class="ce"><span class="chip t-'+e.t+'">'+esc(e.name)+'</span> '+esc(e.title)+(e.date?' <span class="mu">('+fd(e.date)+')</span>':"")+(e.st?' <span class="st">'+esc(e.st)+'</span>':"")+'</div>';
   if(e.ids&&e.ids.length)h+='<div class="lk"><a href="'+yt(e.ids[0])+'" target="_blank" rel="noopener noreferrer">Mở</a><button class="sm" data-copy="'+esc(e.ids.join(" "))+'">Chép link</button></div>';}
  if(x.planKey&&!S.yt&&!x.past)h+='<div class="lk">'+opBtns(x.planKey,x.entries[0]&&x.entries[0].title,x.d,"Đã hẹn giờ "+dm(x.d))+'</div>';
  h+='</div>';}
 $("#cal").innerHTML=h;
 const L=S.need||[];$("#cnt").textContent="Non-Talkshow "+(S.counts&&S.counts.non||0)+" · Talkshow "+(S.counts&&S.counts.talk||0)+" · xen kẽ, Non-Talkshow trước";
 $("#need").innerHTML=L.slice(0,LIM).map((it)=>{const o=opOf(it.key);return'<div class="row k-'+it.t+(o&&o.s?" pend":"")+'"><div class="d"><span class="chip t-'+it.t+'">'+(it.t==="non"?"Non-Talkshow":"Talkshow")+'</span><div>'+(it.date?fd(it.date)+(it.approx?"?":"")+" "+wd(it.date):'<span class="mu">chưa rõ ngày</span>')+'</div></div><div class="m"><div>'+esc(it.title)+'</div>'+links(it.links)+'</div><div class="x">'+opBtns(it.key,it.title,"","",it.t)+'</div></div>';}).join("")||'<div class="mu">Không còn mục nào.</div>';
 $("#more").innerHTML=L.length>LIM?'<button id="mo">Xem thêm</button>':"";
 drawDl();drawXem();}
function drawDl(){
 $("#drive").innerHTML=helper()&&DRV?'<div class="note"><b>Tải xong thì tải video lên Google Drive:</b> <a href="'+esc(DRV)+'" target="_blank" rel="noopener noreferrer"><button class="pr">Mở Google Drive để tải lên</button></a></div>':"";
 $("#co").innerHTML='<div class="note sm mu">Nút <b>Mở trong ChatOverlay</b> dán sẵn link vào tab Tải video của ChatOverlay, bạn chỉ cần bấm Tải video. Cần ChatOverlay bản 1.3.1 trở lên và đã mở app một lần trên máy này. Trình duyệt hỏi có mở ChatOverlay không thì bấm Mở (có thể tick luôn cho phép).</div>';
 const all=S.dl||[],td=today(),st=(it)=>(DL[it.key]||{}).s||"";
 const left=all.filter((it)=>!st(it)),week=left.filter((it)=>dayDiff(it.postOn,td)<=7);
 const gb=(a)=>Math.round(a.reduce((x,it)=>x+(it.gb||0),0));
 $("#tab-dl").textContent="Cần tải ("+left.length+")";
 $("#dlsum").innerHTML='Chưa tải <b>'+left.length+'</b> video, khoảng <b>'+gb(left)+' GB</b>. Đăng trong 7 ngày tới: <b>'+week.length+'</b> video, khoảng <b>'+gb(week)+' GB</b>.';
 $("#dlf").innerHTML=[["todo","Chưa tải"],["notdone","Chưa làm"],["bo","Bỏ qua"],["all","Tất cả"]].map(([k,n])=>'<button class="sm'+(F===k?" on":"")+'" data-f="'+k+'">'+n+'</button>').join("")+' <button class="sm" id="cpall">Chép link chính của mục đang hiện</button>';
 const shown=all.filter((it)=>{const s=st(it);return F==="all"||(F==="todo"?!s:F==="bo"?s==="bo":s!=="xong"&&s!=="bo");});
 $("#dl").innerHTML=shown.slice(0,DLIM).map((it)=>{const s=st(it),n=dayDiff(it.postOn,td);
  return'<div class="row k-'+it.t+(s==="xong"?" dim strike":s==="bo"?" dim":"")+'"><div class="d"><div><b>Đăng '+wd(it.postOn)+" "+dm(it.postOn)+'</b></div><div class="sm '+(n<=2&&!s?"late":"mu")+'">'+(n<=0?"hôm nay":"còn "+n+" ngày")+'</div><span class="chip t-'+it.t+'">'+esc(it.name)+'</span></div>'+
  '<div class="m"><div>'+esc(it.title)+'</div><div class="sm mu">'+(it.date?"Live "+fd(it.date):"")+(it.gb?" · khoảng "+it.gb+" GB":"")+'</div>'+links(it.links,true)+'</div>'+
  '<div class="x">'+(s?'<span class="chip s-'+s+'">'+DLN[s]+'</span>':"")+dlBtns(it.key)+'</div></div>';}).join("")||'<div class="mu">Không có video nào ở mục này.</div>';
 $("#dlmore").innerHTML=shown.length>DLIM?'<button id="dmo">Xem thêm</button>':"";
 window._dlShown=shown;}
const hm=(m)=>m?(m>=60?Math.floor(m/60)+"h"+String(m%60).padStart(2,"0"):m+" phút"):"";
const thumb=(id)=>"https://i.ytimg.com/vi/"+encodeURIComponent(id)+"/mqdefault.jpg";
function vbox(id,title,sub,extra,on){return'<div class="vb'+(on?" on":"")+'"><div class="vp" data-play="'+esc(id)+'" style="background-image:url(&quot;'+thumb(id)+'&quot;)" title="Xem ngay trên trang"><span class="pl">▶</span></div><div class="vi"><div>'+esc(title)+(sub?' <span class="mu sm">'+esc(sub)+'</span>':"")+'</div><div class="ln"><a href="'+yt(id)+'" target="_blank" rel="noopener noreferrer">Mở trên YouTube</a>'+(extra||"")+'</div></div></div>';}
const XSN={live:"Đã gửi: clip của buổi đã chọn",none:"Đã gửi: không buổi nào",unsure:"Đã gửi: chưa chắc",note:"Đã gửi mô tả"};
function xdraft(id){if(!XD[id]){const a=XA[id]||{};XD[id]={s:a.s||"",pick:new Set(a.pick||[]),note:a.note||""};}return XD[id];}
function drawXem(){const el=$("#xem");if(!el||!helper())return;if(XEM===null){el.innerHTML='<div class="mu">Không tải được danh sách. Thử tải lại trang.</div>';return;}
 if(!XEM.length){el.innerHTML='<div class="mu">Hiện không có clip nào cần xem.</div>';return;}
 // giữ nguyên ô đang gõ và video đang phát khi vẽ lại
 const playing=new Set([...el.querySelectorAll(".vp iframe")].map((f)=>f.closest(".vp").dataset.play));
 el.innerHTML=XEM.map((x)=>{const d=xdraft(x.id),a=XA[x.id],k=esc(x.id),desc=!x.cands.length;
  const head='<div class="xh"><b>Clip '+(x.date?fd(x.date):"")+'</b>'+(x.min?' <span class="mu sm">'+hm(x.min)+'</span>':"")+(a?' <span class="chip s-tai">'+(XSN[a.s]||"Đã gửi")+'</span>':"")+'</div>';
  const hint='<div class="sm">'+esc(x.hint||(desc?"Ghi lại áo màu gì, phông nền, có khung trang trí hay chữ trên màn hình không, có khách không.":"So màu áo, phông nền và khung trang trí trên màn hình giữa clip và từng buổi live. Đoạn nói chuyện thường ở cuối buổi live nhưng có khi ở giữa."))+'</div>';
  const clip='<div class="xcl">'+vbox(x.id,x.title||"Clip",x.blocked==="lives"?"(các buổi live dưới đây bị chặn ở nước chủ kênh)":"",'<button class="sm" data-copy="'+k+'">Chép link</button>')+'</div>';
  const cands=desc?"":'<div class="sm mu" style="margin-top:8px">Buổi live gợi ý: bấm <b>Là buổi này</b> ở buổi đúng (có thể chọn nhiều buổi).</div><div class="xg">'+x.cands.map((c)=>{const on=d.s==="live"&&d.pick.has(c.id);
   return vbox(c.id,c.label||c.id,hm(c.min),'<button class="sm'+(on?" pr":"")+'" data-xp="'+esc(c.id)+'" data-x="'+k+'">'+(on?"✓ Là buổi này":"Là buổi này")+'</button>',on);}).join("")+'</div>';
  const btn=(s,n)=>'<button class="big'+(d.s===s?" pr":"")+'" data-xs="'+s+'" data-x="'+k+'">'+n+'</button>';
  const ans='<div class="ans">'+(desc?"":btn("none","Không buổi nào")+btn("unsure","Chưa chắc"))+'</div><textarea data-xn="'+k+'" maxlength="500" placeholder="'+(desc?"Mô tả những gì bạn thấy (bắt buộc)":"Ghi chú thêm nếu cần, ví dụ: áo đen, đoạn nói chuyện ở phút 40")+'">'+esc(d.note)+'</textarea>'+
   '<div class="ans"><button class="big pr" data-xsend="'+k+'">'+(a?"Gửi lại":"Gửi câu trả lời")+'</button>'+(a?'<button class="sm" data-xdel="'+k+'">Xoá câu trả lời</button><span class="sm mu">gửi lúc '+new Date(a.at*1000).toLocaleString("vi-VN",{timeZone:"Asia/Ho_Chi_Minh",hour:"2-digit",minute:"2-digit",day:"numeric",month:"numeric"})+', sửa được</span>':"")+'<span class="sm" id="xm-'+k+'"></span></div>';
  return'<div class="xc'+(a?" done":"")+'" id="xc-'+k+'">'+head+clip+hint+cands+ans+'</div>';}).join("");
 for(const id of playing){const v=el.querySelector('.vp[data-play="'+CSS.escape(id)+'"]');if(v)play(v);}}
function play(v){if(v.querySelector("iframe"))return;const f=document.createElement("iframe");f.src="https://www.youtube-nocookie.com/embed/"+encodeURIComponent(v.dataset.play)+"?autoplay=1&playsinline=1&rel=0";f.allow="autoplay; encrypted-media; picture-in-picture; fullscreen";f.allowFullscreen=true;f.referrerPolicy="strict-origin-when-cross-origin";v.innerHTML="";v.appendChild(f);}
document.addEventListener("input",(ev)=>{const t=ev.target;if(t.dataset&&t.dataset.xn!==undefined)xdraft(t.dataset.xn).note=t.value;});
document.addEventListener("click",(ev)=>{const v=ev.target.closest(".vp");if(v&&v.dataset.play)play(v);});
document.addEventListener("click",async(ev)=>{const b=ev.target.closest("button");if(!b)return;
 if(b.dataset.xp){const d=xdraft(b.dataset.x);if(d.s!=="live"){d.s="live";d.pick=new Set();}if(d.pick.has(b.dataset.xp))d.pick.delete(b.dataset.xp);else d.pick.add(b.dataset.xp);if(!d.pick.size)d.s="";drawXem();return;}
 if(b.dataset.xs){const d=xdraft(b.dataset.x);d.s=d.s===b.dataset.xs?"":b.dataset.xs;d.pick=new Set();drawXem();return;}
 if(b.dataset.xsend||b.dataset.xdel){const id=b.dataset.xsend||b.dataset.xdel,d=xdraft(id),it=(XEM||[]).find((x)=>x.id===id),m=$("#xm-"+CSS.escape(id));
  let body;if(b.dataset.xdel){if(!confirm("Xoá câu trả lời cho clip này?"))return;body={id,s:""};}
  else{const s=it&&!it.cands.length?"note":d.s;if(!s){if(m)m.innerHTML='<span class="bad-t">Hãy chọn buổi live, Không buổi nào hoặc Chưa chắc.</span>';return;}
   if(s==="note"&&!d.note.trim()){if(m)m.innerHTML='<span class="bad-t">Hãy viết mô tả trước khi gửi.</span>';return;}body={id,s,pick:[...d.pick],note:d.note.trim()};}
  try{b.disabled=true;const j=await call("/api/xa",body);XA=j.xa||XA;if(body.s==="")delete XD[id];tabs();drawXem();const m2=$("#xm-"+CSS.escape(id));if(m2)m2.innerHTML='<span class="ok-t">'+(body.s?"Đã gửi.":"Đã xoá.")+'</span>';}
  catch(e){b.disabled=false;if(m)m.innerHTML='<span class="bad-t">'+esc(e.message)+'</span>';}return;}
 if(b.dataset.tab){TAB=b.dataset.tab;localStorage.setItem("pptab",TAB);draw();return;}
 if(b.dataset.f){F=b.dataset.f;localStorage.setItem("ppf2",F);drawDl();return;}
 if(b.id==="mo"){LIM+=30;draw();return;}
 if(b.id==="dmo"){DLIM+=40;drawDl();return;}
 if(b.id==="out"){if(confirm("Đăng xuất trên máy này?")){localStorage.removeItem("ppk");localStorage.removeItem("ppr");K="";R="";draw();}return;}
 if(b.id==="cpall"){const ids=(window._dlShown||[]).slice(0,DLIM).flatMap((it)=>it.links.filter((l)=>!l.alt).map((l)=>l.id));const t=ids.map(yt).join("\\n");try{await navigator.clipboard.writeText(t);b.textContent="Đã chép "+ids.length+" link";}catch{prompt("Chép link:",t);}return;}
 if(b.dataset.copy){const t=b.dataset.copy.split(" ").map(yt).join("\\n");try{await navigator.clipboard.writeText(t);b.textContent="Đã chép";}catch{prompt("Chép link:",t);}return;}
 try{b.disabled=true;
  if(b.dataset.dl!==undefined){const j=await call("/api/dl",{key:b.dataset.k,s:b.dataset.dl});DL=j.dl||DL;drawDl();return;}
  let j;if(b.dataset.cancel)j=await call("/api/op",{cancel:+b.dataset.cancel});else j=await call("/api/op",{key:b.dataset.k,s:b.dataset.op,on:b.dataset.on||"",title:b.dataset.t||""});OPS=j.ops||OPS;draw();}
 catch(e){alert(e.message);b.disabled=false;}});
// Gần thời gian thực: khi trang đang mở và có người dùng, kiểm tra 15 giây một lần; không đụng tới 10 phút thì 60 giây;
// trang ẩn thì dừng. Lịch đầy đủ chỉ tải lại khi app trên máy đẩy lịch mới.
let ACT=Date.now(),LAST=0,FAIL=0,TMR=0;
async function live(){try{const r=await fetch("/api/live",{cache:"no-store"});if(!r.ok)throw new Error(r.status);const j=await r.json();FAIL=0;LAST=Date.now();
 const st=S&&(S.pushedAt||S.at);const oc=JSON.stringify(OPS),dc=JSON.stringify(DL);OPS=j.ops||[];DL=j.dl||{};
 if(j.stamp&&j.stamp!==st){await load();return;}
 if(oc!==JSON.stringify(OPS)||dc!==JSON.stringify(DL))draw();else tick();}catch(e){FAIL++;tick();}}
function tick(){const el=$("#chk");if(el)el.textContent=LAST?" · kiểm tra "+Math.max(0,Math.round((Date.now()-LAST)/1000))+" giây trước":"";}
function sched(){clearTimeout(TMR);if(document.hidden)return;const idle=Date.now()-ACT>600000;TMR=setTimeout(async()=>{await live();sched();},FAIL?60000:idle?60000:15000);}
["click","keydown","scroll","touchstart","mousemove"].forEach((e)=>addEventListener(e,()=>{const was=Date.now()-ACT>600000;ACT=Date.now();if(was){live();sched();}},{passive:true}));
document.addEventListener("visibilitychange",()=>{if(!document.hidden){ACT=Date.now();live();sched();}});
setInterval(tick,5000);
login().then(load).then(drive).then(()=>{LAST=Date.now();sched();});
</script></body></html>`;
