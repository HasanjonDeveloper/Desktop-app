// Tizim holati paneli: protsessor grafigi (60 soniya), xotira, disklar, internet, harorat.

const card = $("#card");
setupPopup("system", card);
setupPin("system", $("#pin"), $("#badge"), $("#tip"));

// Kursor panel ustida turganda yopilmasin
card.addEventListener("mouseenter", () => invoke("hover", { zone: "popup", inside: true }));
card.addEventListener("mouseleave", () => invoke("hover", { zone: "popup", inside: false }));

const W = 324;
const H = 56;
const N = 60;
const cpuHist = [];

function drawGraph() {
  if (cpuHist.length < 2) return;
  const step = W / (N - 1);
  const offset = (N - cpuHist.length) * step;
  const pts = cpuHist.map((v, i) => {
    const x = offset + i * step;
    const y = H - 2 - (Math.min(100, Math.max(0, v)) / 100) * (H - 6);
    return [x.toFixed(1), y.toFixed(1)];
  });
  const line = "M" + pts.map((p) => p.join(",")).join(" L");
  $("#line").setAttribute("d", line);
  $("#area").setAttribute("d", `${line} L${pts[pts.length - 1][0]},${H} L${pts[0][0]},${H} Z`);
}

function diskRow(d) {
  const used = d.total ? 1 - d.free / d.total : 0;
  const el = document.createElement("div");
  el.className = "block";
  el.innerHTML = `<div class="row"><span class="label"></span><span class="val"></span></div>
    <div class="bar-track meter"><div class="bar-fill disk"></div></div>`;
  el.querySelector(".label").textContent = `Disk ${d.name}`;
  el.querySelector(".val").textContent = `${fmtGB(d.free)} bo'sh / ${fmtGB(d.total)}`;
  const fill = el.querySelector(".bar-fill");
  fill.style.width = `${used * 100}%`;
  if (used > 0.9) fill.classList.add("warn");
  return el;
}

let diskKey = "";
function render(s) {
  cpuHist.push(s.cpu);
  if (cpuHist.length > N) cpuHist.shift();
  drawGraph();
  $("#cpuVal").textContent = `${Math.round(s.cpu)}%`;

  const gb = (b) => (b / GB).toFixed(1);
  $("#memVal").textContent = `${gb(s.mem_used)} / ${Math.round(s.mem_total / GB)} GB`;
  $("#memFill").style.width = `${s.mem_total ? (s.mem_used / s.mem_total) * 100 : 0}%`;

  // Disklar ro'yxati (ko'pi bilan 3 ta) faqat o'zgarganda qayta chiziladi
  const disks = s.disks.slice(0, 3);
  const key = disks.map((d) => `${d.name}:${Math.round(d.free / GB)}`).join("|");
  if (key !== diskKey) {
    diskKey = key;
    const box = $("#disks");
    box.innerHTML = "";
    disks.forEach((d) => box.appendChild(diskRow(d)));
  }

  $("#down").textContent = `↓ ${fmtSpeed(s.down)}`;
  $("#up").textContent = `↑ ${fmtSpeed(s.up)}`;
  $("#temp").textContent = typeof s.temp === "number" ? `${Math.round(s.temp)}°C` : "–";
}
listen("stats", (e) => render(e.payload));
invoke("get_stats").then(render);
