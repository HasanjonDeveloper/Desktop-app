// Tepadan tushadigan xabar: 4 soniya ko'rinadi, keyin yuqoriga chiqib yashirinadi.
const box = $("#toast");
let timer = null;

function hideToast() {
  box.classList.remove("show");
  box.classList.add("hide");
  setTimeout(() => invoke("hide_popup", { name: "toast" }), 360);
}

listen("toast", (e) => {
  const t = e.payload;
  $("#tLabel").textContent = t.kind === "music" ? "Hozir ijro etilmoqda" : "Pill Panel";
  $("#tTitle").textContent = t.title || "";
  $("#tBody").textContent = t.body || "";
  $("#tImg").hidden = !t.art;
  $("#tIcon").hidden = !!t.art;
  if (t.art) $("#tImg").src = t.art;

  box.classList.remove("show", "hide");
  void box.offsetWidth;
  box.classList.add("show");
  clearTimeout(timer);
  timer = setTimeout(hideToast, 4000);
});

box.addEventListener("click", () => { clearTimeout(timer); hideToast(); });
