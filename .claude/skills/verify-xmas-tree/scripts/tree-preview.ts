#!/usr/bin/env bun
// Plants the tree (tree.ts) for made-up years and draws each as the flat grid and a rough 3D view
// of its blocks, side by side in one PNG, without building the app.
//   bun .claude/skills/verify-xmas-tree/scripts/tree-preview.ts [--seed N] [--out file.png] [--only text] [--panel px] [--reply github.json]
// --reply draws a saved GitHub GraphQL reply to app.ts's contributions query instead of the made-up years.
// Without --out it writes .exact/evidence/tree-preview.png. Each case's size and crown row widths go to stdout.
import fs from 'node:fs';
import path from 'node:path';
import zlib from 'node:zlib';
import { generator, plant, type Day, type Level, type Planted } from '../../../../tree.ts';

const args = process.argv.slice(2);
const option = (name: string) => { const i = args.indexOf(name); return i >= 0 ? args[i + 1] : undefined; };
const SEED = Number(option('--seed') ?? 1);
const OUT = option('--out') ?? path.resolve(import.meta.dir, '../../../../.exact/evidence/tree-preview.png');
const REPLY = option('--reply');
const ONLY = option('--only');

const LEVELS: Level[] = ['FIRST_QUARTILE', 'SECOND_QUARTILE', 'THIRD_QUARTILE', 'FOURTH_QUARTILE'];
const MIXES: Record<string, number[]> = { light: [1, 0, 0, 0], even: [1, 1, 1, 1], dark: [1, 1, 2, 4] };

// A year of 365 days with `green` of them green, their levels drawn by the mix's weights.
function year(green: number, mix: string, seed: number): Day[] {
  const next = generator(seed);
  const weights = MIXES[mix];
  const sum = weights.reduce((a, b) => a + b, 0);
  const order = Array.from({ length: 365 }, (_, i) => i).sort(() => next() - 0.5);
  const greens = new Set(order.slice(0, green));
  return Array.from({ length: 365 }, (_, i) => {
    if (!greens.has(i)) return { count: 0, level: 'NONE', week: Math.floor(i / 7), weekday: i % 7 };
    let pick = next() * sum, level = 0;
    while (pick > weights[level]) pick -= weights[level++];
    return { count: level + 1, level: LEVELS[level], week: Math.floor(i / 7), weekday: i % 7 };
  });
}

function fromReply(file: string): Day[] {
  const weeks = JSON.parse(fs.readFileSync(file, 'utf8')).data.user.contributionsCollection.contributionCalendar.weeks;
  return weeks.flatMap((w: { contributionDays: { contributionCount: number; contributionLevel: Level }[] }, week: number) =>
    w.contributionDays.map((d, i) => ({ count: d.contributionCount, level: d.contributionLevel, week, weekday: (week === 0 ? 7 - w.contributionDays.length : 0) + i })));
}

const CASES: [string, Day[]][] = REPLY
  ? [[path.basename(REPLY), fromReply(REPLY)]]
  : [
      ['0 days', year(0, 'even', SEED)],
      ['8 even', year(8, 'even', SEED)],
      ['30 even', year(30, 'even', SEED)],
      ['120 even', year(120, 'even', SEED)],
      ['250 even', year(250, 'even', SEED)],
      ['365 even', year(365, 'even', SEED)],
      ['200 light only', year(200, 'light', SEED)],
      ['250 mostly dark', year(250, 'dark', SEED)],
    ].filter(([name]) => !ONLY || ONLY.split(',').some((part) => name.startsWith(part)));

const PANEL = Number(option('--panel') ?? 360);
const NIGHT = [0x25, 0x30, 0x5d];
const hex = (c: string) => [1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16));

class Image {
  rgb: Uint8Array;
  constructor(public width: number, public height: number) {
    this.rgb = new Uint8Array(width * height * 3);
  }
  fill(x0: number, y0: number, w: number, h: number, rgb: number[]) {
    for (let y = Math.max(0, Math.floor(y0)); y < Math.min(this.height, y0 + h); y++) {
      for (let x = Math.max(0, Math.floor(x0)); x < Math.min(this.width, x0 + w); x++) this.rgb.set(rgb, (y * this.width + x) * 3);
    }
  }
  // A convex polygon, its corners in order.
  polygon(points: number[][], rgb: number[]) {
    const xs = points.map((p) => p[0]), ys = points.map((p) => p[1]);
    const area = points.reduce((s, p, i) => { const q = points[(i + 1) % points.length]; return s + p[0] * q[1] - q[0] * p[1]; }, 0);
    for (let y = Math.max(0, Math.floor(Math.min(...ys))); y <= Math.min(this.height - 1, Math.ceil(Math.max(...ys))); y++) {
      for (let x = Math.max(0, Math.floor(Math.min(...xs))); x <= Math.min(this.width - 1, Math.ceil(Math.max(...xs))); x++) {
        const inside = points.every((p, i) => { const q = points[(i + 1) % points.length]; return Math.sign(area) * ((q[0] - p[0]) * (y + 0.5 - p[1]) - (q[1] - p[1]) * (x + 0.5 - p[0])) >= 0; });
        if (inside) this.rgb.set(rgb, (y * this.width + x) * 3);
      }
    }
  }
  png(): Buffer {
    const raw = Buffer.alloc((this.width * 3 + 1) * this.height);
    for (let y = 0; y < this.height; y++) Buffer.from(this.rgb.buffer, y * this.width * 3, this.width * 3).copy(raw, y * (this.width * 3 + 1) + 1);
    const chunk = (type: string, body: Buffer) => {
      const head = Buffer.alloc(8); head.writeUInt32BE(body.length); head.write(type, 4, 'ascii');
      const crc = Buffer.alloc(4); crc.writeUInt32BE(zlib.crc32(Buffer.concat([Buffer.from(type, 'ascii'), body])) >>> 0);
      return Buffer.concat([head, body, crc]);
    };
    const header = Buffer.alloc(13); header.writeUInt32BE(this.width); header.writeUInt32BE(this.height, 4); header[8] = 8; header[9] = 2;
    return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', header), chunk('IDAT', zlib.deflateSync(raw)), chunk('IEND', Buffer.alloc(0))]);
  }
}

// The flat view: each cell a box a little smaller than its square, on the night.
function flat(image: Image, tree: Planted, left: number, top: number) {
  const cell = Math.floor(PANEL / Math.max(tree.rows, tree.columns / 0.75));
  image.fill(left, top, cell * tree.columns, cell * tree.rows, NIGHT);
  tree.grid.forEach((row, r) => row.forEach((c, k) => {
    if (c) image.fill(left + k * cell + 1, top + r * cell + 1, cell - 1, cell - 1, hex(c.color));
  }));
}

// The 3D view as the scene's camera sees it, orthographic: every block's top, front and right face.
const YAW = 0.62, PITCH = 0.42;
const FACES: [number[], number[][], number][] = [
  [[0, 1, 0], [[-1, 1, -1], [1, 1, -1], [1, 1, 1], [-1, 1, 1]], 1.0],
  [[0, 0, 1], [[-1, -1, 1], [1, -1, 1], [1, 1, 1], [-1, 1, 1]], 0.86],
  [[1, 0, 0], [[1, -1, -1], [1, 1, -1], [1, 1, 1], [1, -1, 1]], 0.62],
];
function deep(image: Image, tree: Planted, left: number, top: number) {
  const [sy, cy, sp, cp] = [Math.sin(YAW), Math.cos(YAW), Math.sin(PITCH), Math.cos(PITCH)];
  const view = (p: number[]) => [cy * p[0] - sy * p[2], -sp * sy * p[0] + cp * p[1] - sp * cy * p[2], cp * sy * p[0] + sp * p[1] + cp * cy * p[2]];
  const blocks: { at: number[]; rgb: number[]; ball?: boolean }[] = [];
  tree.grid.forEach((row, r) => row.forEach((c, k) => {
    if (!c) return;
    const x = k + 0.5 - tree.columns / 2, y = tree.rows / 2 - r - 0.5;
    const stack = tree.stacks.get(r * tree.columns + k) ?? [c.color];
    const half = (stack.length - 1) / 2;
    if (c.kind === 'star') return void blocks.push({ at: [x, y, 0], rgb: hex(c.color) });
    stack.forEach((colour, i) => blocks.push({ at: [x, y, i - half], rgb: hex(colour) }));
    if (c.kind === 'ornament') blocks.push({ at: [x, y, half + 0.3], rgb: hex(c.color), ball: true });
  }));
  const seen = blocks.map((b) => view(b.at));
  const xs = seen.map((v) => v[0]), ys = seen.map((v) => v[1]);
  const scale = Math.min(PANEL / (Math.max(...xs) - Math.min(...xs) + 4), PANEL / (Math.max(...ys) - Math.min(...ys) + 4));
  const cx = (Math.max(...xs) + Math.min(...xs)) / 2, cyv = (Math.max(...ys) + Math.min(...ys)) / 2;
  const screen = (v: number[]) => [left + PANEL / 2 + (v[0] - cx) * scale, top + PANEL / 2 - (v[1] - cyv) * scale];
  image.fill(left, top, PANEL, PANEL, NIGHT);
  blocks.map((b, i) => ({ ...b, depth: seen[i][2] })).sort((a, b) => a.depth - b.depth).forEach((b) => {
    if (b.ball) {
      const [sx, sy2] = screen(view(b.at));
      for (let dy = -0.6 * scale; dy <= 0.6 * scale; dy++) for (let dx = -0.6 * scale; dx <= 0.6 * scale; dx++) {
        if (dx * dx + dy * dy <= (0.6 * scale) ** 2) {
          const lit = 0.55 + 0.45 * Math.max(0, (-dx - dy) / (0.85 * scale));
          image.fill(sx + dx, sy2 + dy, 1, 1, b.rgb.map((v) => Math.min(255, v * lit)));
        }
      }
      return;
    }
    for (const [, corners, light] of FACES) {
      image.polygon(corners.map((c) => screen(view(c.map((v, i) => b.at[i] + v / 2)))), b.rgb.map((v) => Math.round(v * light)));
    }
  });
}

const across = Math.min(4, CASES.length);
const image = new Image(across * (2 * PANEL + 20), Math.ceil(CASES.length / across) * (PANEL + 20));
for (const [i, [name, days]] of CASES.entries()) {
  const tree = plant(days, generator(SEED));
  const [left, top] = [(i % across) * (2 * PANEL + 20), Math.floor(i / across) * (PANEL + 20)];
  flat(image, tree, left, top);
  deep(image, tree, left + PANEL + 10, top);
  const kinds = tree.grid.flat().reduce((n, c) => (c ? { ...n, [c.kind]: (n[c.kind] ?? 0) + 1 } : n), {} as Record<string, number>);
  const widths = tree.grid.map((row) => row.filter((c) => c && (c.kind === 'leaf' || c.kind === 'ornament')).length).filter(Boolean);
  console.log(`${name}: ${tree.columns}x${tree.rows}, green ${days.filter((d) => d.count > 0).length}, ${JSON.stringify(kinds)}, crown row widths ${widths.join(' ')}`);
}
fs.mkdirSync(path.dirname(OUT), { recursive: true });
fs.writeFileSync(OUT, image.png());
console.log(OUT);
