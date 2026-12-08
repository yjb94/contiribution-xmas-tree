import type { Answer, NativeModule, Result, Sources } from './app.contract.d.ts';
import { LETTERING, TREE_BREAKPOINTS } from './constants.ts';

const GITHUB = 'https://api.github.com';
const TOKEN = import.meta.env.GITHUB_TOKEN ?? '';
// Shared links start with the page's own address on the web; a native host has none, so the build names the site.
const SITE_URL = import.meta.env.SITE_URL ?? 'http://127.0.0.1:8765';
export const grants = `net.fetch ${GITHUB}`;

const WIDTH = 40;
const HEIGHT = 55;
const HOME_ROWS = 110;
const LETTERING_LIFT = 6;
const FLAKES = 365;
const YEAR_MS = 365 * 24 * 60 * 60 * 1000;

const NIGHT = '#25305d';
const LEAVES = ['#9be9a8', '#40c463', '#30a14e', '#216e39'];
const TRUNK = '#795548';
const STAR = '#FFD700';
const ORNAMENTS = ['#E53935', '#2979FF'];
const PAPER = '#dddddd';

type Level = 'NONE' | 'FIRST_QUARTILE' | 'SECOND_QUARTILE' | 'THIRD_QUARTILE' | 'FOURTH_QUARTILE';
type Day = { count: number; level: Level };
type Tree = Result<'loadTree'>;
type Row = Tree['rows'][number];
type Flake = Tree['flakes'][number];

const LEAF: Record<Level, number> = {
  NONE: -1, FIRST_QUARTILE: 0, SECOND_QUARTILE: 1, THIRD_QUARTILE: 2, FOURTH_QUARTILE: 3,
};

const QUERY = `query($username: String!, $from: DateTime!, $to: DateTime!) {
  user(login: $username) {
    contributionsCollection(from: $from, to: $to) {
      contributionCalendar { weeks { contributionDays { contributionCount contributionLevel } } }
    }
  }
}`;

const generator = (a: number) => () => {
  a = (a + 0x6d2b79f5) | 0;
  let t = Math.imul(a ^ (a >>> 15), 1 | a);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};

const rows = (grid: string[][]): Row[] => grid.map((cells, y) => ({ id: `r${y}`, cells }));

const scene = (grid: string[][]) =>
  grid.map((cells) => cells.map((c) => (c === NIGHT ? '......' : c.slice(1))).join('')).join('\n');

const snow = (count: number, next: () => number): Flake[] =>
  Array.from({ length: Math.max(0, count) }, (_, i) => ({
    id: `f${i}`,
    left: Math.round(next() * 975) / 10,
    delay: Math.round(next() * 4000),
    duration: 5000 + Math.round(next() * 7000),
  }));

// GitHub answers a year of days once per user name; the tree screen asks again after the home form did.
const fetched = new Map<string, Promise<Day[]>>();

async function fetchDays(userName: string, now: number): Promise<Day[]> {
  const response = await fetch(`${GITHUB}/graphql`, {
    method: 'POST',
    headers: { Authorization: `Bearer ${TOKEN}`, 'Content-Type': 'application/json' },
    body: JSON.stringify({
      query: QUERY,
      variables: { username: userName, from: new Date(now - YEAR_MS).toISOString(), to: new Date(now).toISOString() },
    }),
    exactTimeout: 15000,
  });
  if (!response.ok) throw new Error(`GitHub answered ${response.status}.`);
  const body = await response.json();
  const weeks = body?.data?.user?.contributionsCollection?.contributionCalendar?.weeks;
  if (!Array.isArray(weeks)) throw new Error(`No GitHub user named ${userName}.`);
  return weeks.flatMap((w: { contributionDays: { contributionCount: number; contributionLevel: Level }[] }) =>
    w.contributionDays.map((d) => ({ count: d.contributionCount, level: d.contributionLevel })));
}

function days(userName: string, now: number): Promise<Day[]> {
  const key = userName.toLowerCase();
  let pending = fetched.get(key);
  if (!pending) {
    pending = fetchDays(userName, now);
    fetched.set(key, pending);
    pending.catch(() => fetched.delete(key));
  }
  return pending;
}

function treeSize(active: number) {
  if (active <= 1) return { baseWidth: 1, trunkWidth: 1, treeHeight: 1 };
  if (active <= 2) return { baseWidth: 1, trunkWidth: 1, treeHeight: 2 };
  if (active <= 3) return { baseWidth: 2, trunkWidth: 1, treeHeight: 2 };
  const { widthRatio, narrowness } =
    TREE_BREAKPOINTS.find((b) => active <= b.count) ?? TREE_BREAKPOINTS[TREE_BREAKPOINTS.length - 1];
  return {
    baseWidth: Math.min(Math.ceil(Math.sqrt(active) * 1.5), Math.floor(WIDTH * widthRatio)),
    trunkWidth: Math.min(Math.max(1, Math.floor(Math.sqrt(active) / 3)), 3),
    treeHeight: Math.min(Math.max(4, Math.ceil(Math.sqrt(active) * narrowness)), HEIGHT - 5),
  };
}

function star(grid: string[][], leaves: [number, number][], active: number) {
  if (leaves.length === 0) return;
  const size = Math.max(1, Math.min(5, Math.floor(active / 100)));
  const topY = Math.min(...leaves.map(([y]) => y));
  const topXs = leaves.filter(([y]) => y === topY).map(([, x]) => x);
  const centerX = Math.floor((Math.min(...topXs) + Math.max(...topXs)) / 2);
  const startY = Math.max(0, topY - size);
  const startX = Math.max(0, centerX - Math.floor(size / 2));
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const cross = size !== 3 || x === 1 || y === 1;
      if (cross && startY + y < HEIGHT && startX + x < WIDTH) grid[startY + y][startX + x] = STAR;
    }
  }
}

function drawTree(all: Day[], next: () => number): string[][] {
  const grid = Array.from({ length: HEIGHT }, () => Array<string>(WIDTH).fill(NIGHT));
  const active = all.filter((d) => d.count > 0);
  if (active.length === 0) return grid;

  const { baseWidth, trunkWidth, treeHeight } = treeSize(active.length);
  const trunkHeight = Math.max(Math.min(3, Math.floor(treeHeight / 4)), 1);
  const yOffset = HEIGHT - (treeHeight + trunkHeight);
  const centerX = Math.floor(WIDTH / 2);

  const leaves: [number, number][] = [];
  const used = new Set<number>();
  let remaining = active.length;
  for (let y = treeHeight - 1; y >= 0 && remaining > 0; y--) {
    const width = Math.max(1, Math.min(Math.floor((baseWidth * (y + 1)) / treeHeight), remaining));
    const startX = centerX - Math.floor(width / 2);
    for (let offset = 0; offset < width && remaining > 0; offset++) {
      let x = startX + offset;
      if (x < 0 || x >= WIDTH) continue;
      const edge = offset === 0 || offset === width - 1;
      if (y > 1 && edge && next() > 0.5) x = offset === 0 ? x + 1 : x - 1;
      const cell = (y + yOffset) * WIDTH + x;
      if (used.has(cell)) continue;
      used.add(cell);
      leaves.push([y + yOffset, x]);
      remaining--;
    }
  }
  leaves.forEach(([y, x], i) => { grid[y][x] = LEAVES[Math.max(0, LEAF[active[i].level])]; });

  const trunkStart = centerX - Math.floor(trunkWidth / 2);
  for (let y = Math.max(...leaves.map(([leafY]) => leafY)) + 1; y < HEIGHT; y++) {
    for (let x = trunkStart; x < trunkStart + trunkWidth && x < WIDTH; x++) grid[y][x] = TRUNK;
  }

  const spots = [...leaves];
  star(grid, leaves, active.length);
  const ornaments = Math.max(remaining, Math.floor(active.length * 0.05));
  for (let i = 0; i < ornaments && spots.length > 0; i++) {
    const [y, x] = spots.splice(Math.floor(next() * spots.length), 1)[0];
    if (grid[y][x] !== STAR) grid[y][x] = ORNAMENTS[i % ORNAMENTS.length];
  }
  return grid;
}

function home(seed: number): Result<'loadHome'> {
  const grid = Array.from({ length: HOME_ROWS }, () => Array<string>(WIDTH).fill(PAPER));
  for (const [x, y] of LETTERING) grid[y - LETTERING_LIFT][x] = TRUNK;
  return { rows: rows(grid), flakes: snow(FLAKES, generator(seed)) };
}

async function site(native?: NativeModule | null): Promise<string> {
  if (!native?.available) return SITE_URL;
  try {
    const reply = await native.later({});
    return typeof reply.origin === 'string' ? reply.origin : SITE_URL;
  } catch {
    return SITE_URL;
  }
}

async function tree(userName: string, seed: number, now: number, native?: NativeModule | null): Promise<Tree> {
  const all = await days(userName, now);
  const origin = await site(native);
  const next = generator(seed);
  const green = all.filter((d) => d.count > 0).length;
  const grid = drawTree(all, next);
  return {
    userName,
    origin,
    path: `/tree?userName=${encodeURIComponent(userName)}`,
    total: all.reduce((sum, d) => sum + d.count, 0),
    green,
    snowy: FLAKES - green,
    rows: rows(grid),
    scene: scene(grid),
    sky: NIGHT,
    flakes: snow(FLAKES - green, next),
  };
}

const sources: Sources = {
  loadHome: ([seed]) => home(seed),
  loadTree: ([userName, seed, now], _store, _storage, native) => tree(userName, seed, now, native),
  findUser: async ([userName, now]) => {
    try {
      await days(userName, now);
      return { ok: true };
    } catch {
      return { ok: false };
    }
  },
};
export const answer: Answer = (source, args, store, storage, native) => sources[source](args, store, storage, native);
