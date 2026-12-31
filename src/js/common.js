// Barcha oynalar uchun umumiy yordamchilar.
const TAURI = window.__TAURI__;
const invoke = TAURI.core.invoke;
const listen = TAURI.event.listen;

const $ = (sel) => document.querySelector(sel);

const UZ_DAYS = ["Yak", "Dush", "Sesh", "Chor", "Pay", "Juma", "Shan"];
const UZ_MONTHS = [
  "yanvar", "fevral", "mart", "aprel", "may", "iyun",
  "iyul", "avgust", "sentabr", "oktabr", "noyabr", "dekabr",
];

const GB = 1024 ** 3;

function fmtGB(bytes) {
  const gb = bytes / GB;
  if (gb >= 1000) return `${+(gb / 1024).toFixed(1)} TB`;
  return `${Math.round(gb)} GB`;
}

function fmtSpeed(bps) {
  if (bps >= 1024 * 1024) return `${(bps / 1024 / 1024).toFixed(1)} MB/s`;
  if (bps >= 1024) return `${Math.round(bps / 1024)} KB/s`;
  return `${bps} B/s`;
}

function fmtTime(sec) {
  if (!isFinite(sec) || sec < 0) sec = 0;
  sec = Math.floor(sec);
  const h = Math.floor(sec / 3600);
  const m = Math.floor((sec % 3600) / 60);
  const s = String(sec % 60).padStart(2, "0");
  return h ? `${h}:${String(m).padStart(2, "0")}:${s}` : `${m}:${s}`;
}

/** Qo'shiq qaysi dasturdan kelayotganini o'zbekcha yozadi. */
function sourceLabel(id) {
  const s = (id || "").toLowerCase();
  if (!s) return "";
  if (/chrome|msedge|firefox|opera|brave|vivaldi|yandex|308046b0af4a39cb/.test(s)) return "Brauzerda ijro etilmoqda";
  if (s.includes("spotify")) return "Spotify'da ijro etilmoqda";
  if (s.includes("zunemusic") || s.includes("mediaplayer")) return "Media Player'da ijro etilmoqda";
  if (s.includes("telegram")) return "Telegram'da ijro etilmoqda";
  if (s.includes("vlc")) return "VLC'da ijro etilmoqda";
  if (s.includes("yandex")) return "Yandex'da ijro etilmoqda";
  return "Ijro etilmoqda";
}

/** Halqa (CPU/RAM/Disk) uchun SVG; updateRing bilan yangilanadi. */
function ringSvg(color) {
  const r = 11.5;
  const c = 2 * Math.PI * r;
  return `<svg width="28" height="28" viewBox="0 0 28 28">
    <circle cx="14" cy="14" r="${r}" fill="none" stroke="rgba(255,255,255,0.14)" stroke-width="3"/>
    <circle class="ring-val" cx="14" cy="14" r="${r}" fill="none" stroke="${color}" stroke-width="3"
      stroke-linecap="round" stroke-dasharray="${c}" stroke-dashoffset="${c}" transform="rotate(-90 14 14)"
      style="transition: stroke-dashoffset .6s ease"/>
  </svg>`;
}
function updateRing(el, frac) {
  const circle = el.querySelector(".ring-val");
  const c = 2 * Math.PI * 11.5;
  circle.setAttribute("stroke-dashoffset", String(c * (1 - Math.max(0, Math.min(1, frac)))));
}

/** Pin (qadash) tugmasini ulaydi: media va tizim panellarida bir xil ishlaydi. */
function setupPin(name, btn, badge, tip) {
  let pinned = false;
  const render = () => {
    btn.classList.toggle("pinned", pinned);
    badge.classList.toggle("show", pinned);
    tip.textContent = pinned ? "Qadashni bekor qilish" : "Qadash — barcha oynalar ustida turadi";
    btn.setAttribute("aria-pressed", String(pinned));
  };
  btn.addEventListener("click", async (e) => {
    e.stopPropagation();
    pinned = await invoke("set_pinned", { name, pinned: !pinned });
    render();
  });
  listen("pin-changed", (e) => {
    if (e.payload.name === name) { pinned = e.payload.pinned; render(); }
  });
  invoke("get_pinned", { name }).then((p) => { pinned = p; render(); });
  render();
}

/** Popup ko'rsatilganda karta kirish animatsiyasini o'ynatadi. */
function setupPopup(name, card) {
  listen("popup-shown", (e) => {
    if (e.payload.name !== name) return;
    card.classList.remove("enter");
    void card.offsetWidth;
    card.classList.add("enter");
  });
  window.addEventListener("keydown", (e) => {
    if (e.key === "Escape") invoke("hide_popup", { name });
  });
}
