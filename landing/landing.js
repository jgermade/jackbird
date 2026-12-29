// The landing's few moving parts: the tone's selector (the system's, light or dark, remembered),
// the look's (Deck or Colibrí: the page, its screenshots and the embedded apps follow both) and the tab's icon lit like the display, as in the
// app (src/lib/favicon.ts).

const root = document.documentElement;
const KEY = "jackbird-landing-tone";

// ---- the tone -----------------------------------------------------------------------------

const toneKeys = [...document.querySelectorAll(".tone")];
const systemDark = matchMedia("(prefers-color-scheme: dark)");

/** What is chosen: "light", "dark", or "auto" (nothing kept: the system's). */
function chosenTone() {
  let saved = null;
  try { saved = localStorage.getItem(KEY); } catch {}
  return saved === "light" || saved === "dark" ? saved : "auto";
}

/** The chosen key down, the only one in the tab order; the tab's icon in the tone. */
function showTone() {
  const chosen = chosenTone();
  for (const key of toneKeys) {
    const on = key.dataset.choice === chosen;
    key.setAttribute("aria-checked", String(on));
    key.tabIndex = on ? 0 : -1;
  }
  drawFavicon();
}

/** Takes a choice: kept (automatic keeps nothing), the page turned to it, the embedded apps told. */
function chooseTone(choice) {
  try {
    if (choice === "auto") localStorage.removeItem(KEY);
    else localStorage.setItem(KEY, choice);
  } catch {}
  root.dataset.theme = choice === "auto" ? (systemDark.matches ? "dark" : "light") : choice;
  showTone();
  tellTone();
}

for (const key of toneKeys) {
  key.addEventListener("click", () => chooseTone(key.dataset.choice));
  // Left and right (and up and down) move the choice, as a group of radio buttons does.
  key.addEventListener("keydown", (event) => {
    const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[event.key];
    if (!step) return;
    event.preventDefault();
    const next = toneKeys[(toneKeys.indexOf(key) + step + toneKeys.length) % toneKeys.length];
    chooseTone(next.dataset.choice);
    next.focus();
  });
}

// ---- the look -----------------------------------------------------------------------------

const LOOK_KEY = "jackbird-landing-look";
/** Where the app keeps its own look (src/lib/storage.ts): the demo is of this same origin. */
const APP_LOOK_KEY = "jackbird.look";
const lookKeys = [...document.querySelectorAll("[data-look-choice]")];

function showLook() {
  for (const key of lookKeys) {
    const on = key.dataset.lookChoice === root.dataset.look;
    key.setAttribute("aria-checked", String(on));
    key.tabIndex = on ? 0 : -1;
  }
  drawFavicon();
}

/** Takes a look: kept, the page turned to it, the embedded apps told (what plays goes on). */
function chooseLook(look) {
  try { localStorage.setItem(LOOK_KEY, look); } catch {}
  root.dataset.look = look;
  showLook();
  tellLook();
}

for (const key of lookKeys) {
  key.addEventListener("click", () => chooseLook(key.dataset.lookChoice));
  key.addEventListener("keydown", (event) => {
    const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[event.key];
    if (!step) return;
    event.preventDefault();
    const next = lookKeys[(lookKeys.indexOf(key) + step + lookKeys.length) % lookKeys.length];
    chooseLook(next.dataset.lookChoice);
    next.focus();
  });
}

// The demo opens in the look chosen here, unless one is kept there already.
for (const link of document.querySelectorAll("[data-demo]")) {
  link.addEventListener("click", () => {
    try {
      if (root.dataset.look === "colibri" && !localStorage.getItem(APP_LOOK_KEY)) localStorage.setItem(APP_LOOK_KEY, "colibri");
    } catch {}
  });
}

// ---- the tab's icon -----------------------------------------------------------------------

const logo = new Image();
logo.src = "./brand/jackbird-metal.svg";
const SIZE = 64;

function drawFavicon() {
  if (!logo.complete || !logo.naturalWidth) return;
  const style = getComputedStyle(root);
  const ground = style.getPropertyValue("--mm-display-bg").trim();
  const ink = style.getPropertyValue("--mm-display-fg").trim();
  const glows = style.getPropertyValue("--mm-display-glow").trim() !== "none";

  const shape = document.createElement("canvas");
  shape.width = shape.height = SIZE;
  const s = shape.getContext("2d");
  const box = SIZE * .72;
  const scale = Math.min(box / logo.naturalWidth, box / logo.naturalHeight);
  const w = logo.naturalWidth * scale;
  const h = logo.naturalHeight * scale;
  s.drawImage(logo, (SIZE - w) / 2, (SIZE - h) / 2, w, h);
  s.globalCompositeOperation = "source-in";
  s.fillStyle = ink;
  s.fillRect(0, 0, SIZE, SIZE);

  const icon = document.createElement("canvas");
  icon.width = icon.height = SIZE;
  const c = icon.getContext("2d");
  c.fillStyle = ground;
  c.beginPath();
  c.roundRect(0, 0, SIZE, SIZE, SIZE * .2);
  c.fill();
  if (glows) {
    c.shadowColor = ink;
    c.shadowBlur = SIZE * .08;
  }
  c.drawImage(shape, 0, 0);

  const link = document.querySelector('link[rel="icon"]');
  link.type = "image/png";
  link.href = icon.toDataURL("image/png");
}
logo.addEventListener("load", drawFavicon);

// The system's tone, followed while the choice is automatic.
systemDark.addEventListener("change", () => {
  if (chosenTone() === "auto") chooseTone("auto");
});

showTone();
showLook();

// ---- get it: the tabs ---------------------------------------------------------------------

const tabs = [...document.querySelectorAll('.tabs [role="tab"]')];

function showTab(tab) {
  for (const one of tabs) {
    const on = one === tab;
    one.setAttribute("aria-selected", String(on));
    one.tabIndex = on ? 0 : -1;
    document.getElementById(one.getAttribute("aria-controls")).hidden = !on;
  }
}

for (const tab of tabs) {
  tab.addEventListener("click", () => showTab(tab));
  // Left and right move between the tabs, as a tab list does.
  tab.addEventListener("keydown", (event) => {
    if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
    const next = tabs[(tabs.indexOf(tab) + (event.key === "ArrowRight" ? 1 : tabs.length - 1)) % tabs.length];
    showTab(next);
    next.focus();
    event.preventDefault();
  });
}
// A link to a tab's panel (#downloads, #server) opens it, then goes to it: a hidden one has no place.
function followHash() {
  const tab = tabs.find((one) => `#${one.getAttribute("aria-controls")}` === location.hash);
  if (!tab) return;
  showTab(tab);
  document.getElementById("platforms").scrollIntoView();
}
window.addEventListener("hashchange", followHash);
followHash();
// The same link pressed again, its hash already in the address.
for (const link of document.querySelectorAll('a[href="#downloads"], a[href="#server"]')) {
  link.addEventListener("click", () => {
    if (link.hash === location.hash) followHash();
  });
}

// ---- get it: this device's download, and the latest release's files -------------------------

/** The system this browser runs on, as the downloads name it; null where there is no app for it. */
function thisSystem() {
  const agent = navigator.userAgent;
  if (/Android/i.test(agent)) return "android";
  if (/iPhone|iPad|iPod/i.test(agent)) return null;
  // An iPad asks for the desktop site as a Mac: its touch gives it away.
  if (/Macintosh|Mac OS X/i.test(agent)) return navigator.maxTouchPoints > 1 ? null : "mac";
  if (/Windows/i.test(agent)) return "windows";
  if (/Linux|X11|CrOS/i.test(agent)) return "linux";
  return null;
}

const megabytes = (bytes) => `${Math.max(1, Math.round(bytes / 1e6))} MB`;

// This device's first: its first download (an AppImage before a .deb), with a ribbon.
const system = thisSystem();
const downloads = document.querySelector(".downloads");
const mine = system && downloads?.querySelector(`.download[data-os="${system}"]`);
if (mine) {
  mine.classList.add("mine");
  mine.dataset.ribbon = "Detected";
  downloads.prepend(mine);
}

// The latest release's files, by name: each link to its file, with its size; on any failure the
// links stay on the release's page.
fetch("https://api.github.com/repos/jgermade/jackbird/releases/latest", { headers: { Accept: "application/vnd.github+json" } })
  .then((response) => (response.ok ? response.json() : Promise.reject(new Error(String(response.status)))))
  .then((release) => {
    const assets = release.assets ?? [];
    for (const link of document.querySelectorAll("[data-asset]")) {
      const pattern = new RegExp(link.dataset.asset);
      const asset = assets.find((one) => pattern.test(one.name));
      if (!asset) continue;
      link.href = asset.browser_download_url;
      const file = link.querySelector(".file");
      if (file) file.textContent = `${file.textContent} · ${megabytes(asset.size)}`;
    }
    const version = document.querySelector(".release");
    if (version && release.tag_name) version.textContent = `jackbird ${release.tag_name}.`;
  })
  .catch(() => {});

// ---- the demo: its captures, then the demo itself ---------------------------------------------

const stage = document.querySelector(".stage");

// A capture that does not load (a release from before it, or a local build without the release's
// captures) is left out: its frame keeps its size, empty, until the demo draws in it.
for (const img of document.querySelectorAll(".stage .frame img, .handset img")) {
  img.addEventListener("error", () => img.remove(), { once: true });
}

/** The embedded apps: the windows on the stage, and the phone's. */
const lives = [];

/** The landing page's tone, to the embedded apps. */
function tellTone() {
  for (const live of lives) live.contentWindow?.postMessage({ type: "jackbird:tone", tone: root.dataset.theme === "dark" ? "dark" : "light" }, location.origin);
}

/** The look, to the embedded apps. */
function tellLook() {
  for (const live of lives) live.contentWindow?.postMessage({ type: "jackbird:look", look: root.dataset.look }, location.origin);
}

/**
 * The app itself in `into` (within `place`), over its captures: hidden, and they shown, until it says
 * it has drawn its music (`jackbird:drawn`, src/main.ts); a page loaded but drawing slowly shows
 * itself anyway after a while. Shown on the frame's load alone, the half-drawn app let the captures
 * through it.
 */
function embedApp(place, into, kind, title) {
  const live = document.createElement("iframe");
  live.className = "live";
  live.title = title;
  live.allow = "autoplay";
  live.src = `./demo/?embed${kind ? `=${kind}` : ""}&lang=en&look=${root.dataset.look}&tone=${root.dataset.theme === "dark" ? "dark" : "light"}`;
  const show = () => {
    // Chosen while it loaded, before it listened.
    tellTone();
    tellLook();
    place.classList.add("live-on");
  };
  window.addEventListener("message", (event) => {
    if (event.origin === location.origin && event.source === live.contentWindow && event.data?.type === "jackbird:drawn") show();
  });
  live.addEventListener("load", () => setTimeout(show, 15000), { once: true });
  into.append(live);
  lives.push(live);
}

// On a computer the app itself takes its captures' place as the page loads: the windows in the
// stage's frame, and the app as a phone draws it in the phone's picture. A phone keeps the captures.
if (matchMedia("(min-width: 901px)").matches) {
  const frame = stage?.querySelector(".frame");
  if (stage && frame) embedApp(stage, frame, "", "jackbird, with the sample music");
  const handset = document.querySelector(".handset");
  if (handset) embedApp(handset, handset, "phone", "jackbird on a phone, with the sample music");
}

// The two are one player: the phone follows the windows' (src/lib/mirror.ts), so nothing here
// needs to keep them apart.

// The embedded app asked for a folder: the demo is where one opens.
const invite = stage?.querySelector(".invite");
window.addEventListener("message", (event) => {
  if (event.origin !== location.origin || event.data?.type !== "jackbird:demo" || !invite) return;
  invite.hidden = false;
  invite.querySelector("a")?.focus();
});
invite?.querySelector("[data-close]")?.addEventListener("click", () => {
  invite.hidden = true;
});
