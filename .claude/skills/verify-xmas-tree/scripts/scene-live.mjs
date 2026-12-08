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
  const pending = new Map(), listeners = [];
  ws.onmessage = (m) => {
    const d = JSON.parse(m.data);
    if (d.id && pending.has(d.id)) { pending.get(d.id)(d); pending.delete(d.id); }
    if (d.method) for (const [method, fn] of listeners) if (method === d.method) fn(d.params);
  };
  const send = (method, params = {}) => new Promise((res) => { pending.set(++id, (d) => res(d.result ?? d)); ws.send(JSON.stringify({ id, method, params, ...(sessionId ? { sessionId } : {}) })); });
  const { targetId } = await send("Target.createTarget", { url: "about:blank" });
  ({ sessionId } = await send("Target.attachToTarget", { targetId, flatten: true }));
  await send("Emulation.setFocusEmulationEnabled", { enabled: true });
  const ev = async (expression) => (await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true })).result?.value;
  const close = async () => { chrome.kill(); await sleep(500); fs.rmSync(profile, { recursive: true, force: true }); };
  const on = (method, fn) => listeners.push([method, fn]);
  return { send, ev, on, close };
}

// The body of the page's first response from a URL that matches, as JSON.
async function capture(page, pattern) {
  await page.send("Network.enable");
  return new Promise((resolve) => {
    // A CORS preflight answers the same URL first, without a body.
    const requests = new Set();
    page.on("Network.responseReceived", (e) => { if (e.type !== "Preflight" && pattern.test(e.response.url)) requests.add(e.requestId); });
    page.on("Network.loadingFinished", async (e) => {
      if (!requests.has(e.requestId)) return;
      const { body, base64Encoded } = await page.send("Network.getResponseBody", { requestId: e.requestId });
      if (typeof body === "string") resolve(JSON.parse(base64Encoded ? Buffer.from(body, "base64").toString() : body));
    });
  });
}

// The calendar GitHub answered: each day's week, weekday and level. The first week starts on the
// year's first day, so it lines up with the bottom of the others; a day with contributions that
// GitHub ranks NONE is drawn as the first level, as the app draws it.
function calendarOf(reply) {
  const weeks = reply?.data?.user?.contributionsCollection?.contributionCalendar?.weeks ?? [];
  return weeks.flatMap((w, week) => w.contributionDays.map((d, i) => ({
    week, weekday: (week === 0 ? 7 - w.contributionDays.length : 0) + i, count: d.contributionCount,
    level: d.contributionCount > 0 ? (d.contributionLevel === "NONE" ? "FIRST_QUARTILE" : d.contributionLevel) : "NONE",
  })));
}

// The days that must become ornaments, from the requirement rather than the app's code: the green days with
// the most contributions, the most recent first among equals, 5 % of them rounded down and at least one.
function ornamentDays(days) {
  const green = days.map((d, i) => ({ ...d, i })).filter((d) => d.count > 0);
  return green.sort((a, b) => b.count - a.count || b.i - a.i).slice(0, green.length ? Math.max(1, Math.floor(green.length * 0.05)) : 0);
}

// The days that must become snow, from the requirement: the year's last 365 - green empty days.
function snowDays(days) {
  const green = days.filter((d) => d.count > 0).length;
  const empty = days.filter((d) => d.count === 0);
  return empty.slice(Math.max(0, empty.length - Math.max(0, 365 - green)));
}

// The squares in a screenshot of the calendar: every patch of pixels apart from the sky, by its
// centre and the colour there.
function squaresIn(image) {
  const sky = [...image.rgb.subarray(0, 3)];
  const apart = (p) => [0, 1, 2].some((c) => Math.abs(image.rgb[p * 3 + c] - sky[c]) > 12);
  const seen = new Uint8Array(image.width * image.height), squares = [];
  for (let p = 0; p < seen.length; p++) {
    if (seen[p] || !apart(p)) continue;
    const stack = [p];
    let area = 0, x0 = Infinity, x1 = -Infinity, y0 = Infinity, y1 = -Infinity;
    seen[p] = 1;
    while (stack.length) {
      const q = stack.pop(), x = q % image.width, y = Math.floor(q / image.width);
      area++; x0 = Math.min(x0, x); x1 = Math.max(x1, x); y0 = Math.min(y0, y); y1 = Math.max(y1, y);
      for (const [nx, ny] of [[x + 1, y], [x - 1, y], [x, y + 1], [x, y - 1]]) {
        const n = ny * image.width + nx;
        if (nx >= 0 && ny >= 0 && nx < image.width && ny < image.height && !seen[n] && apart(n)) { seen[n] = 1; stack.push(n); }
      }
    }
    if (area < 9) continue;
    const x = Math.round((x0 + x1) / 2), y = Math.round((y0 + y1) / 2), at = (y * image.width + x) * 3;
    squares.push({ x: (x0 + x1) / 2, y: (y0 + y1) / 2, rgb: [...image.rgb.subarray(at, at + 3)].join() });
  }
  return squares;
}

// Each day of the reply against the square at its place: the colours must follow the levels,
// one colour per level and a different one for each, and every level with a day that stays a leaf is a
// colour of the tree's.
function judgeCalendar(image, days, gridColours) {
  const squares = squaresIn(image);
  const weeks = Math.max(...days.map((d) => d.week)) + 1;
  const xs = squares.map((q) => q.x), ys = squares.map((q) => q.y);
  const pitch = (Math.max(...xs) - Math.min(...xs)) / Math.max(1, weeks - 1);
  const at = new Map(squares.map((q) => [`${Math.round((q.x - Math.min(...xs)) / pitch)},${Math.round((q.y - Math.min(...ys)) / pitch)}`, q.rgb]));
  const byLevel = new Map();
  let placed = 0;
  for (const d of days) {
    const rgb = at.get(`${d.week},${d.weekday}`);
    if (rgb === undefined) continue;
    placed++;
    byLevel.set(d.level, (byLevel.get(d.level) ?? new Set()).add(rgb));
  }
  const colours = [...byLevel.values()].map((set) => [...set]);
  const onePerLevel = colours.every((c) => c.length === 1) && new Set(colours.flat()).size === colours.length;
  const balls = new Set(ornamentDays(days).map((d) => `${d.week},${d.weekday}`));
  const leafy = new Set(days.filter((d) => d.count > 0 && !balls.has(`${d.week},${d.weekday}`)).map((d) => d.level));
  const greens = [...byLevel].filter(([level]) => leafy.has(level)).flatMap(([, set]) => [...set]);
  const fromTheTree = greens.length === leafy.size && greens.every((rgb) => gridColours.has(rgb));
  return {
    layout: { x0: Math.min(...xs), y0: Math.min(...ys), pitch },
    ok: squares.length === days.length && placed === days.length && onePerLevel && fromTheTree,
    text: `${squares.length} squares for ${days.length} days in ${weeks} weeks, ${placed} at their week and weekday; colours by level ${JSON.stringify(Object.fromEntries([...byLevel].map(([l, set]) => [l, [...set]])))}, one per level: ${onePerLevel}, green ones with leaves are the tree's: ${fromTheTree}`,
  };
}

// Pixels that differ, leaving out snow: falling flakes are wherever they are. A flake's soft edge
// and a grain's antialiased one blend into what is behind them, so 3 px around the snow count as it.
const snowish = (rgb, i) => Math.min(rgb[i], rgb[i + 1], rgb[i + 2]) >= 100 && Math.max(rgb[i], rgb[i + 1], rgb[i + 2]) - Math.min(rgb[i], rgb[i + 1], rgb[i + 2]) <= 16;
const differingBesidesSnow = (a, b) => {
  const { width, height } = a, reach = 3;
  const near = new Uint8Array(width * height);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const i = (y * width + x) * 3;
      if (!snowish(a.rgb, i) && !snowish(b.rgb, i)) continue;
      for (let v = Math.max(0, y - reach); v <= Math.min(height - 1, y + reach); v++) near.fill(1, v * width + Math.max(0, x - reach), v * width + Math.min(width, x + reach + 1));
    }
  }
  let n = 0;
  for (let p = 0, i = 0; p < near.length; p++, i += 3) {
    if (near[p]) continue;
    if (Math.max(Math.abs(a.rgb[i] - b.rgb[i]), Math.abs(a.rgb[i + 1] - b.rgb[i + 1]), Math.abs(a.rgb[i + 2] - b.rgb[i + 2])) > TOLERANCE) n++;
  }
  return n / (width * height);
};

// Every box of the grid in this page: its colour and centre, read from the DOM the app drew.
const READ_GRID = `(() => {
  const rows = [...document.querySelector('[data-testid="boxes"] > :first-child').children];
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
  for (let i = 0; i < 600; i++) {
    // An evaluation that lands mid-navigation answers nothing.
    if ((await page.ev(STATS))?.length === 3 && (await page.ev(READ_GRID))?.length) return true;
    await sleep(50);
  }
  return false;
}

// Runs in the page from its first frame: until the scene presents, counts the frames that had the
// box grid on screen at all, which would show the finished 2D tree before the calendar.
const WATCH_EARLY = `window.__early = { frames: 0, boxes: 0 };
const look = () => {
  const boxes = document.querySelector('[data-testid="boxes"]');
  const scene = document.querySelector('[data-testid="scene"]');
  const shown = !!scene && !scene.inert;
  if (boxes && !shown) { __early.frames++; if (Number(getComputedStyle(boxes).opacity) > 0.02) __early.boxes++; }
  if (!shown) requestAnimationFrame(look);
};
requestAnimationFrame(look);`;

// The scene has presented a frame: the app wakes the canvas (no longer inert) once the host says so.
const SHOWN = `(() => { const s = document.querySelector('[data-testid="scene"]'); return !!s && !s.inert && !!s.querySelector("canvas"); })()`;
const BUSY = `document.querySelector('[data-testid="scene"]')?.getAttribute("aria-busy")`;
const stageOf = (description) => /^A year/.test(description) ? "calendar" : /^The \d+ busiest days? lights? up/.test(description) ? "highlight"
  : /^The green days/.test(description) ? "gathering" : /^A tree/.test(description) ? "tree" : "";

// Screenshots of the intro, each with the stage the scene announced, until the tree stands. A
// click lands 0.3 s into the highlight and another half a second into the gathering, which the
// scene must ignore.
// A click, as a tap, at a point on the page.
async function tapAt(page, x, y) {
  for (const type of ["mousePressed", "mouseReleased"]) {
    await page.send("Input.dispatchMouseEvent", { type, x, y, button: "left", clickCount: 1 });
  }
}

// How many snowflakes the scene says it has, falling or settled.
async function flakesTold(page) {
  return Number((await page.ev(DESCRIPTION)).match(/(\d+) snowflakes?/)?.[1] ?? NaN);
}

// Taps on the standing tree: one over it lets six more flakes fall and settle on it, then the scene
// stops again, the stats as they were; Enter does the same; and taps go on adding snow until the
// scene holds MOST_FLAKES flakes' grains, after which a tap adds none.
async function judgeTaps(page, box, green) {
  const [n0, , p0] = (await page.ev(DESCRIPTION)).match(RESTING).slice(1).map(Number);
  const stats = JSON.stringify(await page.ev(STATS));
  await tapAt(page, box.x + box.width / 2, box.y + box.height / 3);
  const fell = await until(page, /snowflakes? falling/, 5);
  // The flakes start above the canvas: look until they come into sight.
  const a = await shot(page, box);
  let moving = 0;
  for (let i = 0; i < 60 && moving === 0; i++) moving = differing(a, await shot(page, box));
  const landed = await until(page, RESTING, 60);
  const still = await settled(page, box, "3-tapped.png");
  const [n1, g1, p1] = (landed?.match(RESTING) ?? []).slice(1).map(Number);
  const same = JSON.stringify(await page.ev(STATS)) === stats;
  judge(fell !== null && moving > 0 && still !== null && n1 === n0 + 6 && g1 === n1 * CUBES && (green === 0 || p1 > p0) && same,
    `3. a tap over the standing tree lets snow fall on it: announced "${fell}", ${percent(moving)} of pixels changed as it fell, then "${landed}" and the scene stopped again; ${n0} -> ${n1} flakes, ${g1} grains, ${p0} -> ${p1} on the tree${green === 0 ? " (no leaves to land on)" : ""}; stats unchanged: ${same} (3-tapped.png)`);

  await page.ev(`document.querySelector('[data-testid="scene"]').focus()`);
  for (const type of ["keyDown", "keyUp"]) {
    await page.send("Input.dispatchKeyEvent", { type, code: "Enter", key: "Enter", windowsVirtualKeyCode: 13 });
  }
  const keyed = await until(page, new RegExp(`${n1 + 6} snowflakes settled`), 60);
  judge(keyed !== null, `3. Enter on the tree lets snow fall too: "${keyed}"`);

  // Tap until a tap adds nothing, each time waiting for the count to change.
  let count = await flakesTold(page), taps = 0, refused = 0;
  const timing = page.ev(FRAME_TIMES(3000));
  while (refused < 2 && taps < 300) {
    await tapAt(page, box.x + box.width * (0.2 + 0.6 * ((taps * 37) % 100) / 100), box.y + box.height / 3);
    taps++;
    let now = count;
    for (let i = 0; i < 10 && now === count; i++) { await sleep(30); now = await flakesTold(page); }
    refused = now === count ? refused + 1 : 0;
    count = now;
  }
  const intervals = await timing;
  console.log(`frame intervals while taps drop snow on the snow already falling, ${intervals.length} frames over 3 s: median ${quantile(intervals, 0.5).toFixed(1)} ms, 95th percentile ${quantile(intervals, 0.95).toFixed(1)} ms, longest ${Math.max(...intervals).toFixed(1)} ms`);
  const full = await until(page, RESTING, 120);
  const [nf, gf] = (full?.match(RESTING) ?? []).slice(1).map(Number);
  await tapAt(page, box.x + box.width / 2, box.y + box.height / 3);
  const after = await until(page, /snowflakes? falling/, 1);
  judge(nf === MOST_FLAKES && gf === MOST_FLAKES * CUBES && after === null && (await flakesTold(page)) === MOST_FLAKES,
    `3. the snow holds at most ${MOST_FLAKES * CUBES} grains: ${taps} taps until two added nothing, then "${full}"; one more tap: ${after === null ? "nothing fell" : `"${after}"`}`);
}

async function followIntro(page, box) {
  const frames = [];
  const began = Date.now();
  const clicks = {};
  while (Date.now() - began < 30000) {
    const description = await page.ev(DESCRIPTION);
    const busy = await page.ev(BUSY);
    const image = await shot(page, box);
    // A frame taken while the stage changed belongs to neither.
    const stage = stageOf(description) === stageOf(await page.ev(DESCRIPTION)) ? stageOf(description) : "";
    frames.push({ ms: Date.now() - began, stage, busy, image });
    for (const [during, after] of [["highlight", 300], ["gathering", 500]]) {
      const first = frames.find((f) => f.stage === during);
      if (!clicks[during] && first && Date.now() - began - first.ms > after) {
        for (const type of ["mousePressed", "mouseReleased"]) {
          await page.send("Input.dispatchMouseEvent", { type, x: box.x + box.width / 2, y: box.y + box.height / 2, button: "left", clickCount: 1 });
        }
        clicks[during] = { ms: Date.now() - began };
      }
    }
    if (stage === "tree") break;
  }
  return { frames, clicks };
}

// An ornament ball's pixel, lit or in shade: red or blue well apart from the calendar's greens,
// its empty days' blue-grey and the sky.
const ornamentish = (rgb, i) => {
  const [r, g, b] = [rgb[i], rgb[i + 1], rgb[i + 2]];
  return (r > 80 && r - g > 60 && r - b > 50) || (b > 80 && b - r > 80 && b - g > 40);
};

// The highlight: the stages come in order; while the busiest days pop, nothing else in the
// calendar moves; when it ends, the days in ornament colours are exactly the busiest days of the
// reply; and a ball swells past its final size on the way, measured across its middle row.
function judgeHighlight(frames, days, layout) {
  const balls = ornamentDays(days);
  const stages = frames.map((f) => f.stage).filter((s, i, all) => s && s !== all[i - 1]);
  const order = balls.length ? ["calendar", "highlight", "gathering", "tree"] : ["calendar", "gathering", "tree"];
  const ordered = JSON.stringify(stages) === JSON.stringify(order);
  const lit = frames.filter((f) => f.stage === "highlight");
  if (!balls.length) {
    return { ok: ordered && lit.length === 0, text: `no green day, so no ornament and no highlight: stages ${JSON.stringify(stages)}` };
  }
  const before = frames.filter((f) => f.stage === "calendar").at(-1);
  const { width } = before.image;
  const centre = (d) => [Math.round(layout.x0 + d.week * layout.pitch), Math.round(layout.y0 + d.weekday * layout.pitch)];
  const masked = new Uint8Array(width * before.image.height);
  const reach = 1.25 * layout.pitch;
  for (const d of balls) {
    const [cx, cy] = centre(d);
    for (let y = Math.max(0, Math.floor(cy - reach)); y <= Math.min(before.image.height - 1, cy + reach); y++) {
      for (let x = Math.max(0, Math.floor(cx - reach)); x <= Math.min(width - 1, cx + reach); x++) {
        if ((x - cx) ** 2 + (y - cy) ** 2 <= reach ** 2) masked[y * width + x] = 1;
      }
    }
  }
  const moved = lit.map((f) => {
    let n = 0;
    for (let p = 0; p < masked.length; p++) {
      if (masked[p]) continue;
      const i = p * 3;
      if (Math.max(...[0, 1, 2].map((c) => Math.abs(f.image.rgb[i + c] - before.image.rgb[i + c]))) > TOLERANCE) n++;
    }
    return n;
  });
  const end = lit.at(-1)?.image;
  const shown = end ? days.filter((d) => { const [x, y] = centre(d); return ornamentish(end.rgb, (y * width + x) * 3); }) : [];
  const key = (d) => `${d.week},${d.weekday}`;
  const same = shown.length === balls.length && shown.every((d) => balls.some((b) => key(b) === key(d)));
  // Across the middle row of a ball with no other ball beside it in that row.
  const across = (image, [cx, cy]) => {
    let left = cx, right = cx;
    if (!ornamentish(image.rgb, (cy * width + cx) * 3)) return 0;
    while (left > 0 && ornamentish(image.rgb, (cy * width + left - 1) * 3)) left--;
    while (right < width - 1 && ornamentish(image.rgb, (cy * width + right + 1) * 3)) right++;
    return right - left + 1;
  };
  const alone = balls.filter((b) => balls.every((o) => o === b || o.weekday !== b.weekday || Math.abs(o.week - b.week) > 1));
  const swells = alone.map((b) => {
    const widths = lit.map((f) => across(f.image, centre(b)));
    return { peak: Math.max(...widths), last: widths.at(-1) };
  }).filter((w) => w.last > 0);
  const swell = Math.max(0, ...swells.map((w) => w.peak / w.last));
  return {
    ok: ordered && lit.length >= 3 && moved.every((n) => n === 0) && same && swell >= 1.12,
    lit,
    text: `stages ${JSON.stringify(stages)}; ${lit.length} highlight frames over ${lit.length ? lit.at(-1).ms - lit[0].ms : 0} ms, pixels changed away from the busiest days in each: ${JSON.stringify(moved)}; at its end ${shown.length} days show ornament colours, the reply's ${balls.length} busiest: ${same}; widest swell ${swell.toFixed(2)}x a ball's final width (${swells.map((w) => `${w.peak}/${w.last}`).join(" ")} px across ${swells.length} lone balls, limit 1.12)`,
  };
}

// A snowflake is a cell of the grid it is seen on. While the calendar is flat in the gathering,
// each empty day's square whitens where it lies into its flake, the same size: across the middle
// row of each, its white run must be as wide as the day's square was in the calendar, give or take
// the 1 px antialiasing can move an edge. Days beside an ornament are left out: its ball covers them;
// so is any frame where something passes over the square. In 3D a falling flake is a clump of its grains about the
// tree's cell across (cargo test a_flake_is_about_a_cell_across_and_its_grains_smaller).
function judgeFlakeSize(frames, calendar, days, layout, cell) {
  const flakes = snowDays(days);
  if (!flakes.length) return { ok: true, text: "no empty day becomes a flake, so none to measure" };
  const gathering = frames.filter((f) => f.stage === "gathering");
  // The camera starts to turn 1.4 s into the gathering; before then the calendar is flat.
  const flat = gathering.filter((f) => f.ms - gathering[0].ms < 1200);
  const like = (image, i, rgb) => [0, 1, 2].every((c) => Math.abs(image.rgb[i + c] - rgb[c]) <= TOLERANCE);
  // The run of `rgb` across (cx, cy); 0 unless the sky shows within 2 px past both its ends, so a
  // leaf flying over the square does not cut it short.
  const sky = [calendar.rgb[0], calendar.rgb[1], calendar.rgb[2]];
  const run = (image, cx, cy, rgb) => {
    const at = (x) => (cy * image.width + x) * 3;
    if (!like(image, at(cx), rgb)) return 0;
    let left = cx, right = cx;
    while (left > 0 && like(image, at(left - 1), rgb)) left--;
    while (right < image.width - 1 && like(image, at(right + 1), rgb)) right++;
    const near = (x) => [0, 1, 2].some((k) => [0, 1, 2].every((c) => Math.abs(image.rgb[at(x + k * Math.sign(x - cx)) + c] - sky[c]) <= 12));
    return near(left - 1) && near(right + 1) ? right - left + 1 : 0;
  };
  const misses = [];
  let measured = 0;
  const widths = [];
  // A popped ornament stands over its neighbours' squares, so those are left out.
  const balls = ornamentDays(days);
  const byBall = (d) => balls.some((b) => Math.abs(b.week - d.week) <= 1 && Math.abs(b.weekday - d.weekday) <= 1);
  for (const d of flakes.filter((d) => !byBall(d))) {
    const cx = Math.round(layout.x0 + d.week * layout.pitch), cy = Math.round(layout.y0 + d.weekday * layout.pitch);
    const i = (cy * calendar.width + cx) * 3;
    const square = run(calendar, cx, cy, [calendar.rgb[i], calendar.rgb[i + 1], calendar.rgb[i + 2]]);
    const white = Math.max(0, ...flat.map((f) => run(f.image, cx, cy, SNOW)));
    if (!white) continue;
    measured++;
    widths.push(white - square);
    if (Math.abs(white - square) > 1) misses.push(`week ${d.week} day ${d.weekday}: ${white} px white against a ${square} px square`);
  }
  widths.sort((a, b) => a - b);
  return {
    ok: measured > 0 && misses.length === 0,
    text: `${measured} of ${flakes.length} flakes measured in ${flat.length} flat frames, each as wide as its day's square in the calendar within ${widths[0]} to ${widths.at(-1)} px${misses.length ? `; off: ${misses.slice(0, 3).join(", ")}` : ""} (the tree's cell is ${cell.toFixed(1)} px)`,
  };
}

// The flakes the empty days become must not rise on the canvas while the calendar turns into the
// tree. Each snow day's own box of the calendar, a day's distance across, is watched through the
// gathering: in every two frames in a row where its flake shows whole (at least 85 % of the most
// white it ever shows, so a leaf flying over it does not count), the centre of its white may not go
// up more than the limit. The limit is the larger of 1.5 px and 15 % of a day's distance: a whole
// disc's centre moves by well under a pixel as its edge is antialiased and its shading comes in as
// the camera turns, while a rise has to be a quarter of a day and more to show.
function judgeNoRise(frames, days, layout) {
  const flakes = snowDays(days);
  if (!flakes.length) return { ok: true, text: "no empty day becomes a flake, so none to follow" };
  const gathering = frames.filter((f) => f.stage === "gathering");
  const half = layout.pitch / 2, limit = Math.max(1.5, 0.15 * layout.pitch);
  let steps = 0, worst = 0, at = null;
  for (const d of flakes) {
    const cx = layout.x0 + d.week * layout.pitch, cy = layout.y0 + d.weekday * layout.pitch;
    const seen = gathering.map((f) => {
      let n = 0, sy = 0;
      for (let y = Math.ceil(cy - half); y < cy + half; y++) {
        for (let x = Math.ceil(cx - half); x < cx + half; x++) {
          if (snowish(f.image.rgb, (y * f.image.width + x) * 3)) { n++; sy += y; }
        }
      }
      return { n, y: n ? sy / n : 0, ms: f.ms };
    });
    const most = Math.max(...seen.map((v) => v.n));
    if (most < 0.5 * layout.pitch ** 2) continue;
    let before = null;
    for (const v of seen) {
      if (v.n < 0.85 * most) { before = null; continue; }
      if (before) {
        steps++;
        if (before.y - v.y > worst) { worst = before.y - v.y; at = `${v.ms} ms, week ${d.week} day ${d.weekday}`; }
      }
      before = v;
    }
  }
  return {
    ok: steps >= 10 && worst <= limit,
    text: `${steps} frame-to-frame steps of ${flakes.length} flakes over ${gathering.length} gathering frames; the largest rise ${worst.toFixed(2)} px${at ? ` (${at})` : ""}, limit ${limit.toFixed(1)} px`,
  };
}

// The page's own frame intervals over `ms`, taken while nothing else drives the page.
const FRAME_TIMES = (ms) => `new Promise((done) => { const t = []; const began = performance.now();
  const step = (now) => { t.push(now); if (now - began < ${ms}) requestAnimationFrame(step); else done(t.slice(1).map((v, i) => v - t[i])); };
  requestAnimationFrame(step); })`;
const quantile = (values, q) => [...values].sort((a, b) => a - b)[Math.min(values.length - 1, Math.floor(q * values.length))];

// Snow that lies up on the tree rather than on the ground: snow pixels more than half a cell above
// the lowest leaf pixel.
function snowOnBranches(image, cell) {
  let lowestLeaf = -1;
  for (let i = 0; i < image.rgb.length; i += 3) {
    const [r, g, b] = [image.rgb[i], image.rgb[i + 1], image.rgb[i + 2]];
    if (g > r + 30 && g > b + 10) lowestLeaf = Math.max(lowestLeaf, Math.floor(i / 3 / image.width));
  }
  let n = 0;
  for (let i = 0; i < image.rgb.length; i += 3) {
    if (Math.floor(i / 3 / image.width) < lowestLeaf - cell / 2 && [0, 1, 2].every((c) => Math.abs(image.rgb[i + c] - SNOW[c]) <= TOLERANCE)) n++;
  }
  return { n, lowestLeaf };
}

const RESTING = /(\d+) snowflakes? settled as (\d+) grains? of snow, (\d+) on the tree/;
// A snowflake is a crystal of this many cubes, the grains it breaks into, and the scene takes at
// most this many flakes' grains.
const CUBES = 13;
const MOST_FLAKES = 750;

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

// Where the snow is in a screenshot, lit or in shade: how many pixels and their mean position.
function snowIn(image) {
  let n = 0, x = 0, y = 0, top = Infinity;
  for (let i = 0; i < image.rgb.length; i += 3) {
    if (snowish(image.rgb, i)) {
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
  const reply = capture(page, /api\.github\.com\/graphql/);
  try {
    await page.send("Page.enable");
    const watching = await page.send("Page.addScriptToEvaluateOnNewDocument", { source: WATCH_EARLY });
    console.log("watching the first frames:", JSON.stringify(watching));
    if (!judge(await open(page), `the tree loaded for ${USER} (is GITHUB_TOKEN valid? run doctor.sh)`)) return;
    console.log("stats:", JSON.stringify(await page.ev(STATS)));
    const grid = await page.ev(READ_GRID);
    // Only the canvas may draw what is judged: the box grid beneath it and the falling snow are hidden.
    await page.ev(`document.head.append(Object.assign(document.createElement("style"), { textContent: '[data-testid="grid"] > :not([data-testid="scene"]) { visibility: hidden !important; }' }))`);
    const box = await page.ev(rect("scene"));
    const presented = await page.ev(`(async () => { for (let i = 0; i < 400; i++) { if (${SHOWN}) return true; await new Promise((r) => setTimeout(r, 25)); } return false; })()`);
    judge(presented, "the canvas presented a frame (WebGPU drew)");

    const early = await page.ev("window.__early");
    const { frames: intro, clicks } = await followIntro(page, box);
    const announced = intro.filter((f) => f.stage);
    const calendar = announced.find((f) => f.stage === "calendar");
    const days = calendarOf(await reply);
    const gridColours = new Set(grid.flat().map((c) => c.rgb.join()));
    if (calendar) savePng(path.join(OUT, "9-calendar.png"), calendar.image);
    const year = calendar ? judgeCalendar(calendar.image, days, gridColours) : { ok: false, text: "no calendar frame" };
    judge(early?.boxes === 0 && announced[0]?.stage === "calendar" && year.ok,
      `9. the intro opens on the year's calendar: the box grid showed in ${early?.boxes} of the ${early?.frames} frames before the canvas did; first announced stage "${announced[0]?.stage}"; ${year.text} (9-calendar.png)`);
    const highlight = calendar ? judgeHighlight(intro, days, year.layout) : { ok: false, text: "no calendar frame", lit: [] };
    if (highlight.lit?.length) {
      savePng(path.join(OUT, "16-highlight.png"), highlight.lit[Math.floor(highlight.lit.length / 3)].image);
      savePng(path.join(OUT, "16-highlight-end.png"), highlight.lit.at(-1).image);
    }
    judge(highlight.ok,
      `16. the busiest days pop into ornaments before the gathering: ${highlight.text}; ${clicks.highlight ? `clicked at ${clicks.highlight.ms} ms` : "no highlight to click"} (16-highlight.png, 16-highlight-end.png)`);
    const gathering = intro.filter((f) => f.stage === "gathering");
    const moving = gathering.filter((f, i) => i > 0 && differing(f.image, gathering[i - 1].image) > SAME).length;
    const end = intro.find((f) => f.stage === "tree");
    if (gathering.length) savePng(path.join(OUT, "10-gathering.png"), gathering[Math.floor(gathering.length / 2)].image);
    if (end) savePng(path.join(OUT, "10-intro-end.png"), end.image);
    fs.mkdirSync(path.join(OUT, "10-frames"));
    for (const f of intro) savePng(path.join(OUT, "10-frames", `${String(f.ms).padStart(5, "0")}ms-${f.stage || "none"}.png`), f.image);
    const busyWhileGathering = gathering.every((f) => f.busy === "true") && end?.busy === "false";
    console.log("intro (ms: stage):", announced.map((f) => `${f.ms}: ${f.stage}`).join(", "));
    const treeAt = Date.now();
    const cell = box.width / grid[0].length;
    const size = calendar ? judgeFlakeSize(intro, calendar.image, days, year.layout, cell) : { ok: false, text: "no calendar frame" };
    judge(size.ok, `18. a snowflake is a cell across: ${size.text}`);
    const rise = calendar ? judgeNoRise(intro, days, year.layout) : { ok: false, text: "no calendar frame" };
    judge(rise.ok, `20. the empty days' flakes do not rise while the calendar turns into the tree: ${rise.text}`);

    const stats = await page.ev(STATS);
    const falling = await until(page, /snowflakes? falling/, 10);
    const flakes = Number(falling?.match(/(\d+) snowflakes?/)?.[1]);
    // The flakes start above the canvas: wait until one shows, then look again a moment later.
    let before = null;
    for (let i = 0; i < 100 && !before; i++) {
      const image = await shot(page, box);
      if (snowIn(image).n > 0) before = image; else await sleep(100);
    }
    if (before) savePng(path.join(OUT, "6-snow-falling.png"), before);
    // A run of frames as the snow comes down, to look at by eye: 6-frames/.
    fs.mkdirSync(path.join(OUT, "6-frames"));
    const fallFrom = Date.now();
    let later = before;
    for (let i = 0; i < 24 && before; i++) {
      later = await shot(page, box);
      savePng(path.join(OUT, "6-frames", `${String(Date.now() - fallFrom).padStart(5, "0")}ms.png`), later);
    }
    const fallMs = Date.now() - fallFrom;
    const moved = before ? differing(before, later) : 0;
    const green = stat(stats, "Green days"), snowy = stat(stats, "Snowy days");
    judge(flakes === 365 - green && flakes === snowy && moved > 0,
      `6. snow falls in the scene: ${flakes} snowflakes for 365 - ${green} green days (Snowy days: ${snowy}); ${percent(moved)} of pixels changed in ${fallMs} ms while falling (6-snow-falling.png, 6-frames/)`);
    const intervals = await page.ev(FRAME_TIMES(5000));
    console.log(`frame intervals while the snow falls, ${intervals.length} frames over 5 s: median ${quantile(intervals, 0.5).toFixed(1)} ms, 95th percentile ${quantile(intervals, 0.95).toFixed(1)} ms, longest ${Math.max(...intervals).toFixed(1)} ms`);
    const announcedBalls = Number((await page.ev(DESCRIPTION)).match(/(\d+) ornaments?/)?.[1]);
    const expectedBalls = ornamentDays(days);
    judge(announcedBalls === expectedBalls.length,
      `15. the ornaments are the biggest days: the scene hangs ${announcedBalls} for ${days.filter((d) => d.count > 0).length} green days, 5 % rounded down and at least one is ${expectedBalls.length} (counts ${expectedBalls.map((d) => d.count).join(", ")})`);
    const landed = await until(page, RESTING, 90);
    const stoppedAfter = Date.now() - treeAt;
    const start = await settled(page, box, "1-3d.png");
    judge(landed !== null && start !== null,
      `7. the snow settles and the scene stops: announced "${landed}" ${stoppedAfter} ms after the tree stood, then two screenshots 150 ms apart were identical`);
    const [, restingFlakes, grains, perched] = (landed?.match(RESTING) ?? []).map(Number);
    const branches = start ? snowOnBranches(start, cell) : { n: 0 };
    const counted = grains === restingFlakes * CUBES && restingFlakes === flakes;
    // A year with few flakes may by chance put none on the tree; the tap check drops some on it.
    const expectation = green === 0 ? "no leaves, only the trunk, so snow on it is not required"
      : flakes < 20 ? `${flakes} flakes are too few to require snow on the tree here`
      : "snow must lie on the tree";
    const onTree = green === 0 || flakes < 20 || (perched > 0 && branches.n > 0);
    judge(counted && onTree,
      `17. the snow lands on the tree and the ground in grains: ${grains} grains for ${restingFlakes} flakes x ${CUBES}, ${perched} of them on the tree; ${branches.n} snow pixels above the lowest leaves in 1-3d.png; ${expectation}`);
    const colours = new Set();
    for (let i = 0; i < start.rgb.length; i += 3) colours.add((start.rgb[i] << 16) | (start.rgb[i + 1] << 8) | start.rgb[i + 2]);
    judge(colours.size > 1, `1. the 3D canvas is drawn: ${colours.size} distinct colours (1-3d.png)`);
    const ended = end ? differingBesidesSnow(end.image, start) : 1;
    const introMs = calendar && end ? end.ms - calendar.ms : NaN;
    judge(moving >= 5 && ended <= 0.02 && busyWhileGathering,
      `10. the green days gather over many frames into the 3D tree: ${moving} changing frames of ${gathering.length} while gathering, ${introMs} ms from calendar to tree; clicked at ${clicks.gathering?.ms} ms; aria-busy while gathering and not after: ${busyWhileGathering}; the first tree frame is ${percent(ended)} away from 1-3d.png besides snow (limit 2.00 %) (10-gathering.png, 10-intro-end.png)`);
    const tappedEarly = [clicks.highlight, clicks.gathering].filter(Boolean).map((c) => `${c.ms} ms`);
    judge(tappedEarly.length > 0 && restingFlakes === flakes,
      `3. taps during the intro let no snow fall: clicked at ${tappedEarly.join(", ")}, then ${restingFlakes} snowflakes settled for ${flakes} empty days`);
    await judgeTaps(page, box, green);

    // Open the tree again with Reduce Motion on from the start, and note every stage it announces.
    await page.send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-reduced-motion", value: "reduce" }] });
    await page.send("Page.navigate", { url: URL });
    const seen = new Set();
    let first = "";
    const opened = Date.now();
    while (Date.now() - opened < 30000) {
      const description = (await page.ev(DESCRIPTION)) ?? "";
      if (description && !first) first = description;
      if (description) seen.add(stageOf(description));
      if (first && Date.now() - opened > 2000) break;
      await sleep(25);
    }
    await page.ev(`document.head.append(Object.assign(document.createElement("style"), { textContent: '[data-testid="grid"] > :not([data-testid="scene"]) { visibility: hidden !important; }' }))`);
    await shot(page, await page.ev(rect("scene")), "11-reduced.png");
    judge(seen.size === 1 && seen.has("tree") && RESTING.test(first),
      `11. Reduce Motion skips the intro: stages announced ${JSON.stringify([...seen])}, the first "${first}" (11-reduced.png)`);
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
      `5. without WebGPU the box grid shows (${seen.allOk}/${seen.all} cells), ${stats.length} stats lines ${JSON.stringify(stats)}, ${flakes} snowflakes for ${snowy} snowy days, canvas inert: ${inert} (5-no-webgpu-page.png)`);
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
