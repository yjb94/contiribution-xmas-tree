#!/usr/bin/env node
// Drives the tree's 3D scene in real headless Chrome and judges it from CDP screenshots of the
// canvas. Run it through scene-live.sh, which builds and serves the site first.
//   node scene-live.mjs <origin> <githubUser> <evidenceDir>
// Exit 0 when every check passes.
import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import zlib from "node:zlib";

const [ORIGIN, USER, OUT] = process.argv.slice(2);
const CHROME = process.env.VERIFY_CHROME || "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
const URL = `${ORIGIN}/tree?userName=${encodeURIComponent(USER)}`;
// Per channel. The canvas writes the cell's own 8-bit colour, so a match is exact; 2 leaves room
// for one rounding step in the compositor without letting a shaded face (at least 14 % darker) pass.
const TOLERANCE = 2;
// Share of the canvas's pixels that may differ by more than TOLERANCE and still count as the same picture.
const SAME = 0.001;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const results = [];
const judge = (ok, what) => { results.push(ok); console.log(`${ok ? "PASS" : "FAIL"} ${what}`); return ok; };

function png(buffer) {
  let at = 8, width = 0, height = 0, channels = 0;
  const data = [];
  while (at < buffer.length) {
    const length = buffer.readUInt32BE(at), type = buffer.toString("ascii", at + 4, at + 8);
    const body = buffer.subarray(at + 8, at + 8 + length);
    if (type === "IHDR") {
      width = body.readUInt32BE(0); height = body.readUInt32BE(4);
      if (body[8] !== 8 || body[12] !== 0 || ![2, 6].includes(body[9])) throw new Error("unexpected PNG layout");
      channels = body[9] === 6 ? 4 : 3;
    }
    if (type === "IDAT") data.push(body);
    at += 12 + length;
  }
  const raw = zlib.inflateSync(Buffer.concat(data)), stride = width * channels;
  const rgb = Buffer.alloc(width * height * 3);
  let previous = Buffer.alloc(stride);
  for (let y = 0; y < height; y++) {
    const filter = raw[y * (stride + 1)];
    const line = Buffer.from(raw.subarray(y * (stride + 1) + 1, (y + 1) * (stride + 1)));
    for (let i = 0; i < stride; i++) {
      const a = i >= channels ? line[i - channels] : 0, b = previous[i], c = i >= channels ? previous[i - channels] : 0;
      const p = a + b - c, pa = Math.abs(p - a), pb = Math.abs(p - b), pc = Math.abs(p - c);
      const predicted = [0, a, b, (a + b) >> 1, pa <= pb && pa <= pc ? a : pb <= pc ? b : c][filter];
      line[i] = (line[i] + predicted) & 255;
    }
    for (let x = 0; x < width; x++) line.copy(rgb, (y * width + x) * 3, x * channels, x * channels + 3);
    previous = line;
  }
  return { width, height, rgb };
}

const differing = (a, b) => {
  let n = 0;
  for (let i = 0; i < a.rgb.length; i += 3) {
    if (Math.max(Math.abs(a.rgb[i] - b.rgb[i]), Math.abs(a.rgb[i + 1] - b.rgb[i + 1]), Math.abs(a.rgb[i + 2] - b.rgb[i + 2])) > TOLERANCE) n++;
  }
  return n / (a.width * a.height);
};
const percent = (share) => `${(share * 100).toFixed(2)} %`;

async function browser(flags) {
  const profile = fs.mkdtempSync(path.join(os.tmpdir(), "xmas-scene-"));
  const chrome = spawn(CHROME, ["--headless=new", "--remote-debugging-port=0", `--user-data-dir=${profile}`, "--no-first-run",
    "--window-size=540,1400", "--force-device-scale-factor=1", "--force-color-profile=srgb", "--hide-scrollbars", ...flags, "about:blank"], { stdio: "ignore" });
  const portFile = `${profile}/DevToolsActivePort`;
  for (let i = 0; i < 100 && !fs.existsSync(portFile); i++) await sleep(100);
  const [port, wsPath] = fs.readFileSync(portFile, "utf8").trim().split("\n");
  const ws = new WebSocket(`ws://127.0.0.1:${port}${wsPath}`);
  await new Promise((r) => (ws.onopen = r));
  let id = 0, sessionId;
  const pending = new Map();
  ws.onmessage = (m) => { const d = JSON.parse(m.data); if (d.id && pending.has(d.id)) { pending.get(d.id)(d); pending.delete(d.id); } };
  const send = (method, params = {}) => new Promise((res) => { pending.set(++id, (d) => res(d.result ?? d)); ws.send(JSON.stringify({ id, method, params, ...(sessionId ? { sessionId } : {}) })); });
  const { targetId } = await send("Target.createTarget", { url: "about:blank" });
  ({ sessionId } = await send("Target.attachToTarget", { targetId, flatten: true }));
  await send("Emulation.setFocusEmulationEnabled", { enabled: true });
  const ev = async (expression) => (await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true })).result?.value;
  const close = async () => { chrome.kill(); await sleep(500); fs.rmSync(profile, { recursive: true, force: true }); };
  return { send, ev, close };
}

// Every box of the grid in this page: its colour and centre, read from the DOM the app drew.
const READ_GRID = `(() => {
  const rows = [...document.querySelector('[data-testid="grid"] > :first-child').children];
  return rows.map((row) => [...row.children].map((cell) => {
    const r = cell.getBoundingClientRect();
    return { rgb: getComputedStyle(cell).backgroundColor.match(/\\d+/g).slice(0, 3).map(Number), x: r.x + r.width / 2, y: r.y + r.height / 2 };
  }));
})()`;
const STATS = `(document.body.innerText.match(/(Total Contributions|Green days|Snowy days): \\d+/g) ?? [])`;
const stat = (stats, name) => Number(stats.find((s) => s.startsWith(name))?.match(/\d+/)?.[0]);
// What the scene says it shows, as the canvas describes itself to assistive technology.
const DESCRIPTION = `document.querySelector('[data-testid="scene"]')?.getAttribute("aria-description") ?? ""`;
// The snowflake's colour as the scene writes a face that looks straight at the light or the eye.
const SNOW = [0xeb, 0xed, 0xf0];
const rect = (testId) => `(() => { const r = document.querySelector('[data-testid="${testId}"]').getBoundingClientRect(); return { x: r.x, y: r.y, width: r.width, height: r.height }; })()`;

async function open(page) {
  await page.send("Page.navigate", { url: URL });
  for (let i = 0; i < 150; i++) {
    // An evaluation that lands mid-navigation answers nothing.
    if ((await page.ev(STATS))?.length === 3 && (await page.ev(READ_GRID))?.length) return true;
    await sleep(200);
  }
  return false;
}

// Polls the scene's description until it matches; the scene announces its state, so nothing
// here waits a fixed time.
async function until(page, pattern, seconds) {
  for (let i = 0; i < seconds * 10; i++) {
    const description = await page.ev(DESCRIPTION);
    if (pattern.test(description)) return description;
    await sleep(100);
  }
  return null;
}

// Where the snow's lit faces are in a screenshot: how many pixels and their mean position.
function snowIn(image) {
  let n = 0, x = 0, y = 0, top = Infinity;
  for (let i = 0; i < image.rgb.length; i += 3) {
    if ([0, 1, 2].every((c) => Math.abs(image.rgb[i + c] - SNOW[c]) <= TOLERANCE)) {
      const p = i / 3;
      n++; x += p % image.width; y += Math.floor(p / image.width); top = Math.min(top, Math.floor(p / image.width));
    }
  }
  return { n, x: x / n, y: y / n, top };
}

async function shot(page, box, name) {
  const { data } = await page.send("Page.captureScreenshot", { format: "png", clip: { ...box, scale: 1 } });
  const bytes = Buffer.from(data, "base64");
  if (name) fs.writeFileSync(path.join(OUT, name), bytes);
  return png(bytes);
}

// Screenshots until two in a row match: the scene has stopped moving.
async function settled(page, box, name) {
  let last = await shot(page, box);
  for (let i = 0; i < 40; i++) {
    await sleep(150);
    const next = await shot(page, box);
    if (differing(last, next) === 0) return shot(page, box, name);
    last = next;
  }
  return null;
}

// Every cell centre of the screenshot against the grid's colour for that cell.
function compare(image, grid, box) {
  const sky = grid[0][0].rgb.join();
  let filled = 0, filledOk = 0, all = 0, allOk = 0, worst = 0;
  for (const row of grid) for (const cell of row) {
    const x = Math.floor(cell.x - box.x), y = Math.floor(cell.y - box.y), at = (y * image.width + x) * 3;
    const off = Math.max(...[0, 1, 2].map((c) => Math.abs(image.rgb[at + c] - cell.rgb[c])));
    const ok = off <= TOLERANCE;
    all++; allOk += ok;
    if (cell.rgb.join() !== sky) { filled++; filledOk += ok; worst = Math.max(worst, off); }
  }
  return { filled, filledOk, all, allOk, worst };
}

async function withWebGpu() {
  const page = await browser(["--enable-unsafe-webgpu"]);
  try {
    if (!judge(await open(page), `the tree loaded for ${USER} (is GITHUB_TOKEN valid? run doctor.sh)`)) return;
    console.log("stats:", JSON.stringify(await page.ev(STATS)));
    const grid = await page.ev(READ_GRID);
    // Only the canvas may draw what is judged: the box grid beneath it and the falling snow are hidden.
    await page.ev(`document.head.append(Object.assign(document.createElement("style"), { textContent: '[data-testid="grid"] > :not([data-testid="scene"]) { visibility: hidden !important; }' }))`);
    const box = await page.ev(rect("scene"));
    const presented = await page.ev(`(async () => { for (let i = 0; i < 100; i++) { const c = document.querySelector('[data-testid="scene"] canvas'); if (c && getComputedStyle(c).visibility === "visible") return true; await new Promise((r) => setTimeout(r, 100)); } return false; })()`);
    judge(presented, "the canvas presented a frame (WebGPU drew)");

    const stats = await page.ev(STATS);
    const falling = await until(page, /snowflakes falling/, 10);
    const flakes = Number(falling?.match(/(\d+) snowflakes/)?.[1]);
    // The flakes start above the canvas: wait until one shows, then look again a moment later.
    let before = null;
    for (let i = 0; i < 100 && !before; i++) {
      const image = await shot(page, box);
      if (snowIn(image).n > 0) before = image; else await sleep(100);
    }
    if (before) savePng(path.join(OUT, "6-snow-falling.png"), before);
    await sleep(250);
    const later = await shot(page, box);
    const moved = before ? differing(before, later) : 0;
    const green = stat(stats, "Green days"), snowy = stat(stats, "Snowy days");
    judge(flakes === 365 - green && flakes === snowy && moved > 0,
      `6. snow falls in the scene: ${flakes} snowflakes for 365 - ${green} green days (Snowy days: ${snowy}); ${percent(moved)} of pixels changed in 250 ms while falling (6-snow-falling.png)`);
    const landed = await until(page, /snowflakes on the ground/, 40);
    const start = await settled(page, box, "1-3d.png");
    judge(landed !== null && start !== null,
      `7. the snow settles and the scene stops: announced "${landed}", then two screenshots 150 ms apart were identical`);
    const colours = new Set();
    for (let i = 0; i < start.rgb.length; i += 3) colours.add((start.rgb[i] << 16) | (start.rgb[i + 1] << 8) | start.rgb[i + 2]);
    judge(colours.size > 1, `1. the 3D canvas is drawn: ${colours.size} distinct colours (1-3d.png)`);

    const click = async () => {
      for (const type of ["mousePressed", "mouseReleased"]) {
        await page.send("Input.dispatchMouseEvent", { type, x: box.x + box.width / 2, y: box.y + box.height / 2, button: "left", clickCount: 1 });
      }
    };
    await click();
    const frames = [];
    const began = Date.now();
    while (Date.now() - began < 2500) frames.push({ ms: Date.now() - began, image: await shot(page, box) });
    const flat = await settled(page, box, "3-flat.png");
    console.log("aria-pressed after the first click:", await page.ev(`document.querySelector('[data-testid="scene"]').getAttribute("aria-pressed")`));
    fs.mkdirSync(path.join(OUT, "2-frames"));
    for (const f of frames) {
      f.fromStart = differing(f.image, start);
      f.fromFlat = differing(f.image, flat);
      savePng(path.join(OUT, "2-frames", `${String(f.ms).padStart(4, "0")}ms.png`), f.image);
    }
    console.log("frames (ms: differs from 3D / from flat):", frames.map((f) => `${f.ms}: ${percent(f.fromStart)} / ${percent(f.fromFlat)}`).join(", "));
    const middle = frames.filter((f) => f.fromStart > 0.01 && f.fromFlat > 0.01);
    const distinct = middle.filter((f, i) => i === 0 || differing(f.image, middle[i - 1].image) > SAME);
    if (middle.length) savePng(path.join(OUT, "2-middle.png"), middle[Math.floor(middle.length / 2)].image);
    judge(distinct.length >= 2,
      `2. the turn to flat is smooth: ${distinct.length} distinct in-between frames of ${frames.length} captured over ${frames.at(-1)?.ms ?? 0} ms, each over 1 % away from both ends (2-middle.png)`);

    const flatCheck = compare(flat, grid, box);
    judge(flatCheck.filledOk === flatCheck.filled && flatCheck.filled > 0,
      `3. flat view matches the box grid: ${flatCheck.filledOk}/${flatCheck.filled} filled cells within ${TOLERANCE} per channel (worst ${flatCheck.worst}); all cells ${flatCheck.allOk}/${flatCheck.all} (3-flat.png)`);

    const deepSnow = snowIn(start), flatSnow = snowIn(flat);
    const lastRow = grid.at(-1)[0], cellHeight = lastRow.y - grid.at(-2)[0].y;
    const flatInRow = flatSnow.top >= lastRow.y - box.y - cellHeight / 2;
    const shift = Math.hypot(deepSnow.x - flatSnow.x, deepSnow.y - flatSnow.y);
    judge(deepSnow.n > 0 && flatSnow.n > 0 && flatInRow && shift > cellHeight,
      `8. the settled snow turns with the view: ${deepSnow.n} snow pixels about (${deepSnow.x.toFixed(0)}, ${deepSnow.y.toFixed(0)}) in 3D, ${flatSnow.n} about (${flatSnow.x.toFixed(0)}, ${flatSnow.y.toFixed(0)}) flat, all flat ones in the bottom row: ${flatInRow}; moved ${shift.toFixed(0)} px`);

    await click();
    const back = await settled(page, box, "4-3d-again.png");
    const off = differing(back, start);
    judge(off <= SAME, `4. a second click returns the 3D view: ${percent(off)} of pixels differ from 1-3d.png (limit ${percent(SAME)}) (4-3d-again.png)`);

    await page.send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-reduced-motion", value: "reduce" }] });
    await sleep(300);
    await click();
    const quick = [];
    const reduced = Date.now();
    while (Date.now() - reduced < 800) quick.push(await shot(page, box));
    const between = quick.filter((image) => differing(image, start) > 0.01 && differing(image, flat) > 0.01).length;
    const last = differing(quick.at(-1), flat);
    judge(between === 0 && last <= SAME,
      `Reduce Motion: a click lands flat at once: ${between} in-between frames of ${quick.length}, the last ${percent(last)} away from 3-flat.png`);
  } finally {
    await page.close();
  }
}

async function withoutWebGpu() {
  const page = await browser(["--disable-features=WebGPUService"]);
  try {
    if (!judge(await open(page), "the tree loaded without WebGPU")) return;
    await sleep(8000);
    const stats = await page.ev(STATS);
    const grid = await page.ev(READ_GRID);
    const snowy = stat(stats, "Snowy days");
    const flakes = await page.ev(`document.querySelectorAll('[data-testid^="tree-flake-"]').length`);
    const inert = await page.ev(`document.querySelector('[data-testid="scene"]').inert`);
    await page.ev(`document.head.append(Object.assign(document.createElement("style"), { textContent: '[data-testid^="tree-flake-"] { visibility: hidden !important; }' }))`);
    const box = await page.ev(rect("grid"));
    const seen = compare(await shot(page, box, "5-no-webgpu-grid.png"), grid, box);
    await page.send("Page.captureScreenshot", { format: "png" }).then(({ data }) => fs.writeFileSync(path.join(OUT, "5-no-webgpu-page.png"), Buffer.from(data, "base64")));
    judge(seen.allOk === seen.all && stats.length === 3 && flakes === snowy && inert === true,
      `5. without WebGPU the box grid shows (${seen.allOk}/${seen.all} cells), ${stats.length} stats lines ${JSON.stringify(stats)}, ${flakes} snowflakes for ${snowy} snowy days, toggle inert: ${inert} (5-no-webgpu-page.png)`);
  } finally {
    await page.close();
  }
}

function savePng(file, { width, height, rgb }) {
  const raw = Buffer.alloc((width * 3 + 1) * height);
  for (let y = 0; y < height; y++) rgb.copy(raw, y * (width * 3 + 1) + 1, y * width * 3, (y + 1) * width * 3);
  const chunk = (type, body) => {
    const head = Buffer.alloc(8); head.writeUInt32BE(body.length); head.write(type, 4, "ascii");
    const crc = Buffer.alloc(4); crc.writeUInt32BE(zlib.crc32(Buffer.concat([Buffer.from(type, "ascii"), body])) >>> 0);
    return Buffer.concat([head, body, crc]);
  };
  const header = Buffer.alloc(13); header.writeUInt32BE(width); header.writeUInt32BE(height, 4); header[8] = 8; header[9] = 2;
  fs.writeFileSync(file, Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk("IHDR", header), chunk("IDAT", zlib.deflateSync(raw)), chunk("IEND", Buffer.alloc(0))]));
}

await withWebGpu();
await withoutWebGpu();
const failed = results.filter((ok) => !ok).length;
console.log(failed ? `scene-live: ${failed} FAIL` : "scene-live: all PASS");
process.exit(failed ? 1 : 0);
