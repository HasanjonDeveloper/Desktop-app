# Pill Panel

Windows 11 taskbari ustida suzib turadigan ixcham "pill" panel: ilovalar, hozir ijro etilayotgan musiqa,
tizim ko'rsatkichlari (CPU, RAM, disk) va soat. Dizayn: Figma'dagi "Taskbar ilovasi – pill panel dizayni".

Ilova asl taskbarni almashtirmaydi va tizim fayllari yoki reyestrga tegmaydi. U oddiy dastur:
o'zining shaffof oynalarini ochadi, yopsangiz hammasi joyiga qaytadi.

## Imkoniyatlar

- **Ilovalar:** Fayllar, brauzer, VS Code, Terminal, Telegram. `+` bilan istalgan `.exe` qo'shiladi,
  ikonkada sichqonchaning o'ng tugmasi bilan olib tashlanadi. Ro'yxat
  `%APPDATA%\uz.hasanjon.pillpanel\apps.json` faylida turadi.
- **Media:** brauzer, Spotify, Media Player va boshqalarda o'ynayotgan qo'shiq; pauza, oldingi, keyingi.
  Media bo'lagi bosilsa katta pleyer ochiladi: aralash, takrorlash, qo'shiq joyi va tizim ovozi.
- **Tizim:** kursor olib borilsa protsessor grafigi (60 soniya), xotira, disklar, internet tezligi, harorat.
- **Pin (qadash):** media va tizim panelining burchagidagi tugma. Qadalsa, panel barcha oynalar ustida
  turadi. Qayta bosilsa, odatiy holatga qaytadi va boshqa joy bosilganda yopiladi.
- **Panelni qadash:** soat yonidagi pin. Qadalmagan panel oddiy oyna kabi boshqa dasturlar ortida
  qoladi, qadalsa barcha oynalar ustida turadi. Tray menyusida ham bor.
- **Swipe:** media bo'lagida chapga suring = keyingi qo'shiq, o'ngga = oldingi. G'ildirak bilan ovoz o'zgaradi.
- **Tepadan tushadigan xabar:** qo'shiq almashganda ekran tepasidan kichik xabar tushadi.
- **Avtomatik yangilash:** ishga tushganda GitHub'dagi so'nggi relizni tekshiradi, "Yangilash bor" deb
  so'raydi va rozi bo'lsangiz o'rnatadi. Fayl imzosi tekshiriladi.

## O'rnatish va o'chirish

1. Releases bo'limidan `PillPanel_..._x64-setup.exe` faylini yuklab, ishga tushiring.
   Fayl imzolanmagani uchun Windows SmartScreen ogohlantiradi: "Подробнее / More info" → "Run anyway".
2. Panelni yashirish, yangilanishni tekshirish va chiqish: soat yonidagi tray ikonkasi menyusi.
3. O'chirish: Sozlamalar → Ilovalar → O'rnatilgan ilovalar → Pill Panel → O'chirish.

## Dasturchilar uchun

- Tauri v2 (Rust + HTML/CSS/JS, freymvorksiz). Front-end: `src/`, Rust: `src-tauri/src/`.
- Yig'ish GitHub Actions'da (`.github/workflows/build.yml`), Windows runner'da.
  `v*` tegi qo'yilsa, reliz va yangilash uchun `latest.json` yaratiladi.
- Yangilash imzosi uchun `TAURI_SIGNING_PRIVATE_KEY` va `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`
  repository secret sifatida saqlanadi. Yopiq kalit repoda yo'q.
