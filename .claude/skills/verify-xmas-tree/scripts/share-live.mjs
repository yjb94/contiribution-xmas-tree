#!/usr/bin/env node
// Presses Share Link on a live tree in real headless Chrome and prints what landed on the
// clipboard. Exact's agent cannot read the clipboard, so this is the only proof of the write.
// Run it through share-live.sh, which builds and serves the site first.
//   node share-live.mjs <origin> <githubUser> <screenshot.png>
// Exit 0 when the clipboard holds exactly <origin>/tree?userName=<githubUser>.
import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
const [ORIGIN, USER, out] = process.argv.slice(2);
const CHROME = process.env.VERIFY_CHROME || "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
const expected = `${ORIGIN}/tree?userName=${encodeURIComponent(USER)}`;
const profile = fs.mkdtempSync(path.join(os.tmpdir(), "xmas-share-"));
const chrome = spawn(CHROME,
  ["--headless=new", "--remote-debugging-port=0", `--user-data-dir=${profile}`, "--no-first-run", "--window-size=540,1400", "about:blank"], { stdio: "ignore" });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const portFile = `${profile}/DevToolsActivePort`;
for (let i = 0; i < 100 && !fs.existsSync(portFile); i++) await sleep(100);
const [port, wsPath] = fs.readFileSync(portFile, "utf8").trim().split("\n");
const ws = new WebSocket(`ws://127.0.0.1:${port}${wsPath}`);
await new Promise((r) => (ws.onopen = r));
let id = 0, sessionId; const pending = new Map();
ws.onmessage = (m) => { const d = JSON.parse(m.data); if (d.id && pending.has(d.id)) { pending.get(d.id)(d); pending.delete(d.id); } };
const send = (method, params = {}, top = false) => new Promise((res) => { pending.set(++id, (d) => res(d.result ?? d)); ws.send(JSON.stringify({ id, method, params, ...(top || !sessionId ? {} : { sessionId }) })); });
const { targetId } = await send("Target.createTarget", { url: "about:blank" });
({ sessionId } = await send("Target.attachToTarget", { targetId, flatten: true }));
await send("Browser.grantPermissions", { origin: ORIGIN, permissions: ["clipboardReadWrite", "clipboardSanitizedWrite"] }, true);
await send("Emulation.setFocusEmulationEnabled", { enabled: true });
const ev = async (expression) => (await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true })).result?.value;
await send("Page.navigate", { url: `${expected}&junk=1` });
const find = (t) => `(() => { const e = [...document.querySelectorAll("button")].find((b) => b.textContent.trim() === ${JSON.stringify(t)}); if (!e) return null; e.scrollIntoView({block:"center"}); const r = e.getBoundingClientRect(); return {x: r.x + r.width/2, y: r.y + r.height/2}; })()`;
let pt; for (let i = 0; i < 150 && !(pt = await ev(find("Share Link"))); i++) await sleep(200);
if (!pt) { console.log("FAIL the tree never showed Share Link (is GITHUB_TOKEN valid? run doctor.sh)"); chrome.kill(); process.exit(1); }
await sleep(8000);
pt = await ev(find("Share Link"));
console.log("stats:", JSON.stringify((await ev("document.body.innerText")).match(/(Total Contributions|Green days|Snowy days): \d+/g)));
for (const type of ["mousePressed", "mouseReleased"]) await send("Input.dispatchMouseEvent", { type, x: pt.x, y: pt.y, button: "left", clickCount: 1 });
await sleep(300);
console.log("label after click:", await ev(`[...document.querySelectorAll("button")].map((b) => b.textContent.trim()).join(" | ")`));
const clip = await ev("navigator.clipboard.readText().catch((e) => 'read failed: ' + e.message)");
console.log("clipboard:", clip);
console.log(clip === expected ? "PASS clipboard holds the clean tree URL" : `FAIL expected ${expected}`);
const shot = await send("Page.captureScreenshot", { format: "png" });
fs.writeFileSync(out, Buffer.from(shot.data, "base64"));
chrome.kill(); await sleep(500); fs.rmSync(profile, { recursive: true, force: true });
process.exit(clip === expected ? 0 : 1);
