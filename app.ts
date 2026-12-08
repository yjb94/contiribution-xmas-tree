import type { Answer, NativeModule, Result, Sources } from './app.contract.d.ts';
import { LETTERING } from './constants.ts';
import { colourOf, EMPTY, generator, GREENS, plant, TRUNK, YEAR, type Day, type Kind, type Level, type Planted } from './tree.ts';

const GITHUB = 'https://api.github.com';
const TOKEN = import.meta.env.GITHUB_TOKEN ?? '';
// Shared links start with the page's own address on the web; a native host has none, so the build names the site.
const SITE_URL = import.meta.env.SITE_URL ?? 'http://127.0.0.1:8765';
export const grants = `net.fetch ${GITHUB}`;

const WEEK = 7;
const FLAKES = 365;
// The contract's Snow draws a flake this many per cent of the grid across.
const FLAKE_WIDE = 2.5;
const DAY_MS = 24 * 60 * 60 * 1000;
const YEAR_MS = 365 * DAY_MS;

const NIGHT = '#25305d';
const SNOW = '#ebedf0';
// The home's 3D field: the mock's #2b3768 as its light drew it, a little lighter than the night it fades into.
const GROUND = '#2d3b7f';
// The home's three lines of title stand this many cells apart in depth.
const LINE_APART = 10;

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
  const header = [`sky ${NIGHT.slice(1)}`, `snow ${SNOW.slice(1)}`, `blank ${EMPTY.slice(1)}`, `axis ${axis}`];
  return [...header, ...paints, ...cells, ...depth, ...days, ...snowfall].join('\n');
}

// The calendar the tree screen lays down while GitHub answers (gpu/src/scene.rs): the days GitHub answers for, its UTC
// dates from a year before `now` to `now`, a column per week from Sunday, every one blank.
function calendar(now: number): { scene: string; weeks: number } {
  const first = Math.floor((now - YEAR_MS) / DAY_MS);
  const count = Math.floor(now / DAY_MS) - first + 1;
  // 1 January 1970 was a Thursday.
  const from = (first + 4) % WEEK;
  const days = Array.from({ length: count }, (_, i) => `day ${Math.floor((from + i) / WEEK)} ${(from + i) % WEEK} e`);
  const blank = EMPTY.slice(1);
  return {
    scene: [`sky ${NIGHT.slice(1)}`, `snow ${SNOW.slice(1)}`, `blank ${blank}`, `paint e empty ${blank}`, ...days].join('\n'),
    weeks: Math.floor((from + count - 1) / WEEK) + 1,
  };
}

// GitHub answers a year of days once per user name, so a tree opened again draws at once; a failed answer is
// forgotten, so the next try asks again.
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

// The darkest green hardly shows on the night sky, so the title is written in the lighter three.
const TITLE_GREENS = GREENS.slice(0, 3);

// Runs of consecutive numbers: the title's lines by row, and a line's letters by column.
const runs = (values: number[]): number[][] =>
  [...new Set(values)].sort((a, b) => a - b).reduce<number[][]>((out, v) => {
    const last = out[out.length - 1];
    if (last && v === last[last.length - 1] + 1) last.push(v);
    else out.push([v]);
    return out;
  }, []);

// The home's GPU surface reads this text (gpu/src/home.rs): each letter of the title a tree, its leaves the letter's
// cells, the lines at three depths. A leaf lies flat in the colour the 2D title gives its cell; standing, a letter's
// top row is the lightest green and the rest the darker three.
function homeScene(flat: (x: number, y: number) => string, next: () => number): string {
  const lines = runs(LETTERING.map(([, y]) => y));
  const letters = lines.flatMap((ys, i) => {
    const line = LETTERING.filter(([, y]) => ys.includes(y));
    const depth = (i - (lines.length - 1) / 2) * LINE_APART;
    return runs(line.map(([x]) => x)).map((xs) => {
      const cells = line.filter(([x]) => xs.includes(x));
      const top = Math.min(...cells.map(([, y]) => y));
      const leaves = cells.map(([x, y]) => {
        const up = y === top ? GREENS[0] : GREENS[1 + Math.floor(next() * 3)];
        return `leaf ${x} ${y} ${up.slice(1)} ${flat(x, y).slice(1)}`;
      });
      return [`letter ${depth} ${Math.max(...ys)}`, ...leaves].join('\n');
    });
  });
  return [`sky ${NIGHT.slice(1)}`, `ground ${GROUND.slice(1)}`, `snow ${SNOW.slice(1)}`, `trunk ${TRUNK.slice(1)}`, ...letters].join('\n');
}

// A native host draws the 3D scenes; the web asks its page whether the browser has WebGPU, and draws 2D if the page cannot say.
async function canDraw(native?: NativeModule | null): Promise<boolean> {
  if (!native?.available) return true;
  try {
    return (await native.later({})).gpu === true;
  } catch {
    return false;
  }
}

// The title is contributions on the night sky: the lettering's cells and clear ones between them.
async function home(seed: number, native?: NativeModule | null): Promise<Result<'loadHome'>> {
  const next = generator(seed);
  const xs = LETTERING.map(([x]) => x);
  const ys = LETTERING.map(([, y]) => y);
  const [left, top] = [Math.min(...xs), Math.min(...ys)];
  const grid = Array.from({ length: Math.max(...ys) - top + 1 }, () => Array<string>(Math.max(...xs) - left + 1).fill('transparent'));
  for (const [x, y] of LETTERING) grid[y - top][x - left] = TITLE_GREENS[Math.floor(next() * TITLE_GREENS.length)];
  const flakes = snow(FLAKES, next);
  return { rows: rows(grid), flakes, snow: SNOW, scene: homeScene((x, y) => grid[y - top][x - left], next), gpu: await canDraw(native) };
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
  loadHome: ([seed], _store, _storage, native) => home(seed, native),
  loadTree: ([userName, seed, now], _store, _storage, native) => tree(userName, seed, now, native),
  loadCalendar: async ([now]) => calendar(now),
};
export const answer: Answer = (source, args, store, storage, native) => sources[source](args, store, storage, native);
