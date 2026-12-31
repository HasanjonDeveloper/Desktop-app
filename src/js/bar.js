// Asosiy panel: ilovalar, media, tizim ko'rsatkichlari va soat.

const ICONS = {
  folder: "assets/app-folder.svg",
  globe: "assets/app-globe.svg",
  code: "assets/app-code.svg",
  term: "assets/app-term.svg",
  chat: "assets/app-chat.svg",
};

/* ---------- Oyna o'lchamini panelga moslash ---------- */
const barEl = $("#bar");
let lastWidth = 0;
new ResizeObserver(() => {
  const w = Math.ceil(barEl.getBoundingClientRect().width);
  if (Math.abs(w - lastWidth) >= 2) {
    lastWidth = w;
    invoke("fit_bar", { width: w });
  }
}).observe(barEl);

function rectOf(el) {
  const r = el.getBoundingClientRect();
  return { x: r.left, y: r.top, w: r.width, h: r.height };
}

function centerOf(el) {
  const r = el.getBoundingClientRect();
  return r.left + r.width / 2;
}

/* ---------- Ilovalar ---------- */
function renderApps(list) {
  const box = $("#appList");
  box.innerHTML = "";
  for (const a of list) {
    const b = document.createElement("button");
    b.className = `app g-${a.color || "violet"}`;
    b.title = `${a.name}\nO'ng tugma: ro'yxatdan olib tashlash`;
    if (ICONS[a.icon]) {
      const img = document.createElement("img");
      img.src = ICONS[a.icon];
      img.width = 20;
      img.height = 20;
      b.appendChild(img);
    } else {
      b.textContent = (a.name || "?").trim().charAt(0).toUpperCase();
    }
    b.addEventListener("click", async () => {
      b.classList.remove("launch", "error");
      void b.offsetWidth;
      try {
        await invoke("launch_app", { id: a.id });
        b.classList.add("launch");
      } catch (err) {
        b.classList.add("error");
        b.title = `${a.name}: ochilmadi (${err})`;
      }
    });
    b.addEventListener("contextmenu", async (e) => {
      e.preventDefault();
      e.stopPropagation();
      if (confirm(`"${a.name}" paneldan olib tashlansinmi?`)) {
        renderApps(await invoke("remove_app", { id: a.id }));
      }
    });
    box.appendChild(b);
  }
}
invoke("list_apps").then(renderApps);
$("#add").addEventListener("click", async () => renderApps(await invoke("add_app")));
// O'ng tugma: panel menyusi (asosiy bar rejimi, qadash, yangilash, chiqish).
document.addEventListener("contextmenu", (e) => {
  e.preventDefault();
  invoke("show_bar_menu");
});

/* ---------- Media ---------- */
const mediaEl = $("#media");
let swiped = false;
mediaEl.addEventListener("click", () => {
  if (swiped) { swiped = false; return; }
  invoke("toggle_popup", { name: "media", centerX: centerOf(mediaEl), rect: rectOf(mediaEl) });
});

/* Swipe: media bo'lagida chapga suring = keyingi qo'shiq, o'ngga = oldingi.
   Sichqoncha bilan sudrab, sensorli ekranda barmoq bilan yoki touchpad'da ikki barmoq bilan ishlaydi.
   G'ildirakni yuqoriga/pastga aylantirsangiz ovoz o'zgaradi. */
let swipeStart = null;
function swipeTrack(dir) {
  const cls = dir === "next" ? "swipe-left" : "swipe-right";
  mediaEl.classList.add(cls);
  setTimeout(() => mediaEl.classList.remove(cls), 220);
  invoke("media_command", { cmd: dir });
}
mediaEl.addEventListener("pointerdown", (e) => {
  if (e.target.closest(".ctl")) return;
  swipeStart = { x: e.clientX, y: e.clientY };
});
mediaEl.addEventListener("pointerup", (e) => {
  if (!swipeStart) return;
  const dx = e.clientX - swipeStart.x;
  const dy = e.clientY - swipeStart.y;
  swipeStart = null;
  if (Math.abs(dx) > 40 && Math.abs(dx) > Math.abs(dy) * 1.5) {
    swiped = true;
    swipeTrack(dx < 0 ? "next" : "prev");
  }
});
mediaEl.addEventListener("pointercancel", () => { swipeStart = null; });

let wheelX = 0;
let wheelLock = 0;
let volume = null;
mediaEl.addEventListener("wheel", (e) => {
  e.preventDefault();
  if (Math.abs(e.deltaX) > Math.abs(e.deltaY)) {
    wheelX += e.deltaX;
    if (Math.abs(wheelX) > 60 && Date.now() > wheelLock) {
      swipeTrack(wheelX > 0 ? "next" : "prev");
      wheelX = 0;
      wheelLock = Date.now() + 700;
    }
  } else if (typeof volume === "number") {
    volume = Math.min(1, Math.max(0, volume + (e.deltaY < 0 ? 0.04 : -0.04)));
    invoke("media_command", { cmd: "volume", value: volume });
  }
}, { passive: false });
for (const [id, cmd] of [["prev", "prev"], ["play", "toggle"], ["next", "next"]]) {
  $("#" + id).addEventListener("click", (e) => {
    e.stopPropagation();
    invoke("media_command", { cmd });
  });
}

let lastArt = null;
function renderMedia(m) {
  if (typeof m.volume === "number") volume = m.volume;
  mediaEl.classList.toggle("idle", !m.active);
  mediaEl.classList.toggle("playing", m.active && m.playing);
  $("#mTitle").textContent = m.active ? m.title : "Hech narsa ijro etilmayapti";
  $("#mArtist").textContent = m.active ? (m.artist || sourceLabel(m.source)) : "Musiqa yoqing";
  $("#playIcon").src = m.playing ? "assets/pause-small.svg" : "assets/play-small.svg";

  if (m.art !== lastArt) {
    lastArt = m.art;
    $("#artImg").hidden = !m.art;
    $("#artIcon").hidden = !!m.art;
    if (m.art) $("#artImg").src = m.art;
  }

  const textW = $(".m-text").getBoundingClientRect().width;
  const frac = m.active && m.duration > 0 ? m.position / m.duration : 0;
  $("#mProgress").style.width = `${Math.round(textW * frac)}px`;
}
listen("media", (e) => renderMedia(e.payload));
invoke("get_media").then(renderMedia);

/* ---------- Tizim ---------- */
const sysEl = $("#sys");
const rings = {
  cpu: $("#statCpu .ring"),
  ram: $("#statRam .ring"),
  disk: $("#statDisk .ring"),
};
rings.cpu.innerHTML = ringSvg("#a78bfa");
rings.ram.innerHTML = ringSvg("#f0abfc");
rings.disk.innerHTML = ringSvg("#22d3ee");

sysEl.addEventListener("mouseenter", () => invoke("hover", { rect: rectOf(sysEl), centerX: centerOf(sysEl) }));
sysEl.addEventListener("click", () => invoke("toggle_popup", { name: "system", centerX: centerOf(sysEl), rect: rectOf(sysEl) }));

function renderStats(s) {
  updateRing(rings.cpu, s.cpu / 100);
  $("#statCpu .s-val").textContent = `${Math.round(s.cpu)}%`;

  const ram = s.mem_total ? s.mem_used / s.mem_total : 0;
  updateRing(rings.ram, ram);
  $("#statRam .s-val").textContent = `${Math.round(ram * 100)}%`;

  const c = s.disks.find((d) => d.name.toUpperCase().startsWith("C")) || s.disks[0];
  if (c) {
    updateRing(rings.disk, 1 - c.free / c.total);
    $("#statDisk .s-label").textContent = `Disk ${c.name}`;
    $("#statDisk .s-val").textContent = fmtGB(c.free);
    $("#statDisk").title = `${fmtGB(c.free)} bo'sh / ${fmtGB(c.total)}`;
  }
}
listen("stats", (e) => renderStats(e.payload));
invoke("get_stats").then(renderStats);

/* ---------- Soat ---------- */
function tick() {
  const d = new Date();
  $("#time").textContent = `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
  $("#date").textContent = `${UZ_DAYS[d.getDay()]}, ${d.getDate()}-${UZ_MONTHS[d.getMonth()]}`;
}
tick();
setInterval(tick, 1000);

/* ---------- Panelni qadash ---------- */
const barPin = $("#barPin");
function renderBarPin(p) {
  barPin.classList.toggle("pinned", p);
  barPin.title = p
    ? "Qadalgan: panel barcha oynalar ustida turadi. Bosib bo'shating"
    : "Panelni qadash: barcha oynalar ustida turadi";
}
barPin.addEventListener("click", async () => renderBarPin(await invoke("set_bar_pinned", { pinned: !barPin.classList.contains("pinned") })));
listen("bar-pin-changed", (e) => renderBarPin(e.payload.pinned));
invoke("get_bar_pinned").then(renderBarPin);

/* ---------- Asosiy bar rejimi: Start, ochiq oynalar, tray ---------- */
function setMainMode(on) {
  document.body.classList.toggle("main-mode", on);
}
invoke("get_main_mode").then(setMainMode);
listen("main-mode", (e) => setMainMode(e.payload.on));

$("#start").addEventListener("click", () => invoke("open_start"));
$("#quick").addEventListener("click", () => invoke("open_shell", { what: "quick" }));
$("#peek").addEventListener("click", () => invoke("peek_taskbar"));
$(".clock-text").addEventListener("click", () => {
  if (document.body.classList.contains("main-mode")) invoke("open_shell", { what: "notifications" });
});

const MAX_WINS = 10;
const iconCache = new Map();
const PALETTE = ["violet", "blue", "pink", "green", "amber", "cyan"];

async function iconFor(exe) {
  if (!exe) return null;
  if (iconCache.has(exe)) return iconCache.get(exe);
  const url = await invoke("get_icon", { exe });
  if (url) iconCache.set(exe, url);
  return url;
}

function appName(w) {
  const file = (w.exe || "").split("\\").pop().replace(/\.exe$/i, "");
  return file || w.title;
}

async function renderWindows(list) {
  const box = $("#winList");
  const shown = list.slice(0, MAX_WINS);
  $("#wins").classList.toggle("has-items", list.length > 0);
  const nodes = [];
  for (const w of shown) {
    const b = document.createElement("button");
    b.className = "win" + (w.active ? " active" : "") + (w.minimized ? " minimized" : "");
    b.title = w.title;
    const url = await iconFor(w.exe);
    if (url) {
      const img = document.createElement("img");
      img.src = url;
      b.appendChild(img);
    } else {
      const l = document.createElement("span");
      const name = appName(w);
      l.className = `letter g-${PALETTE[name.length % PALETTE.length]}`;
      l.textContent = name.charAt(0).toUpperCase();
      b.appendChild(l);
    }
    b.addEventListener("click", () => invoke("activate_window", { id: w.id }));
    nodes.push(b);
  }
  if (list.length > MAX_WINS) {
    const more = document.createElement("span");
    more.className = "more";
    more.textContent = `+${list.length - MAX_WINS}`;
    more.title = list.slice(MAX_WINS).map((w) => w.title).join("\n");
    nodes.push(more);
  }
  box.replaceChildren(...nodes);
}
listen("windows", (e) => renderWindows(e.payload));
invoke("list_windows").then(renderWindows);
