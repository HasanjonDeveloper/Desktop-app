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
      if (confirm(`"${a.name}" paneldan olib tashlansinmi?`)) {
        renderApps(await invoke("remove_app", { id: a.id }));
      }
    });
    box.appendChild(b);
  }
}
invoke("list_apps").then(renderApps);
$("#add").addEventListener("click", async () => renderApps(await invoke("add_app")));
document.addEventListener("contextmenu", (e) => e.preventDefault());

/* ---------- Media ---------- */
const mediaEl = $("#media");
mediaEl.addEventListener("click", () => invoke("toggle_popup", { name: "media", centerX: centerOf(mediaEl) }));
for (const [id, cmd] of [["prev", "prev"], ["play", "toggle"], ["next", "next"]]) {
  $("#" + id).addEventListener("click", (e) => {
    e.stopPropagation();
    invoke("media_command", { cmd });
  });
}

let lastArt = null;
function renderMedia(m) {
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

sysEl.addEventListener("mouseenter", () => invoke("hover", { zone: "bar", inside: true, centerX: centerOf(sysEl) }));
sysEl.addEventListener("mouseleave", () => invoke("hover", { zone: "bar", inside: false }));
sysEl.addEventListener("click", () => invoke("toggle_popup", { name: "system", centerX: centerOf(sysEl) }));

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
