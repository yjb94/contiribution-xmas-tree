import type { Answer, NativeModule, Result, Sources } from './app.contract.d.ts';
import { LETTERING } from './constants.ts';
import { colourOf, EMPTY, generator, GREENS, plant, YEAR, type Day, type Kind, type Level, type Planted } from './tree.ts';

const GITHUB = 'https://api.github.com';
const TOKEN = import.meta.env.GITHUB_TOKEN ?? '';
// Shared links start with the page's own address on the web; a native host has none, so the build names the site.
const SITE_URL = import.meta.env.SITE_URL ?? 'http://127.0.0.1:8765';
export const grants = `net.fetch ${GITHUB}`;

const WEEK = 7;
const FLAKES = 365;
// The contract's Snow draws a flake this many per cent of the grid across.
const FLAKE_WIDE = 2.5;
const YEAR_MS = 365 * 24 * 60 * 60 * 1000;

const NIGHT = '#25305d';
const SNOW = '#ebedf0';

type Tree = Result<'loadTree'>;
type Row = Tree['rows'][number];
type Flake = Tree['flakes'][number];

const QUERY = `query($username: String!, $from: DateTime!, $to: DateTime!) {
  user(login: $username) {
    contributionsCollection(from: $from, to: $to) {
      contributionCalendar { weeks { contributionDays { contributionCount contributionLevel } } }
    }
  }
}`;

const rows = (grid: string[][]): Row[] => grid.map((cells, y) => ({ id: `r${y}`, cells }));

const snow = (count: number, next: () => number): Flake[] =>
  Array.from({ length: Math.max(0, count) }, (_, i) => ({
    id: `f${i}`,
    left: Math.round(next() * (1000 - FLAKE_WIDE * 10)) / 10,
    delay: Math.round(next() * 4000),
    duration: 5000 + Math.round(next() * 7000),
    depth: Math.round((next() * 2 - 1) * 1000) / 1000,
  }));

// The tree screen's GPU surface reads this text (gpu/src/scene.rs), one record per line.
function scene({ grid, roles, homes, stacks, columns, axis }: Planted, all: Day[], flakes: Flake[]): string {
  // The days that are snow become the last snowflakes, one each; any before them fall from the sky.
  const born = all.flatMap((d, i) => (roles.get(d) === 'snow' ? [i] : []));
  const unborn = flakes.length - born.length;
  const keys = new Map<string, string>();
  const paints: string[] = [];
  const paint = (kind: Kind | 'empty', color: string) => {
    const name = `${kind} ${color.slice(1).toLowerCase()}`;
    let key = keys.get(name);
    if (!key) {
      key = String.fromCharCode(97 + keys.size);
      keys.set(name, key);
      paints.push(`paint ${key} ${name}`);
    }
    return key;
  };
  const cells = grid.map((row) => `row ${row.map((c) => (c ? paint(c.kind, c.color) : '.')).join('')}`);
  const depth = [...stacks].map(([at, blocks]) => {
    const [row, column] = [Math.floor(at / columns), at % columns];
    const kind = grid[row][column]?.kind === 'trunk' ? 'trunk' : 'leaf';
    return `stack ${column} ${row} ${blocks.map((c) => paint(kind, c)).join('')}`;
  });
  const days = all.map((d) => {
    const home = homes.get(d);
    return `day ${d.week} ${d.weekday} ${paint(d.count > 0 ? 'leaf' : 'empty', colourOf(d))}${home ? ` ${roles.get(d)} ${home[1]} ${home[0]}` : ''}`;
  });
  // The DOM draws a flake FLAKE_WIDE per cent of the grid across from `left` per cent; the scene takes its centre.
  const snowfall = flakes.map(
    (f, i) => `flake ${((f.left + FLAKE_WIDE / 2) / 100) * columns} ${f.depth} ${f.delay} ${f.duration}${i < unborn ? '' : ` ${born[i - unborn]}`}`,
  );
  const header = [`sky ${NIGHT.slice(1)}`, `snow ${SNOW.slice(1)}`, `axis ${axis}`];
  return [...header, ...paints, ...cells, ...depth, ...days, ...snowfall].join('\n');
}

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
  return weeks.flatMap((w: { contributionDays: { contributionCount: number; contributionLevel: Level }[] }, week: number) => {
    // Every week runs from Sunday but the first, which starts on the day the year does.
    const first = week === 0 ? WEEK - w.contributionDays.length : 0;
    return w.contributionDays.map((d, i) => ({
      count: d.contributionCount, level: d.contributionLevel, week, weekday: first + i,
    }));
  });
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

// The darkest green hardly shows on an empty cell, so the title is written in the lighter three.
const TITLE_GREENS = GREENS.slice(0, 3);

// The title is contributions on a graph of empty days one cell wider than the lettering all round.
function home(seed: number): Result<'loadHome'> {
  const next = generator(seed);
  const xs = LETTERING.map(([x]) => x);
  const ys = LETTERING.map(([, y]) => y);
  const [left, top] = [Math.min(...xs) - 1, Math.min(...ys) - 1];
  const grid = Array.from({ length: Math.max(...ys) - top + 2 }, () => Array<string>(Math.max(...xs) - left + 2).fill(EMPTY));
  for (const [x, y] of LETTERING) grid[y - top][x - left] = TITLE_GREENS[Math.floor(next() * TITLE_GREENS.length)];
  return { rows: rows(grid), flakes: snow(FLAKES, next), snow: SNOW };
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
  const planted = plant(all, next);
  const flakes = snow(YEAR - green, next);
  return {
    userName,
    origin,
    path: `/tree?userName=${encodeURIComponent(userName)}`,
    total: all.reduce((sum, d) => sum + d.count, 0),
    rows: rows(planted.grid.map((cells) => cells.map((c) => c?.color ?? NIGHT))),
    scene: scene(planted, all, flakes),
    snow: SNOW,
    flakes,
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
