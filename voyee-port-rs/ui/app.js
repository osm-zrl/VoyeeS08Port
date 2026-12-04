"use strict";
/* Voyee Port UI. Talks to the Rust core through Tauri commands.
   When opened in a plain browser (no Tauri), it runs a small demo so the layout can be previewed. */

const TAURI = window.__TAURI__;
const DEMO = !TAURI;
const $ = (s, el = document) => el.querySelector(s);
const $$ = (s, el = document) => [...el.querySelectorAll(s)];
const SVGNS = "http://www.w3.org/2000/svg";

/* ---------------- backend access ---------------- */
let demoSettings = {
  enabled: true, swap_ab_xy: false, deadzone_left: 0.08, deadzone_right: 0.08, outer_deadzone: 0.03,
  capture_action: "none", minimize_to_tray: true, close_to_tray: true, start_minimized: false, start_with_windows: false,
};
let demoService = true;
function demoSnapshot() {
  const t = performance.now() / 1000;
  const lx = Math.round(2049 + Math.cos(t * 1.3) * 1800), ly = Math.round(2049 + Math.sin(t * 1.3) * 1800);
  const seq = ["A", "B", "X", "Y", "DPAD_UP", "ZR", "L", "HOME", "R3"];
  const b = seq[Math.floor(t) % seq.length];
  const n = (r) => Math.max(-1, Math.min(1, (r - 2049) / 2046));
  return {
    connected: demoService, status: demoService ? "Connected" : "Service stopped", pad_active: demoService && demoSettings.enabled,
    pad_error: null, raw: [lx, ly, 2049, 2049], sticks: [n(lx), n(ly), 0, 0], buttons: demoService ? [b] : [],
    status_byte: 0x60, battery_level: 3, battery_pct: 75, charging: false, hz: 60.2, interval_ms: 16.61,
    proc_us_avg: 31.4, proc_us_max: 58.2, reports: Math.floor(t * 60), product: "Wireless Gamepad", manufacturer: "Nintendo",
    last_report: "30 70 60 08 80 00 1d 18 7f 01 18 80 09 2b fd 16 00 6e 0f 10 00 f0 ff ec ff 2c fd 14 00 6f 0f 10 00 ef ff ec ff 2d fd 14 00 6f 0f 11 00 ef ff ec ff 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00",
    service_on: demoService,
  };
}
const DEMO_MAP = { buttons: { Y: [3, 0], X: [3, 1], B: [3, 2], A: [3, 3], R: [3, 6], ZR: [3, 7], MINUS: [4, 0], PLUS: [4, 1], R3: [4, 2], L3: [4, 3], HOME: [4, 4], CAPTURE: [4, 5], DPAD_DOWN: [5, 0], DPAD_UP: [5, 1], DPAD_RIGHT: [5, 2], DPAD_LEFT: [5, 3], L: [5, 6], ZL: [5, 7] }, sticks: { left: [6, 7, 8], right: [9, 10, 11], min: 0, max: 4095, center: 2049 }, vid: 1406, pid: 8201, report_id: 48 };

async function call(cmd, args) {
  if (!DEMO) return TAURI.core.invoke(cmd, args);
  switch (cmd) {
    case "snapshot": return demoSnapshot();
    case "get_settings": return { ...demoSettings };
    case "set_settings": demoSettings = { ...args.settings }; return { ...demoSettings };
    case "set_service": demoService = args.on; return args.on;
    case "layout_json": return JSON.stringify(DEMO_MAP);
    case "app_info": return { version: "1.0.0 (preview)", exe: "-", settings_path: "-" };
    default: return null;
  }
}

/* ---------------- controller drawing ---------------- */
function el(tag, attrs, parent) {
  const e = document.createElementNS(SVGNS, tag);
  for (const k in attrs) e.setAttribute(k, attrs[k]);
  if (parent) parent.appendChild(e);
  return e;
}
function label(parent, x, y, text, cls = "lbl") {
  const t = el("text", { x, y, class: cls }, parent);
  t.textContent = text;
  return t;
}

function buildPad(svg, withLabels) {
  const parts = {};
  // triggers + bumpers (behind body)
  parts.ZL = el("rect", { x: 88, y: 20, width: 66, height: 18, rx: 9, class: "btn-el" }, svg);
  parts.ZR = el("rect", { x: 246, y: 20, width: 66, height: 18, rx: 9, class: "btn-el" }, svg);
  parts.L = el("rect", { x: 74, y: 36, width: 92, height: 18, rx: 9, class: "btn-el" }, svg);
  parts.R = el("rect", { x: 234, y: 36, width: 92, height: 18, rx: 9, class: "btn-el" }, svg);
  if (withLabels) {
    label(svg, 121, 28, "ZL"); label(svg, 279, 28, "ZR");
  }
  el("use", { href: "#pad-shape", class: "body" }, svg);
  el("path", { d: "M56 246C84 254 102 232 116 208C108 226 92 240 72 240C50 240 36 222 34 196C32 230 40 242 56 246Z", class: "grip-shade" }, svg);
  el("path", { d: "M344 246C316 254 298 232 284 208C292 226 308 240 328 240C350 240 364 222 366 196C368 230 360 242 344 246Z", class: "grip-shade" }, svg);

  // starry speckles on the shell, like the S08 galaxy finish
  const STARS = [[70,150,1.6],[95,190,1.2],[60,210,1.4],[140,70,1.1],[200,130,1.5],[185,150,1],[330,150,1.3],[345,200,1.6],[320,215,1.1],[260,70,1.2],[230,125,1],[150,200,1],[300,170,1.4],[90,75,1],[355,120,1.1],[45,180,1]];
  STARS.forEach(([x, y, r], i) => {
    const s = el("circle", { cx: x, cy: y, r, class: "star" }, svg);
    s.style.animationDelay = (i * 0.37 % 2.4).toFixed(2) + "s";
  });
  // RGB light rings around the sticks
  el("circle", { cx: 112, cy: 104, r: 31, class: "rgb" }, svg);
  el("circle", { cx: 248, cy: 152, r: 31, class: "rgb" }, svg);

  // left stick
  el("circle", { cx: 112, cy: 104, r: 29, class: "well" }, svg);
  el("circle", { cx: 112, cy: 104, r: 23, class: "stick-base" }, svg);
  parts.L3 = el("circle", { cx: 112, cy: 104, r: 17, class: "stick-cap" }, svg);
  parts.stickL = { el: parts.L3, cx: 112, cy: 104 };

  // d-pad
  el("circle", { cx: 152, cy: 152, r: 28, class: "well" }, svg);
  parts.DPAD_UP = el("rect", { x: 145, y: 129, width: 14, height: 18, rx: 3, class: "btn-el" }, svg);
  parts.DPAD_DOWN = el("rect", { x: 145, y: 157, width: 14, height: 18, rx: 3, class: "btn-el" }, svg);
  parts.DPAD_LEFT = el("rect", { x: 129, y: 145, width: 18, height: 14, rx: 3, class: "btn-el" }, svg);
  parts.DPAD_RIGHT = el("rect", { x: 157, y: 145, width: 18, height: 14, rx: 3, class: "btn-el" }, svg);
  el("rect", { x: 145, y: 145, width: 14, height: 14, class: "btn-el" }, svg);

  // right stick
  el("circle", { cx: 248, cy: 152, r: 29, class: "well" }, svg);
  el("circle", { cx: 248, cy: 152, r: 23, class: "stick-base" }, svg);
  parts.R3 = el("circle", { cx: 248, cy: 152, r: 17, class: "stick-cap" }, svg);
  parts.stickR = { el: parts.R3, cx: 248, cy: 152 };

  // face buttons (X top, A right, B bottom, Y left)
  el("circle", { cx: 290, cy: 100, r: 36, class: "well" }, svg);
  const face = { X: [290, 78], A: [312, 100], B: [290, 122], Y: [268, 100] };
  for (const k in face) {
    parts[k] = el("circle", { cx: face[k][0], cy: face[k][1], r: 10.5, class: "btn-el" }, svg);
    label(svg, face[k][0], face[k][1] + 0.5, k);
  }

  // center buttons
  parts.MINUS = el("circle", { cx: 174, cy: 78, r: 7.5, class: "btn-el" }, svg);
  parts.PLUS = el("circle", { cx: 226, cy: 78, r: 7.5, class: "btn-el" }, svg);
  parts.CAPTURE = el("rect", { x: 175, y: 98, width: 13, height: 13, rx: 3, class: "btn-el" }, svg);
  parts.HOME = el("circle", { cx: 219, cy: 104.5, r: 8, class: "btn-el" }, svg);
  label(svg, 174, 78.5, "−"); label(svg, 226, 78.5, "+");
  if (withLabels) { label(svg, 200, 62, "VOYEE", "lbl dark"); }

  // status LEDs
  parts.leds = [188, 196, 204, 212].map((x) => el("circle", { cx: x, cy: 170, r: 2.4, class: "lightbar" }, svg));
  return parts;
}

const pads = {
  overview: buildPad($("#pad-overview"), true),
  live: buildPad($("#pad-live"), true),
};

function renderPad(p, snap, normRaw) {
  const pressed = new Set(snap.buttons);
  for (const k of ["A", "B", "X", "Y", "L", "R", "ZL", "ZR", "MINUS", "PLUS", "HOME", "CAPTURE", "L3", "R3", "DPAD_UP", "DPAD_DOWN", "DPAD_LEFT", "DPAD_RIGHT"]) {
    p[k].classList.toggle("on", pressed.has(k));
  }
  const move = (s, x, y) => {
    s.el.setAttribute("cx", (s.cx + x * 9).toFixed(1));
    s.el.setAttribute("cy", (s.cy - y * 9).toFixed(1));
  };
  move(p.stickL, normRaw[0], normRaw[1]);
  move(p.stickR, normRaw[2], normRaw[3]);
  const lit = snap.connected && snap.service_on;
  p.leds.forEach((l, i) => l.classList.toggle("live", lit && i === 0));
}

/* ---------------- stick plots ---------------- */
function buildPlot(svg) {
  el("circle", { cx: 0, cy: 0, r: 100, class: "ring" }, svg);
  el("line", { x1: -100, y1: 0, x2: 100, y2: 0, class: "axis" }, svg);
  el("line", { x1: 0, y1: -100, x2: 0, y2: 100, class: "axis" }, svg);
  const outer = el("circle", { cx: 0, cy: 0, r: 97, class: "outer" }, svg);
  const dz = el("circle", { cx: 0, cy: 0, r: 8, class: "dz" }, svg);
  const trail = el("polyline", { points: "", class: "trail" }, svg);
  const raw = el("circle", { cx: 0, cy: 0, r: 5, class: "raw" }, svg);
  const out = el("circle", { cx: 0, cy: 0, r: 7, class: "out" }, svg);
  return { outer, dz, raw, out, trail, pts: [] };
}
const plots = { L: buildPlot($("#plot-L")), R: buildPlot($("#plot-R")), tL: buildPlot($("#tune-L")), tR: buildPlot($("#tune-R")) };

function renderPlot(pl, rx, ry, ox, oy, dz, outer) {
  pl.dz.setAttribute("r", (dz * 100).toFixed(1));
  pl.outer.setAttribute("r", ((1 - outer) * 100).toFixed(1));
  pl.raw.setAttribute("cx", (rx * 100).toFixed(1));
  pl.raw.setAttribute("cy", (-ry * 100).toFixed(1));
  pl.out.setAttribute("cx", (ox * 100).toFixed(1));
  pl.out.setAttribute("cy", (-oy * 100).toFixed(1));
  pl.pts.push(`${(rx * 100).toFixed(1)},${(-ry * 100).toFixed(1)}`);
  if (pl.pts.length > 40) pl.pts.shift();
  pl.trail.setAttribute("points", pl.pts.join(" "));
}

/* ---------------- navigation ---------------- */
let currentPage = "overview";
function go(page) {
  currentPage = page;
  $$(".page").forEach((p) => p.classList.toggle("active", p.id === "page-" + page));
  $$(".nav-item").forEach((n) => n.classList.toggle("active", n.dataset.go === page));
  $(".main").scrollTop = 0;
}
document.addEventListener("click", (e) => {
  const t = e.target.closest("[data-go]");
  if (t) go(t.dataset.go);
});

/* ---------------- window controls ---------------- */
$("#win-min").onclick = () => call("window_minimize");
$("#win-close").onclick = () => call("window_close");
$("#win-max").onclick = () => { if (!DEMO) TAURI.window.getCurrentWindow().toggleMaximize(); };
$("#open-joy").onclick = () => call("open_joy_cpl");
$("#quit-btn").onclick = () => call("quit_app");
$("#github-btn").onclick = () => (DEMO ? window.open("https://github.com/osm-zrl/VoyeeS08Port") : call("open_github"));

/* ---------------- settings binding ---------------- */
let settings = null;
function paintSettings() {
  $$("[data-setting]").forEach((inp) => {
    const k = inp.dataset.setting;
    if (inp.type === "checkbox") inp.checked = !!settings[k];
    else inp.value = settings[k];
  });
  $$("[data-setting-pct]").forEach((inp) => {
    const v = Math.round(settings[inp.dataset.settingPct] * 100);
    inp.value = v;
    inp.nextElementSibling.textContent = v + "%";
  });
  $("#win-min").title = settings.minimize_to_tray ? "Minimize to tray" : "Minimize";
}
let saveTimer = null;
function pushSettings() {
  clearTimeout(saveTimer);
  saveTimer = setTimeout(async () => {
    try {
      settings = await call("set_settings", { settings });
      $("#settings-err").textContent = "";
    } catch (err) {
      $("#settings-err").textContent = String(err);
      settings = await call("get_settings");
    }
    paintSettings();
  }, 120);
}
$$("[data-setting]").forEach((inp) => {
  inp.addEventListener("change", () => {
    settings[inp.dataset.setting] = inp.type === "checkbox" ? inp.checked : inp.value;
    paintSettings();
    pushSettings();
  });
});
$$("[data-setting-pct]").forEach((inp) => {
  inp.addEventListener("input", () => {
    settings[inp.dataset.settingPct] = Number(inp.value) / 100;
    inp.nextElementSibling.textContent = inp.value + "%";
    pushSettings();
  });
});

/* ---------------- mapping table ---------------- */
let layout = null;
const MAP_ROWS = [
  ["A", "A"], ["B", "B"], ["X", "X"], ["Y", "Y"],
  ["L", "LB"], ["R", "RB"], ["ZL", "LT (full)"], ["ZR", "RT (full)"],
  ["MINUS", "Back"], ["PLUS", "Start"], ["HOME", "Guide"], ["CAPTURE", "cap"],
  ["L3", "Left stick click"], ["R3", "Right stick click"],
  ["DPAD_UP", "D-pad up"], ["DPAD_DOWN", "D-pad down"], ["DPAD_LEFT", "D-pad left"], ["DPAD_RIGHT", "D-pad right"],
];
const NICE = { MINUS: "− (Minus)", PLUS: "+ (Plus)", HOME: "Home", CAPTURE: "Capture", DPAD_UP: "D-pad up", DPAD_DOWN: "D-pad down", DPAD_LEFT: "D-pad left", DPAD_RIGHT: "D-pad right", L3: "L3 (left stick click)", R3: "R3 (right stick click)" };
const SWAPPED = { A: "B", B: "A", X: "Y", Y: "X" };
const CAP_NAMES = { none: "Nothing", guide: "Guide", back: "Back", start: "Start" };
function buildMapTable() {
  const body = $("#map-body");
  body.innerHTML = "";
  for (const [k] of MAP_ROWS) {
    const [byte, bit] = layout.buttons[k];
    const tr = document.createElement("tr");
    tr.dataset.key = k;
    tr.innerHTML = `<td>${NICE[k] || k}</td><td class="sig">byte ${byte} · bit ${bit}</td><td class="xb"></td><td><span class="dot"></span></td>`;
    body.appendChild(tr);
  }
  const s = layout.sticks;
  for (const [name, b] of [["Left stick", s.left], ["Right stick", s.right]]) {
    const tr = document.createElement("tr");
    tr.innerHTML = `<td>${name}</td><td class="sig">bytes ${b.join(", ")} · 12-bit X/Y</td><td>${name} (with deadzone)</td><td></td>`;
    body.appendChild(tr);
  }
}
function paintMapOutputs() {
  for (const tr of $$("#map-body tr[data-key]")) {
    const k = tr.dataset.key;
    let out = MAP_ROWS.find((r) => r[0] === k)[1];
    if (settings.swap_ab_xy && SWAPPED[k]) out = SWAPPED[k];
    if (k === "CAPTURE") out = CAP_NAMES[settings.capture_action] || "Nothing";
    $(".xb", tr).textContent = out;
  }
}

/* ---------------- device hex grid ---------------- */
const hexCells = [];
const hexLast = new Array(64).fill(-1);
const hexChanged = new Array(64).fill(0);
(function buildHex() {
  const g = $("#hexgrid");
  for (let i = 0; i < 64; i++) {
    const d = document.createElement("div");
    d.title = i === 0 ? "byte 0: report id" : i === 1 ? "byte 1: timer" : i === 2 ? "byte 2: battery/status" : i <= 5 ? `byte ${i}: buttons` : i <= 11 ? `byte ${i}: sticks` : i >= 13 && i <= 48 ? `byte ${i}: motion sensor` : `byte ${i}`;
    if (i >= 2 && i <= 11) d.classList.add("btn-byte");
    d.textContent = "--";
    g.appendChild(d);
    hexCells.push(d);
  }
})();

function kv(dl, rows) {
  dl.innerHTML = rows.map(([k, v]) => `<dt>${k}</dt><dd>${v}</dd>`).join("");
}

/* ---------------- render loop ---------------- */
const center = () => (layout ? layout.sticks.center : 2049);
function normRaw(r) {
  const c = center(), lo = layout ? layout.sticks.min : 0, hi = layout ? layout.sticks.max : 4095;
  const v = r >= c ? (r - c) / (hi - c) : (r - c) / (c - lo);
  return Math.max(-1, Math.min(1, v));
}

function renderCommon(s) {
  const pct = s.battery_pct;
  const battText = s.connected && pct != null ? `${pct}%` : "--";
  $("#side-batt").textContent = battText;
  $(".bt-icon").classList.toggle("off", !s.connected);

  // banner
  const b = $("#banner");
  b.className = "banner";
  if (!s.service_on) {
    b.classList.add("off");
    $("#banner-title").textContent = "Stopped";
    $("#banner-text").textContent = "The service is stopped. Press Start to resume.";
  } else if (s.pad_error) {
    b.classList.add("error");
    $("#banner-title").textContent = "Virtual controller unavailable";
    $("#banner-text").textContent = s.pad_error;
  } else if (s.connected) {
    $("#banner-title").textContent = "Ready";
    $("#banner-text").textContent = s.pad_active ? "Your controller is connected and ready to play." : "Connected. Virtual controller output is turned off.";
  } else {
    b.classList.add("warn");
    $("#banner-title").textContent = "Waiting for controller";
    $("#banner-text").textContent = s.status;
  }

  // status bar
  const dot = $("#sb-dot");
  dot.className = "sb-dot" + (!s.service_on ? " off" : s.connected ? "" : " warn");
  $("#sb-service").textContent = "Service: " + (s.service_on ? "Running" : "Stopped");
  $("#sb-ctrls").textContent = `Controllers: ${s.connected ? 1 : 0} Connected`;
  $("#sb-pad").textContent = "Virtual pad: " + (s.pad_active ? "Xbox 360" : "off");
  const svc = $("#svc-btn");
  svc.textContent = s.service_on ? "Stop" : "Start";
}

function renderOverview(s) {
  const pct = s.battery_pct;
  $("#ov-batt").textContent = s.connected && pct != null ? `${pct}%` + (s.charging ? " ⚡" : "") : "--";
  const lvl = s.connected && s.battery_level != null ? s.battery_level : 0;
  const bars = $("#ov-batt-bars");
  bars.className = "batt-bars" + (lvl <= 1 ? " crit" : lvl === 2 ? " low" : "");
  $$("i", bars).forEach((i, n) => i.classList.toggle("on", n < lvl));
  $("#ov-batt-note").textContent = s.charging ? "Charging" : "Reported in 4 steps by the controller";
  $("#ov-conn").textContent = s.connected ? "Bluetooth" : "—";
  $("#ov-conn-note").textContent = s.connected ? "Pro Controller mode" : s.service_on ? "Not connected" : "Service stopped";
  $("#ov-conn-foot").textContent = s.connected ? "Bluetooth connection" : "Not connected";
  $("#ov-rate").textContent = s.connected && s.hz > 0 ? `${s.interval_ms.toFixed(2)} ms · ${Math.round(s.hz)} Hz` : "--";
  $("#ov-proc").textContent = s.connected && s.proc_us_avg > 0 ? `${(s.proc_us_avg / 1000).toFixed(3)} ms` : "--";
  $("#ov-output").textContent = s.pad_active ? "Xbox 360" : "Off";
  renderPad(pads.overview, s, s.raw.map(normRaw));
}

function renderLive(s) {
  const n = s.raw.map(normRaw);
  renderPad(pads.live, s, n);
  const chips = $("#live-chips");
  const key = s.buttons.join(",");
  if (chips.dataset.key !== key) {
    chips.dataset.key = key;
    chips.innerHTML = s.buttons.length ? s.buttons.map((b) => `<span class="chip">${NICE[b] || b}</span>`).join("") : `<span class="chip dim">No buttons pressed</span>`;
  }
  renderPlot(plots.L, n[0], n[1], s.sticks[0], s.sticks[1], settings.deadzone_left, settings.outer_deadzone);
  renderPlot(plots.R, n[2], n[3], s.sticks[2], s.sticks[3], settings.deadzone_right, settings.outer_deadzone);
  $("#live-L").textContent = `raw ${s.raw[0]}, ${s.raw[1]}  →  out ${s.sticks[0].toFixed(2)}, ${s.sticks[1].toFixed(2)}`;
  $("#live-R").textContent = `raw ${s.raw[2]}, ${s.raw[3]}  →  out ${s.sticks[2].toFixed(2)}, ${s.sticks[3].toFixed(2)}`;
  $("#trig-L").style.width = s.buttons.includes("ZL") ? "100%" : "0";
  $("#trig-R").style.width = s.buttons.includes("ZR") ? "100%" : "0";
}

function renderSticks(s) {
  const n = s.raw.map(normRaw);
  renderPlot(plots.tL, n[0], n[1], s.sticks[0], s.sticks[1], settings.deadzone_left, settings.outer_deadzone);
  renderPlot(plots.tR, n[2], n[3], s.sticks[2], s.sticks[3], settings.deadzone_right, settings.outer_deadzone);
}

function renderMapping(s) {
  const pressed = new Set(s.buttons);
  for (const tr of $$("#map-body tr[data-key]")) tr.classList.toggle("on", pressed.has(tr.dataset.key));
  paintMapOutputs();
}

function renderDevice(s) {
  const hex = (v, w = 2) => "0x" + v.toString(16).padStart(w, "0").toUpperCase();
  kv($("#dev-kv"), [
    ["Model", "Voyee S08"],
    ["Reports as", s.connected ? `${s.manufacturer} / ${s.product}` : "—"],
    ["VID : PID", layout ? `${hex(layout.vid, 4)} : ${hex(layout.pid, 4)}` : "—"],
    ["Report ID", layout ? hex(layout.report_id) + " (full input mode)" : "—"],
    ["Report rate", s.connected ? `${s.hz.toFixed(1)} Hz (${s.interval_ms.toFixed(2)} ms)` : "—"],
    ["Processing", s.proc_us_avg > 0 ? `avg ${s.proc_us_avg.toFixed(1)} µs · max ${s.proc_us_max.toFixed(1)} µs` : "—"],
    ["Reports received", s.reports.toLocaleString()],
    ["Virtual pad", s.pad_active ? "Xbox 360 (ViGEmBus)" : s.pad_error || "off"],
    ["Status", s.status],
  ]);
  const sb = s.status_byte;
  kv($("#dev-batt"), [
    ["Battery", s.connected && s.battery_pct != null ? `~${s.battery_pct}% (level ${s.battery_level}/4)` : "—"],
    ["Charging", s.connected ? (s.charging ? "Yes" : "No") : "—"],
    ["Status byte", s.connected ? `${hex(sb)}  (${sb.toString(2).padStart(8, "0")})` : "—"],
  ]);
  if (s.last_report) {
    const now = performance.now();
    const bytes = s.last_report.split(" ");
    for (let i = 0; i < 64; i++) {
      const v = i < bytes.length ? parseInt(bytes[i], 16) : -1;
      const cell = hexCells[i];
      if (v !== hexLast[i]) {
        hexLast[i] = v;
        cell.textContent = v < 0 ? "--" : bytes[i];
        if (i !== 1 && !(i >= 13 && i <= 48)) hexChanged[i] = now;
      }
      cell.classList.toggle("hot", now - hexChanged[i] < 250);
    }
  }
}

let busy = false;
let lastSnap = null;
async function frame() {
  if (!busy && settings) {
    busy = true;
    try {
      const s = await call("snapshot");
      lastSnap = s;
      renderCommon(s);
      if (currentPage === "overview") renderOverview(s);
      else if (currentPage === "live") renderLive(s);
      else if (currentPage === "sticks") renderSticks(s);
      else if (currentPage === "mapping") renderMapping(s);
      else if (currentPage === "device") renderDevice(s);
    } catch (e) {
      console.error(e);
    }
    busy = false;
  }
  requestAnimationFrame(frame);
}

$("#svc-btn").onclick = async () => {
  const on = lastSnap ? !lastSnap.service_on : false;
  await call("set_service", { on });
};

(async function init() {
  settings = await call("get_settings");
  layout = JSON.parse(await call("layout_json"));
  paintSettings();
  buildMapTable();
  paintMapOutputs();
  const info = await call("app_info");
  $("#about-ver").textContent = "v" + info.version;
  kv($("#about-kv"), [["Program", info.exe], ["Settings", info.settings_path]]);
  requestAnimationFrame(frame);
})();

/* ---------------- twinkling starfield background ---------------- */
(function starfield() {
  const cv = $("#stars"), ctx = cv.getContext("2d");
  const COLORS = ["#ffffff", "#c4b5fd", "#f9a8d4", "#7dd3fc", "#fde68a", "#86efac"];
  let stars = [];
  function resize() {
    cv.width = innerWidth * devicePixelRatio; cv.height = innerHeight * devicePixelRatio;
    const n = Math.round((innerWidth * innerHeight) / 5200);
    stars = Array.from({ length: n }, () => ({
      x: Math.random() * cv.width, y: Math.random() * cv.height,
      r: (Math.random() * 1.1 + 0.3) * devicePixelRatio,
      c: COLORS[Math.random() < 0.6 ? 0 : 1 + Math.floor(Math.random() * 5)],
      p: Math.random() * Math.PI * 2, s: 0.6 + Math.random() * 1.8,
      sparkle: Math.random() < 0.06,
    }));
  }
  function draw(t) {
    ctx.clearRect(0, 0, cv.width, cv.height);
    for (const st of stars) {
      const a = 0.25 + 0.75 * (0.5 + 0.5 * Math.sin(t / 1000 * st.s + st.p));
      ctx.globalAlpha = a; ctx.fillStyle = st.c;
      ctx.beginPath(); ctx.arc(st.x, st.y, st.r, 0, 6.283); ctx.fill();
      if (st.sparkle) { // four-point glint like the controller's stars
        const L = st.r * 5 * a; ctx.strokeStyle = st.c; ctx.lineWidth = st.r * 0.5;
        ctx.beginPath(); ctx.moveTo(st.x - L, st.y); ctx.lineTo(st.x + L, st.y);
        ctx.moveTo(st.x, st.y - L); ctx.lineTo(st.x, st.y + L); ctx.stroke();
      }
    }
    ctx.globalAlpha = 1;
    setTimeout(() => requestAnimationFrame(draw), 50); // ~20 fps is plenty for twinkle, keeps CPU low
  }
  addEventListener("resize", resize); resize(); requestAnimationFrame(draw);
})();
