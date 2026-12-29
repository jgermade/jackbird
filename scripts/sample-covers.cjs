#!/usr/bin/env node
// Draws the sample music's covers (samples/, the demo's five tracks), one for each from its title,
// and puts each in its track's ID3v2.3 tag (an APIC frame, in place of the one it had). The other
// frames and the audio stay as they are, byte for byte.
//
//   node scripts/sample-covers.cjs [folder]      (default: samples/)
//
// Given another folder, the covers are written there as images and no track is touched. Needs
// Playwright's Chromium. When a track changes, the size it had goes in samples/index.json's
// `replaces`, so a browser that copied it before takes the new one (src/lib/sources/samples.ts).
//
// See RECORD/2026-11-12.landing-page.WIP.md (2026-12-29).

const fs = require("node:fs");
const path = require("node:path");
const { chromium } = require("playwright");

const samples = path.resolve(__dirname, "../samples");
const out = process.argv[2] ? path.resolve(process.argv[2]) : null;
const SIZE = 600;

const around = (count, draw) => Array.from({ length: count }, (_, i) => draw((360 / count) * i, i)).join("");

/** Each cover, on a square of 600. */
const COVERS = {
  // Its sand running.
  "Against the Hourglass": `
    <rect width="600" height="600" fill="#0f4c4a"/>
    <circle cx="300" cy="300" r="236" fill="#17645f"/>
    <path d="M170 110H430L318 300 430 490H170L282 300Z" fill="#f3e6c8"/>
    <path d="M196 125H404L340 234H260Z" fill="#ee6a24"/>
    <path d="M240 420 300 318 360 420 392 475H208Z" fill="#f3e6c8"/>
    <path d="M208 475 226 444Q300 424 374 444L392 475Z" fill="#ee6a24"/>
    <rect x="296" y="228" width="8" height="212" fill="#ee6a24"/>
    <rect x="146" y="84" width="308" height="28" rx="6" fill="#f2ab27"/>
    <rect x="146" y="488" width="308" height="28" rx="6" fill="#f2ab27"/>`,
  // A parked car at night, a jacket hung at its back window.
  "Jacket in the Car": `
    <rect width="600" height="600" fill="#1d2a4d"/>
    <circle cx="456" cy="128" r="54" fill="#f6dfa4"/>
    <rect y="446" width="600" height="154" fill="#121a33"/>
    <path d="M40 440V356Q42 330 74 324L150 310 214 220Q226 204 248 204H410Q432 204 444 220L500 312Q560 322 562 356V440Z" fill="#f2ab27"/>
    <path d="M190 312 244 240Q250 232 262 232H304V312Z" fill="#a9d3d6"/>
    <path d="M326 232H400Q412 232 418 241L460 312H326Z" fill="#a9d3d6"/>
    <path d="M364 232v12M350 252 364 243 378 252" fill="none" stroke="#1d2a4d" stroke-width="4" stroke-linecap="round"/>
    <path d="M350 250 364 258 378 250 398 262 392 294 384 290V312H344V290L336 294 330 262Z" fill="#d8402b"/>
    <path d="M364 258V312" stroke="#8f2417" stroke-width="4"/>
    <rect x="40" y="372" width="522" height="10" fill="#cf8614"/>
    <rect x="334" y="336" width="34" height="8" rx="4" fill="#8a5a0c"/>
    <rect x="538" y="340" width="24" height="22" rx="6" fill="#fff3cf"/>
    <g fill="#0a0f20"><circle cx="152" cy="440" r="56"/><circle cx="450" cy="440" r="56"/></g>
    <g fill="#c9ced8"><circle cx="152" cy="440" r="26"/><circle cx="450" cy="440" r="26"/></g>`,
  // "Black new engine": a radial one, seven cylinders.
  "Kuroi Shin Kikan": `
    <rect width="600" height="600" fill="#d5341f"/>
    <circle cx="300" cy="300" r="262" fill="#e7492f"/>
    ${around(7, (a) => `<g transform="rotate(${a.toFixed(3)} 300 300)" fill="#141414">
      <rect x="284" y="150" width="32" height="90"/>
      <rect x="256" y="62" width="88" height="14" rx="4"/><rect x="250" y="84" width="100" height="14" rx="4"/>
      <rect x="250" y="106" width="100" height="14" rx="4"/><rect x="254" y="128" width="92" height="14" rx="4"/>
      <rect x="262" y="150" width="76" height="14" rx="4"/><rect x="270" y="60" width="60" height="100"/></g>`)}
    <circle cx="300" cy="300" r="96" fill="#141414"/>
    <circle cx="300" cy="300" r="64" fill="none" stroke="#f3e6c8" stroke-width="6"/>
    ${around(7, (a) => `<circle cx="300" cy="252" r="7" fill="#f3e6c8" transform="rotate(${(a + 25.7).toFixed(3)} 300 300)"/>`)}
    <circle cx="300" cy="300" r="22" fill="#f3e6c8"/>`,
  // Two eyes and a jaw behind the bars.
  "Monologue of a Trapped Beast": `
    <rect width="600" height="600" fill="#3a1c4a"/>
    <path d="M90 600V300Q80 190 128 96L214 178Q300 146 386 178L472 96Q520 190 510 300V600Z" fill="#170a20"/>
    <path d="M176 276Q222 250 262 302 214 326 176 276Z" fill="#f6c53b"/>
    <path d="M424 276Q378 250 338 302 386 326 424 276Z" fill="#f6c53b"/>
    <ellipse cx="222" cy="288" rx="7" ry="19" fill="#170a20"/><ellipse cx="378" cy="288" rx="7" ry="19" fill="#170a20"/>
    <path d="M186 424Q300 384 414 424 400 520 300 528 200 520 186 424Z" fill="#c23b3b"/>
    <path d="M200 420 218 462 238 411ZM258 407 276 446 292 404ZM308 404 324 446 342 407ZM362 411 382 462 400 420Z" fill="#f7efdc"/>
    <g fill="#a78bb8">${[20, 132, 288, 444, 556].map((x) => `<rect x="${x}" width="24" height="600"/>`).join("")}</g>
    <g fill="#cdb7da">${[20, 132, 288, 444, 556].map((x) => `<rect x="${x}" width="8" height="600"/>`).join("")}</g>`,
  // An empty bench before the water.
  "The Bench at the Fountain": `
    <rect width="600" height="600" fill="#bfe0d2"/>
    <circle cx="300" cy="262" r="190" fill="#f7efd6"/>
    <g fill="none" stroke="#3f9fb0" stroke-width="13" stroke-linecap="round">
      <path d="M300 330V96"/><path d="M300 150C286 70 214 80 214 210V318"/><path d="M300 150C314 70 386 80 386 210V318"/>
      <path d="M300 208C270 120 150 130 150 262V318"/><path d="M300 208C330 120 450 130 450 262V318"/></g>
    <rect y="396" width="600" height="204" fill="#5d9c74"/>
    <path d="M272 360H328L342 414H258Z" fill="#225964"/>
    <path d="M104 316H496Q486 370 420 376H180Q114 370 104 316Z" fill="#2c6f7c"/>
    <g fill="#26322c"><rect x="162" y="430" width="14" height="140"/><rect x="424" y="430" width="14" height="140"/><rect x="132" y="520" width="14" height="60"/><rect x="454" y="520" width="14" height="60"/></g>
    <g fill="#b9481f"><rect x="138" y="436" width="324" height="20" rx="5"/><rect x="138" y="466" width="324" height="20" rx="5"/><rect x="120" y="504" width="360" height="24" rx="6"/></g>`
};

const size28 = (n) => Buffer.from([(n >> 21) & 127, (n >> 14) & 127, (n >> 7) & 127, n & 127]);

/** An ID3v2.3 file with `jpeg` as its front cover, its other frames and its audio as they were. */
function withCover(file, jpeg) {
  if (file.toString("latin1", 0, 3) !== "ID3" || file[3] !== 3 || file[5] !== 0) throw new Error("not a plain ID3v2.3 tag");
  const end = 10 + ((file[6] << 21) | (file[7] << 14) | (file[8] << 7) | file[9]);
  const frames = [];
  for (let at = 10; at + 10 <= end && file[at] !== 0; ) {
    const next = at + 10 + file.readUInt32BE(at + 4);
    if (file.toString("latin1", at, at + 4) !== "APIC") frames.push(file.subarray(at, next));
    at = next;
  }
  const picture = Buffer.concat([Buffer.from("\0image/jpeg\0\x03\0", "latin1"), jpeg]);
  const head = Buffer.alloc(10);
  head.write("APIC", "latin1");
  head.writeUInt32BE(picture.length, 4);
  const body = Buffer.concat([...frames, head, picture]);
  return Buffer.concat([Buffer.from("ID3\x03\0\0", "latin1"), size28(body.length), body, file.subarray(end)]);
}

async function main() {
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: SIZE, height: SIZE } });
  if (out) fs.mkdirSync(out, { recursive: true });
  for (const [title, art] of Object.entries(COVERS)) {
    await page.setContent(`<body style="margin:0"><svg width="${SIZE}" height="${SIZE}" viewBox="0 0 600 600" style="display:block" xmlns="http://www.w3.org/2000/svg">${art}</svg>`);
    const jpeg = await page.screenshot({ type: "jpeg", quality: 88 });
    if (out) fs.writeFileSync(path.join(out, `${title}.jpg`), jpeg);
    else {
      const file = path.join(samples, `${title}.mp3`);
      fs.writeFileSync(file, withCover(fs.readFileSync(file), jpeg));
    }
    console.log(`${title}: ${Math.round(jpeg.length / 1024)} KB`);
  }
  await browser.close();
}

main().catch((error) => {
  console.error(error);
  process.exit(1);
});
