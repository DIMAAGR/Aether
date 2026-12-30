#!/usr/bin/env python3
"""Build a self-contained, offline interactive HTML explorer from AET-206 profile bundles.

Zero external CDN dependencies. Includes:
- Overview & Top Consumers (strict memory taxonomy; never conflates footprint with PSS)
- Multiprocess & Multithread Timeline (T0..T10, QGK activations, Binder IPC events)
- Interactive CPU Flame Graph + expandable Call Tree (CLI, ART, angle_display)
- Interactive Allocation Flame Graph + Survivors (T8/exit) + Size Histogram
- Memory Over Time (exact Rust heap + peak + phase markers)
- Memory Ownership & Retention Graph (vmmap regions + libmalloc quarantine + heap sizes)
- Side-by-side App & Build Comparison (including instrumentation overhead)
"""
import argparse
import json
import re
from pathlib import Path

if __package__:
    from .collect import GATES, LABEL, MARKS, SAMPLE_ROWS, SERVICE_ROWS, SERVICES
else:
    from collect import GATES, LABEL, MARKS, SAMPLE_ROWS, SERVICE_ROWS, SERVICES

HTML_TEMPLATE = r"""<!DOCTYPE html>
<html lang="pt-BR">
<head>
<meta charset="utf-8">
<title>Aether AET-206 · Mapa Dinâmico de Execução e Memória</title>
<style>
:root {
  --bg: #0f1117; --bg2: #171a23; --bg3: #1f2431; --fg: #e6e9f2; --muted: #98a2b8;
  --accent: #6c8cff; --ok: #3ddc97; --warn: #f5b942; --bad: #ff6b6b; --border: #2a3040;
  --exact: #204e3b; --sampled: #1f3b5c; --est: #4e3b1f; --static: #3a2452;
}
* { box-sizing: border-box; }
body { margin: 0; font: 13px/1.45 -apple-system, BlinkMacSystemFont, "SF Pro Text", sans-serif; background: var(--bg); color: var(--fg); }
header { display: flex; flex-wrap: wrap; align-items: center; gap: 12px; padding: 12px 18px; background: var(--bg2); border-bottom: 1px solid var(--border); position: sticky; top: 0; z-index: 20; }
header h1 { font-size: 15px; margin: 0; font-weight: 600; color: #fff; }
select, input[type=search], button { background: var(--bg3); color: var(--fg); border: 1px solid var(--border); border-radius: 6px; padding: 5px 9px; font: inherit; }
button { cursor: pointer; }
button.active, button:hover { border-color: var(--accent); color: #fff; }
nav.tabs { display: flex; flex-wrap: wrap; gap: 6px; padding: 10px 18px; background: var(--bg2); border-bottom: 1px solid var(--border); }
nav.tabs button { padding: 6px 12px; border-radius: 6px; background: transparent; border: 1px solid transparent; color: var(--muted); }
nav.tabs button.active { background: var(--bg3); border-color: var(--accent); color: #fff; }
main { padding: 16px 18px; max-width: 1500px; margin: 0 auto; }
.grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(210px, 1fr)); gap: 10px; margin-bottom: 14px; }
.card { background: var(--bg2); border: 1px solid var(--border); border-radius: 8px; padding: 12px; }
.card .lbl { color: var(--muted); font-size: 11px; text-transform: uppercase; letter-spacing: .04em; display: flex; justify-content: space-between; align-items: center; gap: 6px; }
.card .val { font-size: 20px; font-weight: 600; margin-top: 4px; color: #fff; }
.card .sub { color: var(--muted); font-size: 11px; margin-top: 2px; }
.badge { display: inline-block; padding: 1px 6px; border-radius: 10px; font-size: 10px; font-weight: 600; letter-spacing: .03em; }
.b-exact { background: var(--exact); color: var(--ok); }
.b-sampled { background: var(--sampled); color: #7cc4ff; }
.b-est { background: var(--est); color: var(--warn); }
.b-static { background: var(--static); color: #c9a0ff; }
table { width: 100%; border-collapse: collapse; background: var(--bg2); border: 1px solid var(--border); border-radius: 8px; overflow: hidden; }
th, td { text-align: left; padding: 6px 9px; border-bottom: 1px solid var(--border); vertical-align: top; }
th { background: var(--bg3); color: var(--muted); font-size: 11px; text-transform: uppercase; cursor: pointer; user-select: none; position: sticky; top: 0; }
th:hover { color: #fff; }
tr:hover td { background: rgba(108,140,255,0.06); }
.num { text-align: right; font-variant-numeric: tabular-nums; white-space: nowrap; }
.mono { font-family: "SF Mono", Menlo, monospace; font-size: 11.5px; }
a { color: #8ab4ff; text-decoration: none; }
a:hover { text-decoration: underline; }
.panel { background: var(--bg2); border: 1px solid var(--border); border-radius: 8px; padding: 12px; margin-bottom: 14px; }
.panel h2 { font-size: 13px; margin: 0 0 8px 0; color: #fff; display: flex; justify-content: space-between; align-items: center; gap: 8px; }
.bar-wrap { background: var(--bg3); height: 8px; border-radius: 4px; overflow: hidden; min-width: 80px; }
.bar { height: 100%; background: var(--accent); }
.flame-box { overflow-x: auto; background: #0b0d12; border: 1px solid var(--border); border-radius: 6px; padding: 8px; }
.flame-rect { stroke: #0b0d12; stroke-width: 0.8; cursor: pointer; }
.flame-rect:hover { stroke: #fff; stroke-width: 1.4; }
.stack-item { border-left: 2px solid var(--border); margin-left: 8px; padding-left: 8px; margin-top: 3px; }
details summary { cursor: pointer; list-style: none; padding: 3px 0; }
details summary::-webkit-details-marker { display: none; }
details summary::before { content: "▸ "; color: var(--muted); }
details[open] > summary::before { content: "▾ "; color: var(--accent); }
.row-controls { display: flex; flex-wrap: wrap; gap: 8px; align-items: center; margin-bottom: 10px; }
.pill { padding: 2px 7px; border-radius: 10px; background: var(--bg3); color: var(--muted); font-size: 11px; }
.note { background: #1a2030; border-left: 3px solid var(--warn); padding: 8px 12px; border-radius: 4px; color: #dce2f0; margin-bottom: 12px; font-size: 12px; }
</style>
</head>
<body>
<header>
  <h1>Aether · AET-206 Mapa Dinâmico</h1>
  <label>App: <select id="appSel"></select></label>
  <label>Comparar: <select id="cmpSel"><option value="">(nenhum)</option></select></label>
  <label>Subsistema: <select id="subSel"><option value="">Todos</option></select></label>
  <label>Processo: <select id="procSel"><option value="">Todos</option></select></label>
  <input id="searchBox" type="search" placeholder="Filtrar função, arquivo ou tipo...">
</header>
<nav class="tabs" id="tabs">
  <button data-tab="overview" class="active">Visão Geral</button>
  <button data-tab="timeline">Timeline & Binder/QGK</button>
  <button data-tab="qgkdata">QGK Dados & Caches</button>
  <button data-tab="cpu">CPU Flame Graph</button>
  <button data-tab="alloc">Alocações & Sobreviventes</button>
  <button data-tab="memtime">Memória ao Longo do Tempo</button>
  <button data-tab="ownership">Propriedade & vmmap</button>
  <button data-tab="compare">Comparar Apps / Builds</button>
</nav>
<main id="main"></main>

<script>
const DATA = __DATA_JSON__;
const BASELINE = __BASELINE_JSON__;
const REPO = __REPO_ROOT__;

const state = {
  app: Object.keys(DATA.apps)[0] || "",
  cmp: "",
  tab: Object.values(DATA.apps)[0]?.concurrency || Object.values(DATA.apps)[0]?.spans ? "timeline" : "overview",
  sub: "",
  proc: "",
  q: "",
  cpuTarget: "cli",
  allocMetric: "alloc_bytes",
  flameZoom: null,
  sortKey: "alloc_bytes",
  sortDir: -1,
};

const fmtB = b => {
  if (b == null || isNaN(b)) return "n/d";
  if (b >= 1024**3) return (b / 1024**3).toFixed(2) + " GiB";
  if (b >= 1024**2) return (b / 1024**2).toFixed(1) + " MiB";
  if (b >= 1024) return (b / 1024).toFixed(1) + " KiB";
  return Math.round(b) + " B";
};
const fmtMiB = m => (m == null || isNaN(m)) ? "n/d" : m.toFixed(1) + " MiB";
const fmtMs = m => (m == null || isNaN(m)) ? "n/d" : m.toFixed(1) + " ms";
const esc = s => String(s ?? "").replace(/[&<>"']/g, c => ({"&":"&amp;","<":"&lt;",">":"&gt;",'"':"&quot;","'":"&#39;"}[c]));
const badge = (kind, label) => `<span class="badge b-${kind}">${label}</span>`;
const linkLoc = loc => {
  if (!loc) return "";
  const m = loc.match(/^(.+):(\d+)$/);
  if (!m) return esc(loc);
  const path = m[1].startsWith("/") ? m[1] : (REPO + "/" + m[1].replace(/^\.\//, ""));
  return `<a class="mono" href="file://${esc(path)}#L${m[2]}">${esc(m[1].split('/').slice(-2).join('/'))}:${m[2]}</a>`;
};
const colorForSub = sub => ({
  "system_profile": "#e05d44",
  "signature": "#d97706",
  "neighbors": "#f5b942",
  "package/zip": "#a855f7",
  "binder": "#38bdf8",
  "graphics/angle": "#22c55e",
  "window": "#10b981",
  "ART/worker": "#ec4899",
  "QGK/services": "#6366f1",
  "CLI/session": "#6c8cff",
  "other": "#64748b",
}[sub] || "#64748b");

function initSelectors() {
  const appSel = document.getElementById("appSel");
  const cmpSel = document.getElementById("cmpSel");
  const keys = Object.keys(DATA.apps);
  keys.forEach(k => {
    appSel.add(new Option(`${k} (${DATA.apps[k].pkg})`, k));
    cmpSel.add(new Option(`${k} (${DATA.apps[k].pkg})`, k));
  });
  appSel.value = state.app;
  const subs = ["system_profile","signature","neighbors","package/zip","binder","graphics/angle","window","ART/worker","QGK/services","CLI/session","other"];
  const subSel = document.getElementById("subSel");
  subs.forEach(s => subSel.add(new Option(s, s)));

  appSel.onchange = e => { state.app = e.target.value; state.flameZoom = null; refreshProcs(); render(); };
  cmpSel.onchange = e => { state.cmp = e.target.value; render(); };
  subSel.onchange = e => { state.sub = e.target.value; render(); };
  document.getElementById("procSel").onchange = e => { state.proc = e.target.value; render(); };
  document.getElementById("searchBox").oninput = e => { state.q = e.target.value.toLowerCase(); render(); };
  document.querySelectorAll("nav.tabs button").forEach(btn => {
    btn.classList.toggle("active", btn.dataset.tab === state.tab);
    btn.onclick = () => {
      document.querySelectorAll("nav.tabs button").forEach(b => b.classList.remove("active"));
      btn.classList.add("active");
      state.tab = btn.dataset.tab;
      state.flameZoom = null;
      render();
    };
  });
  refreshProcs();
}

function refreshProcs() {
  const ps = document.getElementById("procSel");
  ps.innerHTML = '<option value="">Todos</option>';
  const cur = DATA.apps[state.app];
  if (!cur) return;
  const seen = new Set();
  (cur.snapshots || []).forEach(s => { if (!seen.has(s.role)) { seen.add(s.role); ps.add(new Option(s.role, s.role)); } });
}

function renderFlame(folded, total, title) {
  if (!folded || !folded.length) return `<div class="note">Sem amostras para este processo.</div>`;
  const W = 1200, rowH = 18;
  // Build tree
  const root = { name: "ROOT", loc: "", val: 0, children: {}, depth: 0 };
  for (const item of folded) {
    const parts = item.stack.split(";");
    let node = root;
    node.val += item.samples;
    for (let i = 0; i < parts.length; i++) {
      const [fn, loc] = parts[i].split("|");
      const key = fn + "|" + (loc || "");
      if (!node.children[key]) node.children[key] = { name: fn, loc: loc || "", val: 0, children: {}, depth: i + 1 };
      node = node.children[key];
      node.val += item.samples;
    }
  }
  const rects = [];
  let maxDepth = 0;
  function walk(node, x0, w) {
    if (w < 1.2) return;
    maxDepth = Math.max(maxDepth, node.depth);
    const col = node.name === "ROOT" ? "#334155" : colorForSub(guessSub(node.name + " " + node.loc));
    rects.push({ x: x0, y: node.depth * rowH, w, h: rowH - 1, name: node.name, loc: node.loc, val: node.val, col });
    let cx = x0;
    const kids = Object.values(node.children).sort((a, b) => b.val - a.val);
    for (const k of kids) {
      const kw = (k.val / node.val) * w;
      walk(k, cx, kw);
      cx += kw;
    }
  }
  walk(root, 0, W);
  const H = (maxDepth + 2) * rowH;
  const q = state.q;
  const svg = `<svg width="${W}" height="${H}" viewBox="0 0 ${W} ${H}" style="font-family:SF Mono,Menlo,monospace;font-size:10px">` +
    rects.map((r, i) => {
      const hit = q && (r.name.toLowerCase().includes(q) || r.loc.toLowerCase().includes(q));
      const fill = hit ? "#fde047" : r.col;
      const tcol = hit ? "#000" : "#fff";
      const pct = root.val ? ((100 * r.val / root.val).toFixed(1) + "%") : "";
      const label = r.w > 46 ? esc(r.name.slice(0, Math.floor(r.w / 6.3))) : "";
      const isLoc = r.loc && r.loc.includes(":");
      const clickJs = isLoc ? `onclick="alert(${JSON.stringify(r.name + "\\n" + r.loc + "\\n" + r.val + " (" + pct + ")")})"` : "";
      return `<g ${clickJs}><title>${esc(r.name)} (${esc(r.loc)}) — ${r.val.toLocaleString()} amostras (${pct})</title>` +
             `<rect class="flame-rect" x="${r.x.toFixed(1)}" y="${r.y}" width="${r.w.toFixed(1)}" height="${r.h}" fill="${fill}" rx="1"/>` +
             (label ? `<text x="${(r.x + 3).toFixed(1)}" y="${r.y + 12}" fill="${tcol}" pointer-events="none">${label}</text>` : "") +
             `</g>`;
    }).join("") + `</svg>`;
  return `<div class="panel"><h2>${esc(title)} ${badge("sampled", "SAMPLED 1ms")}</h2><div class="flame-box">${svg}</div></div>`;
}

function guessSub(s) {
  s = (s || "").toLowerCase();
  if (s.includes("system_profile") || s.includes("platform_apk") || s.includes("installation_image")) return "system_profile";
  if (s.includes("signature") || s.includes("verify_")) return "signature";
  if (s.includes("neighbor") || s.includes("visible_packages") || s.includes("owner_of")) return "neighbors";
  if (s.includes("package") || s.includes("zip") || s.includes("manifest") || s.includes("miniz") || s.includes("sha2")) return "package/zip";
  if (s.includes("binder") || s.includes("servicemanager") || s.includes("parcel")) return "binder";
  if (s.includes("angle") || s.includes("egl") || s.includes("gles") || s.includes("metal") || s.includes("surface") || s.includes("graphics")) return "graphics/angle";
  if (s.includes("window") || s.includes("appkit")) return "window";
  if (s.includes("art") || s.includes("worker") || s.includes("bionic")) return "ART/worker";
  if (s.includes("direct_domain") || s.includes("binder_services") || s.includes("volume") || s.includes("snapshot") || s.includes("apex")) return "QGK/services";
  if (s.includes("regime") || s.includes("visual") || s.includes("container") || s.includes("startup")) return "CLI/session";
  return "other";
}

function renderOverview(d) {
  const b = d.baseline || {}, i = d.instrumented || {}, al = d.alloc || {}, ex = al.exit || {};
  const cliSnap = (d.snapshots || []).find(s => s.role === "aether (CLI)");
  const emp = cliSnap?.vmmap?.malloc_large_empty || {};
  const procs = (b.procs || []);
  const cliP = procs.find(p => p.role.includes("CLI"));
  const artP = procs.find(p => p.role.includes("(app)"));
  const angP = procs.find(p => p.role.includes("angle"));
  const winP = procs.find(p => p.role.includes("window"));
  const otherIdle = procs.filter(p => ![cliP, artP, angP, winP].includes(p)).reduce((a, p) => a + p.idle_mib, 0);

  let html = `<div class="note">
    <strong>Separação rigorosa de métricas:</strong> Footprint agregado não é PSS. Memória compartilhada estimada (${fmtMiB(b.shared_idle_mib)}) nunca é subtraída arbitrariamente. <code>Malloc Large (empty)</code> é memória retida pela quarentena de <code>libmalloc</code> (dirty/swapped recuperável pelo sistema sob pressão ou <code>madvise</code>, não é alocação Rust viva).
    ${d.concurrency ? "Abertura com observador externo" : "Baseline uninstrumentada"}: <strong>${esc(b.build || "n/d")}</strong> · Perfilada: <strong>${esc(i.build || "n/d")}</strong> · Overhead da instrumentação: <strong>${d.overhead_ms != null ? (d.overhead_ms >= 0 ? "+" : "") + fmtMs(d.overhead_ms) : "n/d"}</strong>.
  </div>`;
  html += `<div class="grid">
    <div class="card"><div class="lbl">T0 → T8 (baseline) ${badge("exact","EXACT")}</div><div class="val">${fmtMs(b.startup_ms)}</div><div class="sub">shutdown ${fmtMs(b.shutdown_ms)} · pressão ${esc(b.pressure || "?")}</div></div>
    <div class="card"><div class="lbl">Footprint pico árvore ${badge("sampled","SAMPLED 100ms")}</div><div class="val">${fmtMiB(b.peak_mib)}</div><div class="sub">${b.peak_procs || "?"} procs · ${b.peak_threads || "?"} threads</div></div>
    <div class="card"><div class="lbl">Footprint repouso 10 s ${badge("sampled","SAMPLED")}</div><div class="val">${fmtMiB(b.idle_mib)}</div><div class="sub">${b.idle_procs || "?"} procs · ${b.idle_threads || "?"} threads · meta PSS ≤ 100 MB</div></div>
    <div class="card"><div class="lbl">CLI repouso / pico ${badge("sampled","SAMPLED")}</div><div class="val">${fmtMiB(cliP?.idle_mib)} / ${fmtMiB(cliP?.peak_mib)}</div><div class="sub">Rust heap vivo final: ${fmtB(ex.live_bytes)} · pico: ${fmtB(ex.peak_live_bytes)}</div></div>
    <div class="card"><div class="lbl">ART app / angle / window ${badge("sampled","SAMPLED")}</div><div class="val">${fmtMiB(artP?.idle_mib)}</div><div class="sub">angle ${fmtMiB(angP?.idle_mib)} (pico ${fmtMiB(angP?.peak_mib)}) · window ${fmtMiB(winP?.idle_mib)}</div></div>
    <div class="card"><div class="lbl">Quarentena libmalloc CLI ${badge("est","ESTIMATED")}</div><div class="val">${fmtB(emp.dirty)}</div><div class="sub">swapped ${fmtB(emp.swapped)} · virtual ${fmtB(emp.virtual)} (${emp.count || 0} regiões)</div></div>
    <div class="card"><div class="lbl">Compartilhada estimada ${badge("est","ESTIMATED")}</div><div class="val">${fmtMiB(b.shared_idle_mib)}</div><div class="sub">PROC_PIDREGIONINFO (não subtraída)</div></div>
    <div class="card"><div class="lbl">Outros processos (QGK) ${badge("sampled","SAMPLED")}</div><div class="val">${fmtMiB(otherIdle)}</div><div class="sub">servicemanager + allocator + vold + check-policy</div></div>
  </div>`;

  // Phase breakdown bar
  const ph = b.phases_ms || {};
  const phNames = OPENING_PHASES;
  const totalPh = phNames.reduce((a, [k]) => a + (ph[k] || 0), 0) || 1;
  html += `<div class="panel"><h2>Caminho Crítico T0→T8 (fases não sobrepostas) ${badge("exact","EXACT CLOCK_UPTIME_RAW")}</h2><table><tr><th>Fase</th><th class="num">ms</th><th class="num">%</th><th>Proporção</th></tr>` +
    phNames.map(([k, lbl]) => `<tr><td>${lbl}</td><td class="num mono">${fmtMs(ph[k])}</td><td class="num mono">${((ph[k]||0)/totalPh*100).toFixed(1)}%</td><td><div class="bar-wrap"><div class="bar" style="width:${((ph[k]||0)/totalPh*100).toFixed(1)}%"></div></div></td></tr>`).join("") +
    `</table></div>`;

  // Per-process table
  html += `<div class="panel"><h2>Todos os Processos em Execução e Repouso ${badge("sampled","SAMPLED")}</h2><table><tr><th>PID</th><th>Papel</th><th class="num">Pico (MiB)</th><th class="num">No Pico Geral</th><th class="num">Repouso (MiB)</th><th class="num">RSS Repouso</th><th class="num">Threads</th><th class="num">FDs</th></tr>` +
    procs.filter(p => !state.proc || p.role.includes(state.proc) || state.proc.includes(p.role)).map(p =>
      `<tr><td class="mono">${p.pid}</td><td>${esc(p.role)}</td><td class="num mono">${fmtMiB(p.peak_mib)}</td><td class="num mono">${fmtMiB(p.at_total_peak_mib)}</td><td class="num mono">${fmtMiB(p.idle_mib)}</td><td class="num mono">${fmtMiB(p.rss_idle_mib)}</td><td class="num mono">${p.threads_peak}/${p.threads_idle}</td><td class="num mono">${p.fds_peak}/${p.fds_idle}</td></tr>`
    ).join("") + `</table></div>`;

  // GitNexus static note
  if (DATA.static_gitnexus) {
    html += `<div class="panel"><h2>Arestas Estáticas (GitNexus) ${badge("static","STATIC")}</h2><div class="mono" style="white-space:pre-wrap;color:var(--muted)">${esc(DATA.static_gitnexus)}</div></div>`;
  }
  return html;
}

const OPENING_PHASES = [
  ["prep","Preparação","#e05d44"], ["svcs","Serviços→Spawn","#6366f1"],
  ["spawn","Spawn","#818cf8"], ["art","ART→Attach","#ec4899"],
  ["attach","Attach","#d946ef"], ["finA","Bind→finishAttach","#f5b942"],
  ["fin2act","fin→Act","#f97316"], ["a2fr","Activity→Frame","#22c55e"],
  ["f2mt","Frame→Metal","#10b981"]
];

function openingChart(base) {
  // Compare in the original bench unit. Decimal milliseconds can accumulate
  // rounding error. Legacy records may lack valid/rc but still need a total.
  const unavailable = "Fases indisponíveis";
  if (!base?.phases_ms || (base.valid !== undefined && base.valid !== true) ||
      (base.rc !== undefined && base.rc !== 0)) return unavailable;
  const ns = ms => {
    if (!Number.isFinite(ms)) return null;
    const value = Math.round(ms * 1e6);
    return Number.isSafeInteger(value) && value >= 0 && value / 1e6 === ms ? value : null;
  };
  const total = ns(base.startup_ms);
  if (!total) return unavailable;
  const rows = [];
  let elapsed = 0;
  for (const [key, lbl, col] of OPENING_PHASES) {
    const duration = ns(base.phases_ms[key]);
    if (duration == null) return unavailable;
    rows.push({lbl, col, start: elapsed / 1e6, dur: duration / 1e6});
    elapsed += duration;
  }
  if (elapsed !== total) return unavailable;
  const W = 1050, scale = (W - 230 - 110) / (total / 1e6);
  return `<svg width="${W}" height="${rows.length * 28 + 30}" viewBox="0 0 ${W} ${rows.length * 28 + 30}" style="font-size:11px">` +
    rows.map((r, idx) => {
      const x = 230 + r.start * scale;
      const w = r.dur * scale;
      return `<text x="6" y="${idx * 28 + 20}" fill="#dce2f0">${esc(r.lbl)}</text>` +
             `<rect x="${x.toFixed(1)}" y="${idx * 28 + 8}" width="${w.toFixed(1)}" height="16" rx="3" fill="${r.col}"><title>${esc(r.lbl)}: ${fmtMs(r.start)} → ${fmtMs(r.start+r.dur)} (${fmtMs(r.dur)})</title></rect>` +
             `<text x="${(x + w + 4).toFixed(1)}" y="${idx * 28 + 20}" fill="#98a2b8" font-family="SF Mono,Menlo,monospace">${fmtMs(r.dur)}</text>`;
    }).join("") + `</svg>`;
}

function concurrencyChart(trace) {
  if (!trace || !Number.isSafeInteger(trace.duration) || trace.duration <= 0) return "";
  const lanes = new Map();
  const x = ns => 146 + 960 * ns / trace.duration;
  const stamp = ns => (ns / 1e6).toFixed(2) + " ms";
  function mark(label, a, b, color, note) {
    if (!lanes.has(label)) lanes.set(label, []);
    lanes.get(label).push(`<rect x="${x(a)}" y="2" width="${Math.max(1, x(b)-x(a))}" height="12" fill="${color}"><title>${esc(label)} · ${stamp(a)} · ${esc(note)}</title></rect>`);
  }
  const states = ["", "executável", "parada", "espera", "ininterruptível", "suspensa"];
  const colors = ["", "#54d3ad", "#db8c79", "#799bd7", "#fac363", "#b892eb"];
  for (const [time, tree] of trace.samples) {
    for (const [pid, threads] of tree) {
      const label = "PID " + pid;
      mark(label, time, time, "#dae5ef", threads.filter(Boolean).length + " threads");
      threads.forEach((s, i) => {
        if (states[s]) mark(label + " · T" + (i+1), time, time, colors[s], states[s]);
      });
    }
  }
  for (const [a,b,id,busy,total] of trace.cores) {
    const percent = Math.round(100 * busy / total);
    mark("CPU " + id + " · host", a, b, "hsl(166,55%," + (15 + percent * .48) + "%)",
         percent + "% ocupado até " + stamp(b));
  }
  for (const [a,b,deltas] of trace.cpu || []) {
    const used = deltas.reduce((sum, [,ns]) => sum + ns, 0);
    const load = used / (b-a);
    const note = deltas.map(([pid,ns]) => "PID " + pid + " · " + stamp(ns)).join(" / ");
    mark("CPU · árvore", a, b, load > 1 ? "#f7bd5b" : "#5489bc",
         load.toFixed(2) + "× · " + note);
  }
  const rows = Array.from(lanes).sort(([a],[b]) => a.localeCompare(b, "en", {numeric:true}));
  const h = rows.length*18 + 30;
  return `<div class="panel"><h2>Aether Traces · T0 → T8 · ${stamp(trace.duration)}</h2>
    <p>Máximos amostrados · ${esc(String(trace.processes))} processos · ${esc(String(trace.threads))} threads · ${trace.samples.length} leituras</p>
    <p>CPU do host inteiro por núcleo · claro indica mais ocupação. Sem atribuição de núcleo ao Aether.</p>
    ${trace.cpu?.length ? "<p>CPU da árvore · tempo de CPU dos processos comuns a duas leituras dividido pelo intervalo que contém ambas. Dourado indica mais de um núcleo equivalente. Passe o cursor para ver os tempos por PID.</p>" : ""}
    <p>${states.slice(1).map((s,i)=>'<span style="color:'+colors[i+1]+'">● '+s+'</span>').join(" · ")}.
    Pontos indicam amostras. T é um identificador local reutilizável. Espaços sem dados não comprovam ociosidade.
    Estado executável não comprova uso simultâneo de CPU. Motivo da espera indisponível.</p>
    <div class="flame-box"><svg width="1120" height="${h}" fill="#cbd5e1" font-size="12">
    ${Array.from({length:6},(_,i)=>`<text x="${146+i*192}" y="14" text-anchor="${i===5?'end':'start'}">${stamp(trace.duration*i/5)}</text>`).join("")}
    ${rows.map(([label,marks],i)=>`<g transform="translate(0,${24+18*i})"><text y="13">${esc(label)}</text>${marks.join("")}</g>`).join("")}
    </svg></div></div>`;
}

function spanChart(graph) {
  const number = n => n == null ? "n/d" : esc(n) + " ns";
  const scale = 800 / Math.max(graph.duration, 1);
  const groups = new Map();
  for (const row of graph.rows) {
    const key = row.module + " · " + row.name + " · " + row.line;
    groups.set(key, (groups.get(key) || 0) + 1);
  }
  const rows = graph.rows.filter(r => !state.q ||
    [r.module, r.name, "T"+r.thread, "#"+r.span].join(" ").toLowerCase().includes(state.q))
    .sort((a,b) => a.thread.localeCompare(b.thread,"en",{numeric:true}) || a.offset-b.offset);
  const links = new Set(rows.map(r=>r.span));
  const body = rows.map(r => {
    const key = r.module + " · " + r.name + " · " + r.line;
    const parent = r.parent == null ? "—" : links.has(r.parent)
      ? `<a href="#span-${esc(r.parent)}">#${esc(r.parent)}</a>` : "#" + esc(r.parent) + " · ausente";
    return `<tr id="span-${esc(r.span)}"><td>T${esc(r.thread)}</td><td>#${esc(r.span)}</td><td>${parent}</td>
      <td>${esc(key)} · ${groups.get(key)} chamadas</td>
      <td><svg width="805" height="15"><rect x="${r.offset*scale}" y="1" height="13"
        width="${Math.max(1, r.inclusive_ns*scale)}" fill="${r.outcome==="Error" || r.outcome==="Panicked" ? "#ff856e" : "#58ccbe"}">
        <title>+${number(r.offset)} · ${esc(r.outcome)}</title></rect></svg></td>
      <td>${number(r.inclusive_ns)}</td><td>${number(r.exclusive_ns)}</td>
      <td>${number(r.critical_ns)}</td>
      <td>${number(r.cpu_ns)}</td><td>${number(r.wait_ns)}</td>
      <td>${esc(r.allocations ?? "n/d")}</td><td>${esc(r.bytes)}</td></tr>`;
  }).join("");
  return `<div class="panel"><h2>Aether Traces · PID ${esc(graph.pid)} · ${number(graph.duration)}</h2>
    <p>${graph.partial ? "Captura parcial" : "Captura fechada"} · ${rows.length} de ${graph.rows.length} eventos.
    Contagens por ponto registrado. A origem é o primeiro evento da captura. O pai registra chamada ou transferência.
    A sobreposição indica duração simultânea. Não determina execução em núcleos distintos nem caminho crítico.</p>
    <div class="flame-box"><table><tr><th>Thread</th><th>Evento</th><th>Pai</th><th>Local</th><th>Tempo desde a origem</th>
    <th>Inclusivo</th><th>Exclusivo</th><th>Estimativa temporal</th><th>CPU</th><th>Espera</th><th>Alocações</th><th>Bytes</th></tr>${body}</table></div></div>`;
}

function renderTimeline(d) {
  if (d.spans) return spanChart(d.spans);
  const svg = openingChart(d.baseline);
  const bq = d.binder_qgk || {};
  const evs = (bq.binder_events || []).filter(e => !state.q || JSON.stringify(e).toLowerCase().includes(state.q));
  const binderTime = ms => ms == null ? "n/d" : ms.toFixed(3) + " ms";
  const offers = bq.regime?.facade_offers || [];
  const source = (name, shown, sampled) => {
    const meta = bq.sources?.[name];
    const info = meta ? [meta.status, meta.truncated ? "corte" : "", meta.invalid + " inválidos",
                         meta.omitted + " omitidos na leitura"].filter(Boolean).join(" · ") : "legado sem cobertura";
    return badge("sampled", "Amostra") + " " + esc(name) + " · " + shown +
           " exibidos de " + sampled + " retidos · " + esc(info);
  };
  let html = `<div class="panel"><h2>Fases da abertura de referência</h2><div class="flame-box">${svg}</div></div>`;
  html += concurrencyChart(d.concurrency);
  html += '<div class="panel"><h2>Ofertas declaradas · ' + source("regime.json", offers.length, offers.length) +
          '</h2>' + offers.map(o => '<span class="pill">' + esc(o) + '</span>').join(" ") + '</div>';
  html += '<div class="panel"><h2>Primeiro uso Binder · ' + source("authority.stderr", evs.length, bq.binder_events?.length || 0) +
          '</h2><table><tr><th>Desde início do observador (ms)</th><th>Tipo</th><th>PID</th><th>Papel</th><th>Serviço</th><th>Código</th><th>Desde oferta (ms)</th></tr>' +
          evs.map(e => '<tr>' + [binderTime(e.t_ms),e.kind,e.pid,e.role,e.name,e.code,binderTime(e.since_offer_ms)].map(v => '<td>' + esc(v) + '</td>').join("") + '</tr>').join("") + '</table></div>';
  const marks = (bq.activations || []).filter(e => !state.q || [e.event,e.gate,e.monotonic_ns].join(" ").toLowerCase().includes(state.q));
  html += '<div class="panel"><h2>Marcas da abertura instrumentada · ' + source("activation.jsonl", marks.length, bq.activations?.length || 0) +
          '</h2><p>Ordem do arquivo. Os tempos não estão alinhados ao Binder. Uma marca não comprova posse.</p>' +
          '<table><tr><th>monotonic_ns</th><th>Evento declarado</th><th>Gate declarado</th></tr>' +
          marks.map(e => '<tr><td>' + esc(e.monotonic_ns) + '</td><td>' + esc(e.event) + '</td><td>' + esc(e.gate) + '</td></tr>').join("") + '</table></div>';
  const sf = (bq.service_log_tail || []).filter(l => !state.q || l.includes(state.q));
  html += '<div class="panel"><h2>Categorias de serviço · ' + source("stderr", sf.length, bq.service_log_tail?.length || 0) +
          '</h2><pre>' + esc(sf.join("\n")) + '</pre></div>';
  return html;
}

function renderCpu(d) {
  const src = state.cpuTarget === "art" ? d.cpu_art : state.cpuTarget === "angle" ? d.cpu_angle : d.cpu_cli;
  let html = `<div class="row-controls">
    <button class="${state.cpuTarget==='cli'?'active':''}" onclick="state.cpuTarget='cli';render()">aether (CLI)</button>
    <button class="${state.cpuTarget==='art'?'active':''}" onclick="state.cpuTarget='art';render()">aether (app/ART)</button>
    <button class="${state.cpuTarget==='angle'?'active':''}" onclick="state.cpuTarget='angle';render()">angle_display</button>
    <span class="pill">Amostras totais: ${src?.total_samples || 0}</span>
  </div>`;
  html += renderFlame(src?.folded || [], src?.total_samples || 0, `CPU Flame Graph — ${state.cpuTarget}`);
  const rows = (src?.top_self || []).filter(r => (!state.sub || r.subsystem === state.sub) && (!state.q || (r.fn + " " + r.loc).toLowerCase().includes(state.q)));
  html += `<div class="panel"><h2>Top Funções por Tempo Próprio (Self Samples, 1 ms) ${badge("sampled","SAMPLED")}</h2><table><tr><th>Função</th><th>Subsistema</th><th>Local</th><th class="num">Self</th><th class="num">%</th></tr>` +
    rows.map(r => `<tr><td class="mono">${esc(r.fn)}</td><td><span class="pill" style="border-left:3px solid ${colorForSub(r.subsystem)}">${esc(r.subsystem)}</span></td><td>${linkLoc(r.loc)}</td><td class="num mono">${r.self_samples}</td><td class="num mono">${src?.total_samples ? (100*r.self_samples/src.total_samples).toFixed(2)+'%' : ''}</td></tr>`).join("") +
    `</table></div>`;
  return html;
}

function renderAlloc(d) {
  const al = d.alloc || {}, ex = al.exit || {};
  const stacks = (al.top_alloc_stacks || [])
    .filter(s => (!state.sub || s.subsystem === state.sub) && (!state.q || JSON.stringify(s).toLowerCase().includes(state.q)))
    .sort((a, b) => ((b[state.allocMetric] || 0) - (a[state.allocMetric] || 0)));

  let html = `<div class="note">
    <strong>Escopo exato:</strong> <code>alloc-profile</code> intercepta todas as chamadas ao alocador Rust <code>System</code> na CLI (sem alterar semântica). Contadores globais e histograma cobrem 100% dos tamanhos. Pilhas (<code>atos</code> com <code>line-tables-only</code>) cobrem alocações ≥ <strong>${fmtB(al.meta?.bt_min)}</strong>. Descartadas: allocs=${ex.dropped_allocs || 0}, stacks=${ex.dropped_stacks || 0}.
  </div>`;
  html += `<div class="grid">
    <div class="card"><div class="lbl">Total alocado ${badge("exact","EXACT")}</div><div class="val">${fmtB(ex.total_alloc_bytes)}</div><div class="sub">${(ex.total_alloc_count||0).toLocaleString()} alocações</div></div>
    <div class="card"><div class="lbl">Total liberado ${badge("exact","EXACT")}</div><div class="val">${fmtB(ex.total_free_bytes)}</div><div class="sub">${(ex.total_free_count||0).toLocaleString()} liberações</div></div>
    <div class="card"><div class="lbl">Pico vivo (heap Rust) ${badge("exact","EXACT")}</div><div class="val">${fmtB(ex.peak_live_bytes)}</div><div class="sub">vivos ao sair: ${fmtB(ex.live_bytes)} (${ex.live_count||0} blocos)</div></div>
    <div class="card"><div class="lbl">Sobreviventes ≥ bt_min ${badge("exact","EXACT")}</div><div class="val">${fmtB(al.survivor_total_bytes)}</div><div class="sub">${al.survivor_total_count || 0} blocos no encerramento</div></div>
  </div>`;

  // Size histogram
  const bk = al.buckets || [];
  const maxBk = Math.max(1, ...bk.map(b => b.ab || 0));
  html += `<div class="panel"><h2>Histograma Exato por Tamanho de Alocação ${badge("exact","EXACT")}</h2><table><tr><th>Faixa</th><th class="num">Alocado</th><th class="num">Contagem</th><th class="num">Pico Vivo</th><th class="num">Vivo ao Sair</th><th>Distribuição</th></tr>` +
    bk.map(b => `<tr><td class="mono">${b.label}</td><td class="num mono">${fmtB(b.ab)}</td><td class="num mono">${(b.ac||0).toLocaleString()}</td><td class="num mono">${fmtB(b.pb)}</td><td class="num mono">${fmtB(b.lb)}</td><td><div class="bar-wrap"><div class="bar" style="width:${(b.ab/maxBk*100).toFixed(1)}%"></div></div></td></tr>`).join("") +
    `</table></div>`;

  html += `<div class="row-controls">
    Ordenar pilhas por:
    ${[["alloc_bytes","Alocado"],["peak_bytes","Pico"],["live_bytes_end","Retido fim"],["survivor_bytes","Sobreviventes"],["alloc_count","Nº chamadas"]].map(([k,l]) =>
      `<button class="${state.allocMetric===k?'active':''}" onclick="state.allocMetric='${k}';render()">${l}</button>`).join("")}
  </div>`;

  // Allocation flame graph (reversed frames: root -> alloc site)
  const allocFolded = stacks
    .filter(s => (s[state.allocMetric] || 0) > 0)
    .map(s => ({
      stack: s.frames.slice().reverse().map(f => `${f.fn}|${f.loc}`).join(";"),
      samples: s[state.allocMetric] || 0,
    }));
  if (allocFolded.length) {
    html += renderFlame(allocFolded, allocFolded.reduce((a,b)=>a+b.samples,0), `Allocation Flame Graph (${state.allocMetric})`).replace('SAMPLED 1ms', 'EXACT >= bt_min').replace('b-sampled', 'b-exact').replace(/amostras/g, 'bytes');
  }

  // Expandable stack tree
  html += `<div class="panel"><h2>Pilhas de Alocação (expansíveis, resolvidas via atos) ${badge("exact","EXACT >= bt_min")}</h2>` +
    stacks.slice(0, 60).map(s => `<details class="stack-item" style="border-left-color:${colorForSub(s.subsystem)}">
      <summary>
        <span class="pill">${esc(s.subsystem)}</span>
        <strong class="mono">${esc(s.top_fn)}</strong> ${linkLoc(s.top_loc)}
        · alocado <strong class="mono">${fmtB(s.alloc_bytes)}</strong> (${s.alloc_count}×)
        · liberado <span class="mono">${fmtB(s.free_bytes)}</span>
        · pico <span class="mono">${fmtB(s.peak_bytes)}</span>
        · retido <span class="mono" style="color:${s.survivor_bytes>0?'var(--warn)':'var(--ok)'}">${fmtB(s.survivor_bytes)}</span>
      </summary>
      <div style="padding:4px 0 6px 14px">${s.frames.map((fr, idx) => `<div class="mono" style="color:var(--muted)">#${idx} ${esc(fr.fn)} ${linkLoc(fr.loc)}</div>`).join("")}</div>
    </details>`).join("") + `</div>`;
  return html;
}

function renderMemTime(d) {
  const samples = d.alloc?.samples || [];
  if (!samples.length) return `<div class="note">Sem série temporal de alocações para este app.</div>`;
  const W = 1100, H = 300, padL = 74, padB = 34, padT = 18, padR = 18;
  const maxT = Math.max(...samples.map(s => s.t_ms), d.baseline?.startup_ms || 1, 1);
  const maxM = Math.max(...samples.map(s => s.peak), 1);
  const x = t => padL + (t / maxT) * (W - padL - padR);
  const y = m => padT + (1 - m / maxM) * (H - padT - padB);
  const line = key => samples.map((s, i) => `${i===0?'M':'L'}${x(s.t_ms).toFixed(1)},${y(s[key]).toFixed(1)}`).join(" ");
  const t8 = d.instrumented?.startup_ms || d.baseline?.startup_ms || 0;
  const svg = `<svg width="${W}" height="${H}" viewBox="0 0 ${W} ${H}" style="font-family:SF Mono,Menlo,monospace;font-size:10px">
    <line x1="${padL}" y1="${padT}" x2="${padL}" y2="${H-padB}" stroke="#334155"/>
    <line x1="${padL}" y1="${H-padB}" x2="${W-padR}" y2="${H-padB}" stroke="#334155"/>
    <text x="6" y="${padT+8}" fill="#98a2b8">${fmtB(maxM)}</text>
    <text x="6" y="${H-padB}" fill="#98a2b8">0 B</text>
    <text x="${padL}" y="${H-10}" fill="#98a2b8">0 ms</text>
    <text x="${W-90}" y="${H-10}" fill="#98a2b8">${fmtMs(maxT)}</text>
    ${t8 ? `<line x1="${x(t8).toFixed(1)}" y1="${padT}" x2="${x(t8).toFixed(1)}" y2="${H-padB}" stroke="#3ddc97" stroke-dasharray="4,3"/><text x="${(x(t8)+4).toFixed(1)}" y="${padT+12}" fill="#3ddc97">T8 ${fmtMs(t8)}</text>` : ""}
    <path d="${line('peak')}" fill="none" stroke="#ff6b6b" stroke-width="1.5" opacity="0.7"/>
    <path d="${line('live')}" fill="none" stroke="#6c8cff" stroke-width="2"/>
  </svg>`;
  return `<div class="panel"><h2>Heap Rust Vivo (azul) e Pico (vermelho) ao Longo do Tempo ${badge("exact","EXACT alloc-profile")}</h2><div class="flame-box">${svg}</div></div>`;
}

function renderOwnership(d) {
  const snaps = (d.snapshots || []).filter(s => !state.proc || s.role === state.proc);
  let html = `<div class="note">
    Regiões reais de memória virtual, residente, dirty, swapped e quarentena <code>Malloc Large (empty)</code> obtidas via <code>vmmap -wide -summary</code> e <code>heap -s</code> durante o repouso.
  </div>`;
  html += `<div class="panel"><h2>${esc(d.app)} · Mapa de Propriedade e Retenção ${badge("static","STATIC")} / ${badge("sampled","vmmap/heap")}</h2>
    <table><tr><th>Estrutura / Buffer</th><th>Localização</th><th>Dono</th><th>Liberação esperada</th><th>Retenção real / Achado</th></tr>
      <tr><td class="mono">Vec&lt;u8&gt; base.apk</td><td>heap (Malloc Large)</td><td class="mono">visual::open → regime::quickcore</td><td>Após parsing inicial</td><td>Em 0.22.16+155 ficava vivo até fim da sessão (47.6 MiB VLC, 15.1 MiB Uptodown, 103.6 MiB microG). Em 0.22.17+156 libera com drop(bytes).</td></tr>
      <tr><td class="mono">Vec&lt;u8&gt; platform_apk (34 MiB)</td><td>heap (doubled 64 MiB)</td><td class="mono">system_profile::platform_manifest</td><td>Fim da função</td><td>Em 0.22.16+155 relia + sha256 a cada permissions() (11–20×) e dobrava até 64 MiB. Em 0.22.17+156 OnceLock + with_capacity.</td></tr>
      <tr><td class="mono">Vec&lt;ImageApk&gt; (13 APKs, ~120 MiB)</td><td>heap (Malloc Large)</td><td class="mono">system_profile::installation_image</td><td>Só instalador</td><td>Em 0.22.16+155 relia 13 APKs em cada installed()/provider()/service() (153 regiões Malloc Large empty, 1.9 GiB virt, 683.6 MiB dirty+swapped no Uptodown!). Em 0.22.17+156 cache OnceLock só dos nomes (&lt;1 KiB).</td></tr>
      <tr><td class="mono">Vec&lt;u8&gt; APKs vizinhos (150.9 MiB)</td><td>heap (Malloc Large)</td><td class="mono">neighbors::Shared::app</td><td>Após manifest + signer</td><td>Lidos 1× por pacote visível; descartados após parsing, porém podem cair na quarentena libmalloc.</td></tr>
      <tr><td class="mono">Arc&lt;Known&gt; (metadados)</td><td>heap (pequeno)</td><td class="mono">neighbors::State.known</td><td>Fim da sessão</td><td>Pequeno (~KiB por app), sem bytes do APK.</td></tr>
      <tr><td class="mono">ANGLE shaders / Metal buffers</td><td>IOSurface / Metal / Malloc</td><td class="mono">angle_display</td><td>Fim da janela</td><td>Iniciado em todo app visual (141–182 MiB pico, 49–101 MiB repouso).</td></tr>
      <tr><td class="mono">aether-window / AppKit</td><td>heap / CG / Metal</td><td class="mono">aether-window</td><td>Fechamento da janela</td><td>41–75 MiB pico, ~41 MiB repouso.</td></tr>
      <tr><td class="mono">ART heap / boot image / DEX</td><td>anon RW + file mmap RX</td><td class="mono">aether (app/ART)</td><td>Fim do processo app</td><td>83–303 MiB repouso conforme complexidade do app.</td></tr>
    </table></div>`;
  for (const s of snaps) {
    const vm = s.vmmap || {}, hp = s.heap || {}, z = hp.zone || {};
    html += `<div class="panel"><h2>${esc(s.role)} (PID ${s.pid}) · footprint ${fmtB(vm.footprint_bytes)} / pico ${fmtB(vm.footprint_peak_bytes)} ${badge("sampled","vmmap/heap")}</h2>
      <div class="row-controls">
        <span class="pill">Heap vivo: ${fmtB(z.allocated)} (${hp.nodes||0} blocos)</span>
        <span class="pill">Frag: ${esc(z.frag_pct || "n/d")} (${fmtB(z.frag)})</span>
        <span class="pill">Malloc Large (empty): dirty ${fmtB(vm.malloc_large_empty?.dirty)} · swapped ${fmtB(vm.malloc_large_empty?.swapped)} · ${vm.malloc_large_empty?.count || 0} regiões</span>
      </div>
      <table><tr><th>Tipo de Região</th><th class="num">Virtual</th><th class="num">Residente</th><th class="num">Dirty</th><th class="num">Swapped</th><th class="num">Reclaimable</th><th class="num">Count</th></tr>` +
      (vm.regions || []).filter(r => r.dirty > 0 || r.swapped > 0 || r.reclaimable > 0 || r.type.includes("Malloc")).sort((a,b)=>(b.dirty+b.swapped)-(a.dirty+a.swapped)).map(r =>
        `<tr><td class="mono">${esc(r.type)}</td><td class="num mono">${fmtB(r.virtual)}</td><td class="num mono">${fmtB(r.resident)}</td><td class="num mono">${fmtB(r.dirty)}</td><td class="num mono">${fmtB(r.swapped)}</td><td class="num mono">${fmtB(r.reclaimable)}</td><td class="num mono">${r.count}</td></tr>`
      ).join("") + `</table>
      <div style="margin-top:6px;color:var(--muted)" class="mono">Top tamanhos vivos (heap -s): ${(hp.top_sizes||[]).map(t=>`${t.size}[${t.count}]`).join(" ")}</div>
    </div>`;
  }
  return html;
}

function renderQgkData(d) {
  const stacks = d.alloc?.top_alloc_stacks || [];
  const baseApp = BASELINE?.apps?.[d.app] || null;
  const baseStacks = baseApp?.alloc?.top_alloc_stacks || [];
  const dupRules = [
    ["ZipArchive::read", "Descompressão/leitura ZIP"],
    ["read_versioned_object", "Leitura de arquivo versionado"],
    ["read_object", "Leitura integral de objeto/APK"],
    ["visit_reviewed_packages", "Varredura de APKs da imagem"],
    ["platform_apk", "Carga de framework-res.apk"],
    ["settings_provider", "Manifesto de SettingsProvider"],
    ["sha256", "Digest SHA-256"],
  ];
  const summarizeDups = list => dupRules.map(([needle, label]) => {
    const hits = list.filter(s => s.frames.some(f => f.fn.includes(needle)) || s.top_fn.includes(needle));
    return {
      needle,
      label,
      stacks: hits.length,
      calls: hits.reduce((a, s) => a + (s.alloc_count || 0), 0),
      alloc: hits.reduce((a, s) => a + (s.alloc_bytes || 0), 0),
      peak: Math.max(0, ...hits.map(s => s.peak_bytes || 0)),
      retained: hits.reduce((a, s) => a + (s.live_bytes_end || 0), 0),
    };
  });
  const curDups = summarizeDups(stacks);
  const oldDups = baseApp ? summarizeDups(baseStacks) : [];

  const totalAlloc = d.alloc?.exit?.total_alloc_bytes || 0;
  const oldAlloc = baseApp?.alloc?.exit?.total_alloc_bytes || 0;
  const totalPeak = d.alloc?.exit?.peak_live_bytes || 0;
  const oldPeak = baseApp?.alloc?.exit?.peak_live_bytes || 0;
  const pressure = d.baseline?.pressure || "n/d";
  const lpm = d.baseline?.lowpowermode;

  let html = `<div class="note">
    <strong>QGK aplicado a dados, buffers e caches (ADR 111):</strong> distingue leitura em streaming (64 KiB fixo), empréstimo, cache autenticado limitado e materialização completa. Leituras/descompressões com múltiplas pilhas ou múltiplos <code>alloc_count</code> para o mesmo APK sinalizam desperdício ou candidato a fusão de passe.
    ${baseApp ? `<br><strong>Comparação automática de build:</strong> atual <strong>${esc(d.baseline?.build || "atual")}</strong> vs referência <strong>${esc(baseApp.baseline?.build || "ref")}</strong>.` : ""}
  </div>`;

  html += `<div class="grid">
    <div class="card"><div class="lbl">Alocação total CLI ${badge("exact","EXACT")}</div><div class="val">${fmtB(totalAlloc)}</div><div class="sub">${baseApp ? `ref ${fmtB(oldAlloc)} (${totalAlloc <= oldAlloc ? "" : "+"}${fmtB(totalAlloc - oldAlloc)})` : "sem bundle --compare"}</div></div>
    <div class="card"><div class="lbl">Pico vivo heap CLI ${badge("exact","EXACT")}</div><div class="val">${fmtB(totalPeak)}</div><div class="sub">${baseApp ? `ref ${fmtB(oldPeak)} (${totalPeak <= oldPeak ? "" : "+"}${fmtB(totalPeak - oldPeak)})` : "exato Rust System"}</div></div>
    <div class="card"><div class="lbl">Pressão de memória ${badge("sampled","HOST")}</div><div class="val">${esc(pressure)}</div><div class="sub">lowpowermode=${lpm ?? "n/d"} · vizinho ocioso encerra sob Warning</div></div>
    <div class="card"><div class="lbl">Sobreviventes ao sair ${badge("exact","EXACT")}</div><div class="val">${fmtB(d.alloc?.survivor_total_bytes || 0)}</div><div class="sub">${d.alloc?.survivor_total_count || 0} blocos ≥ bt_min</div></div>
  </div>`;

  html += `<div class="panel"><h2>Detector de Leituras e Descompressões Duplicadas ${badge("exact","EXACT >= bt_min")}</h2>
    <table><tr><th>Padrão</th><th>Papel</th><th class="num">Pilhas</th><th class="num">Chamadas</th><th class="num">Alocado</th><th class="num">Pico</th><th class="num">Retido fim</th>${baseApp ? '<th class="num">Ref Alocado</th><th class="num">Delta</th>' : ''}</tr>` +
    curDups.map((row, idx) => {
      const old = oldDups[idx];
      const delta = old ? row.alloc - old.alloc : 0;
      const warn = row.stacks > 1 || row.alloc > 64 * 1024 * 1024;
      return `<tr><td class="mono">${esc(row.needle)}</td><td>${esc(row.label)}</td>` +
        `<td class="num mono" style="color:${warn ? 'var(--warn)' : 'var(--fg)'}">${row.stacks}</td>` +
        `<td class="num mono">${row.calls}</td><td class="num mono">${fmtB(row.alloc)}</td>` +
        `<td class="num mono">${fmtB(row.peak)}</td><td class="num mono">${fmtB(row.retained)}</td>` +
        (baseApp ? `<td class="num mono">${fmtB(old?.alloc || 0)}</td><td class="num mono" style="color:${delta <= 0 ? 'var(--ok)' : 'var(--bad)'}">${delta > 0 ? '+' : ''}${fmtB(delta)}</td>` : '') +
        `</tr>`;
    }).join("") + `</table></div>`;

  html += `<div class="panel"><h2>Eficiência de Caches & Streaming ${badge("static","STATIC")}</h2>
    <table><tr><th>Mecanismo</th><th>Identidade / Chave</th><th>Escopo / Limite</th><th>Efeito esperado</th><th>Invalidação / Segurança</th></tr>
      <tr><td class="mono">apksig-v1</td><td><code>APKSIG</code> + SHA-256 + <code>KIND</code></td><td>Disco privado <code>0700/0600</code>, fora do sandbox</td><td>Evita spawnear JVM <code>-Xmx768m</code> por APK verificado</td><td><code>O_NOFOLLOW</code>, nunca promove <code>storage-v1</code> para <code>verified</code></td></tr>
      <tr><td class="mono">platform_manifest</td><td><code>OnceLock</code> de processo</td><td>Manifesto parseado único (sem bytes do APK)</td><td>Elimina releitura de <code>framework-res.apk</code> (34,1 MiB)</td><td>Streaming SHA-256 + <code>ZipArchive::peek</code></td></tr>
      <tr><td class="mono">optional_libraries</td><td><code>OnceLock</code> de nomes (&lt;1 KiB)</td><td>Sem bytes de <code>ImageApk</code> (~120 MiB descartados)</td><td>Valida 13 APKs via streaming 64 KiB 1× por processo</td><td>Recusa <code>auto_verify</code>; nunca retém conteúdo de terceiros</td></tr>
      <tr><td class="mono">read_stream (ZIP)</td><td>Entrada validada + CRC-32</td><td>Buffer fixo 64 KiB</td><td>Lê DEX e libs não-ARM64 sem dobrar <code>Vec</code></td><td>Verifica <code>entry.size</code>, <code>StreamEnd</code> e CRC-32 exato</td></tr>
      <tr><td class="mono">apk_sig_block_from_file</td><td>EOCD + <code>APK Sig Block 42</code></td><td>Limite 1 MiB</td><td>Evita materializar APK inteiro só para ler certificado</td><td>Confere limites contra <code>cd_offset</code> e tamanho do arquivo</td></tr>
    </table></div>`;

  const lifecycle = [
    ["base.apk (bytes)", "CLI (visual::open)", "Activating", "drop(bytes) em regime::quickcore após signing_info", "Freed antes de T8"],
    ["manifesto plataforma", "system_profile", "Activating (OnceLock)", "Duração da CLI", "Compacto (~KiB)"],
    ["libs opcionais", "system_profile", "Activating (OnceLock)", "Só nomes (<1 KiB); bytes liberados na hora", "Freed na carga"],
    ["installd", "QGK", "Activating", "Encerrado antes da sessão (app_worker.rs:784)", "Dormant em repouso"],
    ["check-policy", "QGK", "Activating / Active", "Residente (~4,6 MiB, 61k nós)", "Candidato a Gate OUT"],
    ["vold", "QGK", "Activating / Active", "Residente (~1,9 MiB, 8 FDs)", "Candidato a Gate OUT"],
    ["servicemanager", "QGK", "Active", "Residente (~11–14 MiB, 198 FDs)", "Obrigatório para IPC"],
    ["graphics-allocator", "QGK", "Active", "Residente (~1,9 MiB, 6 FDs)", "Obrigatório p/ BufferQueue"],
    ["angle_display", "QGK (lazy b'D')", "Active (HWUI/Skia)", "Residente (~49–99 MiB, pico 141–166 MiB)", "Disparado por apps visuais"],
    ["aether-window", "QGK", "Active", "Residente (~39–75 MiB)", "Obrigatório p/ janela macOS"],
    ["aether (app/ART)", "App", "Active", "Residente (~79–173 MiB)", "Obrigatório p/ app convidado"],
  ];
  html += `<div class="panel"><h2>Ciclo de Vida QGK de Recursos e Processos ${badge("static","STATIC")} / ${badge("sampled","vmmap")}</h2>
    <table><tr><th>Recurso / Processo</th><th>Dono</th><th>Estado</th><th>Retenção / Custo</th><th>Política / Destino</th></tr>` +
    lifecycle.map(r => `<tr><td class="mono">${esc(r[0])}</td><td>${esc(r[1])}</td><td><span class="pill">${esc(r[2])}</span></td><td>${esc(r[3])}</td><td>${esc(r[4])}</td></tr>`).join("") +
    `</table></div>`;

  // Resource lifetime per top allocation stack (allocated vs freed vs peak vs survivors)
  const life = stacks.slice().sort((a, b) => (b.alloc_bytes || 0) - (a.alloc_bytes || 0)).slice(0, 25);
  html += `<div class="panel"><h2>Tempo de Vida por Pilha (Top 25 por bytes alocados) ${badge("exact","EXACT >= bt_min")}</h2>
    <table><tr><th>Subsistema</th><th>Função</th><th class="num">Alocado</th><th class="num">Liberado</th><th class="num">Pico Vivo</th><th class="num">Retido Fim</th><th>Status</th></tr>` +
    life.map(s => {
      const pctFreed = s.alloc_bytes ? Math.round(100 * (s.free_bytes || 0) / s.alloc_bytes) : 100;
      const st = (s.survivor_bytes || 0) > 0 ? badge("est", `RETIDO ${fmtB(s.survivor_bytes)}`) : badge("exact", `${pctFreed}% LIBERADO`);
      return `<tr><td><span class="pill">${esc(s.subsystem)}</span></td><td class="mono">${esc(s.top_fn.slice(0, 72))} ${linkLoc(s.top_loc)}</td>` +
        `<td class="num mono">${fmtB(s.alloc_bytes)}</td><td class="num mono">${fmtB(s.free_bytes)}</td>` +
        `<td class="num mono">${fmtB(s.peak_bytes)}</td><td class="num mono">${fmtB(s.live_bytes_end)}</td><td>${st}</td></tr>`;
    }).join("") + `</table></div>`;
  return html;
}

function renderCompare(d) {
  const other = state.cmp ? DATA.apps[state.cmp] : null;
  const baseSelf = BASELINE?.apps?.[d.app] || null;
  let html = "";
  if (baseSelf) {
    const bRows = [
      ["T0→T8 (baseline)", fmtMs(baseSelf.baseline?.startup_ms), fmtMs(d.baseline?.startup_ms), (d.baseline?.startup_ms ?? 0) - (baseSelf.baseline?.startup_ms ?? 0), fmtMs],
      ["Pico árvore (MiB)", fmtMiB(baseSelf.baseline?.peak_mib), fmtMiB(d.baseline?.peak_mib), (d.baseline?.peak_mib ?? 0) - (baseSelf.baseline?.peak_mib ?? 0), fmtMiB],
      ["Repouso árvore (MiB)", fmtMiB(baseSelf.baseline?.idle_mib), fmtMiB(d.baseline?.idle_mib), (d.baseline?.idle_mib ?? 0) - (baseSelf.baseline?.idle_mib ?? 0), fmtMiB],
      ["Heap Rust alocado (CLI)", fmtB(baseSelf.alloc?.exit?.total_alloc_bytes), fmtB(d.alloc?.exit?.total_alloc_bytes), (d.alloc?.exit?.total_alloc_bytes ?? 0) - (baseSelf.alloc?.exit?.total_alloc_bytes ?? 0), fmtB],
      ["Heap Rust pico vivo (CLI)", fmtB(baseSelf.alloc?.exit?.peak_live_bytes), fmtB(d.alloc?.exit?.peak_live_bytes), (d.alloc?.exit?.peak_live_bytes ?? 0) - (baseSelf.alloc?.exit?.peak_live_bytes ?? 0), fmtB],
      ["Heap Rust retido fim (CLI)", fmtB(baseSelf.alloc?.exit?.live_bytes), fmtB(d.alloc?.exit?.live_bytes), (d.alloc?.exit?.live_bytes ?? 0) - (baseSelf.alloc?.exit?.live_bytes ?? 0), fmtB],
    ];
    html += `<div class="panel"><h2>Comparação de Builds — ${esc(d.app)}: ${esc(baseSelf.baseline?.build || "ref")} → ${esc(d.baseline?.build || "atual")}</h2>
      <table><tr><th>Métrica</th><th class="num">Antes</th><th class="num">Depois</th><th class="num">Delta</th></tr>` +
      bRows.map(([k, a, b, delta, fmt]) => `<tr><td>${k}</td><td class="num mono">${a}</td><td class="num mono">${b}</td><td class="num mono" style="color:${delta <= 0 ? 'var(--ok)' : 'var(--bad)'}">${delta > 0 ? '+' : ''}${fmt(delta)}</td></tr>`).join("") +
      `</table></div>`;
  }
  const rows = [
    ["T0→T8 (baseline)", fmtMs(d.baseline?.startup_ms), other ? fmtMs(other.baseline?.startup_ms) : "—"],
    ["T0→T8 (instrumentado)", fmtMs(d.instrumented?.startup_ms), other ? fmtMs(other.instrumented?.startup_ms) : "—"],
    ["Overhead instrumentação", fmtMs(d.overhead_ms), other ? fmtMs(other.overhead_ms) : "—"],
    ["Pico árvore", fmtMiB(d.baseline?.peak_mib), other ? fmtMiB(other.baseline?.peak_mib) : "—"],
    ["Repouso árvore (10 s)", fmtMiB(d.baseline?.idle_mib), other ? fmtMiB(other.baseline?.idle_mib) : "—"],
    ["Processos em repouso", d.baseline?.idle_procs, other ? other.baseline?.idle_procs : "—"],
    ["Threads em repouso", d.baseline?.idle_threads, other ? other.baseline?.idle_threads : "—"],
    ["FDs máx / repouso", `${d.baseline?.fds_max}/${d.baseline?.fds_idle}`, other ? `${other.baseline?.fds_max}/${other.baseline?.fds_idle}` : "—"],
    ["Heap Rust alocado (CLI)", fmtB(d.alloc?.exit?.total_alloc_bytes), other ? fmtB(other.alloc?.exit?.total_alloc_bytes) : "—"],
    ["Heap Rust pico vivo (CLI)", fmtB(d.alloc?.exit?.peak_live_bytes), other ? fmtB(other.alloc?.exit?.peak_live_bytes) : "—"],
    ["Heap Rust retido fim (CLI)", fmtB(d.alloc?.exit?.live_bytes), other ? fmtB(other.alloc?.exit?.live_bytes) : "—"],
    ["Compartilhada est.", fmtMiB(d.baseline?.shared_idle_mib), other ? fmtMiB(other.baseline?.shared_idle_mib) : "—"],
  ];
  return html + `<div class="panel"><h2>Comparação: ${esc(d.app)}${other ? " vs " + esc(other.app) : " (selecione outro app no topo)"}</h2>
    <table><tr><th>Métrica</th><th class="num">${esc(d.app)}</th><th class="num">${other ? esc(other.app) : "—"}</th></tr>` +
    rows.map(([k, a, b]) => `<tr><td>${k}</td><td class="num mono">${a ?? "n/d"}</td><td class="num mono">${b ?? "n/d"}</td></tr>`).join("") +
    `</table></div>`;
}

function render() {
  const d = DATA.apps[state.app];
  const main = document.getElementById("main");
  if (!d) { main.innerHTML = '<div class="note">Sem dados carregados.</div>'; return; }
  switch (state.tab) {
    case "overview": main.innerHTML = renderOverview(d); break;
    case "timeline": main.innerHTML = renderTimeline(d); break;
    case "qgkdata": main.innerHTML = renderQgkData(d); break;
    case "cpu": main.innerHTML = renderCpu(d); break;
    case "alloc": main.innerHTML = renderAlloc(d); break;
    case "memtime": main.innerHTML = renderMemTime(d); break;
    case "ownership": main.innerHTML = renderOwnership(d); break;
    case "compare": main.innerHTML = renderCompare(d); break;
  }
}

initSelectors();
render();
</script>
</body>
</html>
"""


def _safe_sample(sample):
    """Keep only presentation fields, including for older bundles with raw activation text."""
    if not isinstance(sample, dict):
        sample = {}

    def rows(field, limit=SAMPLE_ROWS):
        data = sample.get(field)
        return data[:limit] if isinstance(data, list) else []

    binder = []
    for event in rows("binder_events"):
        if not isinstance(event, dict) or event.get("kind") not in ("binder-offer", "binder-interest", "binder-first"):
            continue
        name, role = event.get("name"), event.get("role", "")
        if not (isinstance(name, str) and LABEL.fullmatch(name) and isinstance(role, str)
                and re.fullmatch(r"[a-zA-Z0-9._:-]{0,127}", role)):
            continue
        numbers = {k: event.get(k) for k in ("pid", "code", "t_ms", "since_offer_ms")}
        if all(n is None or (type(n) in (float, int) and 0 <= n < 2**64) for n in numbers.values()):
            binder.append(dict(numbers, kind=event["kind"], role=role, name=name))

    marks = []
    for mark in rows("activations"):
        if not isinstance(mark, dict):
            continue
        stamp, event = mark.get("monotonic_ns"), mark.get("event")
        if (isinstance(stamp, str) and re.fullmatch("[0-9]{1,20}", stamp)
                and isinstance(event, str) and (event in MARKS or event == "other")):
            item = {"monotonic_ns": stamp, "event": event}
            gate = mark.get("gate")
            if isinstance(gate, str) and gate in GATES:
                item["gate"] = gate
            marks.append(item)

    regime = sample.get("regime")
    names = regime.get("facade_offers", regime.get("offers")) if isinstance(regime, dict) else None
    offers = [n for n in names[:SAMPLE_ROWS] if isinstance(n, str) and LABEL.fullmatch(n)] if isinstance(names, list) else []
    sources = {}
    metadata = sample.get("sources")
    for key in ("authority.stderr", "activation.jsonl", "regime.json", "stderr"):
        info = metadata.get(key) if isinstance(metadata, dict) else None
        if isinstance(info, dict) and info.get("status") in ("read", "missing", "unavailable", "invalid", "oversize"):
            counts = {k: info.get(k) for k in ("invalid", "omitted")}
            if all(type(n) is int and 0 <= n < 2**53 for n in counts.values()):
                sources[key] = dict(counts, status=info["status"], truncated=bool(info.get("truncated")))
    return {"binder_events": binder, "activations": marks, "regime": {"facade_offers": offers},
            "service_log_tail": [s for s in rows("service_log_tail", SERVICE_ROWS) if s in SERVICES],
            "sources": sources}


def _core_trace(raw):
    """Project a single v2 capture, preserving nullable metrics and integer clocks."""
    def check(ok):
        if not ok:
            raise ValueError("invalid Core trace")

    def integer(value):
        check(isinstance(value, str) and re.fullmatch(r"0|[1-9][0-9]{0,19}", value))
        result = int(value)
        check(result < 2**64)
        return result

    pid = raw.get("pid")
    check(type(pid) is int and 0 < pid < 2**31 and isinstance(raw.get("events"), list))
    loss = raw.get("loss")
    check(isinstance(loss, dict))
    partial = (raw.get("closed") is not True or raw.get("fragmented") is not False
               or raw.get("expired") is not False or "selection" in raw
               or integer(raw.get("discarded")) != 0
               or any(integer(loss.get(k)) for k in ("invalid", "depth", "full", "disconnected")))
    rows, by_id = [], {}
    for event in raw["events"]:
        check(isinstance(event, dict))
        row = {k: event.get(k) for k in ("name", "module", "line", "thread", "span", "trace",
                                          "parent", "outcome", "bytes")}
        for key in ("name", "module"):
            check(isinstance(row[key], str) and re.fullmatch(r"[A-Za-z0-9_./:-]{1,256}", row[key]))
            check(not row[key].startswith("/") and ".." not in row[key])
        check(type(row["line"]) is int and 0 <= row["line"] < 2**32)
        check(row["outcome"] in ("Point", "Returned", "Ok", "Error", "Panicked"))
        check(integer(row["thread"]) > 0 and integer(row["span"]) > 0 and row["span"] not in by_id)
        integer(row["trace"])
        integer(row["bytes"])
        if row["parent"] is not None:
            check(0 < integer(row["parent"]) < integer(row["span"]))
        start, end = integer(event.get("start_ns")), integer(event.get("end_ns"))
        check(end - start == integer(event.get("inclusive_ns")))
        row.update(offset=start, inclusive_ns=end-start)
        for key in ("exclusive_ns", "critical_ns", "cpu_ns", "wait_ns", "allocations"):
            row[key] = event.get(key)
            if row[key] is not None:
                value = integer(row[key])
                if key == "exclusive_ns":
                    check(value <= end-start)
        rows.append(row)
        by_id[row["span"]] = row
    origin = min((r["offset"] for r in rows), default=0)
    duration = max((r["offset"] + r["inclusive_ns"] - origin for r in rows), default=0)
    check(duration < 2**53)
    for row in rows:
        row["offset"] -= origin
        if row["parent"] is not None:
            parent = by_id.get(row["parent"])
            if parent is None:
                partial = True
            else:
                check(parent["trace"] == row["trace"])
    return dict(pid=pid, duration=duration, rows=rows, partial=partial)


def _report_data(path):
    bundle = json.loads(Path(path).read_text())
    if bundle.get("v") == 2 and bundle.get("mode") == "Trace":
        return {"apps": {"trace": {"app": "trace", "pkg": "Core v2", "spans": _core_trace(bundle)}}}
    for app in bundle["apps"].values():
        app["binder_qgk"] = _safe_sample(app.get("binder_qgk"))
        for key in ("baseline", "instrumented"):
            if isinstance(app.get(key), dict):
                app[key].pop("evidence_dir", None)
    return bundle


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("bundle", help="Path to bundle.json produced by collect.py")
    ap.add_argument("--compare", default="", help="Optional baseline bundle.json for build comparison")
    ap.add_argument("--out", default="target/profile/aet206-map.html")
    ap.add_argument("--repo", default="/Users/italomatos/developer/miscelaneous/aether")
    args = ap.parse_args()

    data = {"__DATA_JSON__": _report_data(args.bundle),
            "__BASELINE_JSON__": _report_data(args.compare) if args.compare else None,
            "__REPO_ROOT__": args.repo}
    # Insert each value once, in a script data context, before DOM escaping.
    html = re.sub("|".join(data), lambda m: json.dumps(data[m[0]]).replace("<", r"\u003c"), HTML_TEMPLATE)
    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(html)
    print(f"Wrote {out} ({len(html):,} bytes)")


if __name__ == "__main__":
    main()
