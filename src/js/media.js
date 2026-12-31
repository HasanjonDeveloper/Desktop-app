// Ochilgan media pleyer kartasi.

const card = $("#card");
setupPopup("media", card);
setupPin("media", $("#pin"), $("#badge"), $("#tip"));

const cmd = (c, value) => invoke("media_command", { cmd: c, value });
$("#play").addEventListener("click", () => cmd("toggle"));
$("#prev").addEventListener("click", () => cmd("prev"));
$("#next").addEventListener("click", () => cmd("next"));
$("#shuffle").addEventListener("click", () => cmd("shuffle"));
$("#repeat").addEventListener("click", () => cmd("repeat"));
$("#mute").addEventListener("click", () => cmd("mute"));

let current = null;

// Qo'shiq joyini bosib o'zgartirish
$("#seek").addEventListener("click", (e) => {
  if (!current || !current.duration) return;
  const r = e.currentTarget.getBoundingClientRect();
  const frac = Math.min(1, Math.max(0, (e.clientX - r.left) / r.width));
  cmd("seek", frac * current.duration);
  $("#seekFill").style.width = `${frac * 100}%`;
});

// Ovozni bosib yoki sudrab o'zgartirish
const vol = $("#vol");
let dragging = false;
function setVolFrom(e) {
  const r = vol.getBoundingClientRect();
  const frac = Math.min(1, Math.max(0, (e.clientX - r.left) / r.width));
  $("#volFill").style.width = `${frac * 100}%`;
  cmd("volume", frac);
}
vol.addEventListener("pointerdown", (e) => { dragging = true; vol.setPointerCapture(e.pointerId); setVolFrom(e); });
vol.addEventListener("pointermove", (e) => { if (dragging) setVolFrom(e); });
vol.addEventListener("pointerup", () => { dragging = false; });

let lastArt = null;
function render(m) {
  current = m;
  card.classList.toggle("idle", !m.active);
  $("#title").textContent = m.active ? m.title : "Hech narsa ijro etilmayapti";
  $("#artist").textContent = m.active ? (m.artist || "Noma'lum ijrochi") : "Brauzer, Spotify yoki pleyerda musiqa yoqing";

  const src = m.active ? sourceLabel(m.source) : "";
  $("#source").hidden = !src;
  $("#source").textContent = src;

  $("#playIcon").src = m.playing ? "assets/pause.svg" : "assets/play.svg";

  if (m.art !== lastArt) {
    lastArt = m.art;
    $("#artImg").hidden = !m.art;
    $("#artIcon").hidden = !!m.art;
    if (m.art) $("#artImg").src = m.art;
  }

  const frac = m.duration > 0 ? m.position / m.duration : 0;
  $("#seekFill").style.width = `${frac * 100}%`;
  $("#pos").textContent = fmtTime(m.position);
  $("#dur").textContent = fmtTime(m.duration);

  $("#shuffle").classList.toggle("active", m.shuffle === true);
  const rep = $("#repeat");
  rep.classList.toggle("active", m.repeat === "list" || m.repeat === "track");
  rep.classList.toggle("track", m.repeat === "track");

  if (!dragging && typeof m.volume === "number") {
    $("#volFill").style.width = `${Math.round(m.volume * 100)}%`;
  }
  $("#mute").classList.toggle("muted", !!m.muted);
}
listen("media", (e) => render(e.payload));
invoke("get_media").then(render);
