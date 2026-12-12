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

// The night, a little darker at the top of the screen than at its bottom. The scenes shade their sky between the two
// by height, and the contract's night() paints the same gradient behind them.
const NIGHT = ['#1b2036', '#2a3256'];
const SNOW = '#f1efe8';
const SKY = `sky ${NIGHT.map((c) => c.slice(1)).join(' ')}`;
// The ground the tree stands on is blocks: frosted winter grass a notch lighter than the bottom of the night, so it
// reads as ground and the snow shows on it, its tops in patches of these shades (the first the most), over earth that
// shows on the blocks' sides and the ground's cut edge.
const GROUND = ['#4a5f5a', '#435650', '#526861'];
const EARTH = '#6b5444';
const GROUND_RECORDS = [`ground ${GROUND.map((c) => c.slice(1)).join(' ')}`, `earth ${EARTH.slice(1)}`];
// The home's field stays near the night: flat, the title lies on it as the 2D title lies on the night sky, and its
// darkest green would hardly show on the tree's ground.
const FIELD = '#2b3354';
// The string of lights wound round the tree once it stands takes these colours in turn: warm lamplight, brighter than
// anything else on the tree.
const LIGHTS = ['#ffe2a0'];
// The home's three lines of title stand this many cells apart in depth.
const LINE_APART = 10;

type Tree = Result<'loadTree'>;
type Row = Tree['rows'][number];
type Flake = Tree['flakes'][number];
type Square = Tree['days'][number];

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

// Without WebGPU the contract plays the scene's intro (gpu/src/intro.rs) with a box for each day of the calendar: the
// calendar lays down in a wave, its green days pop one at a time in the year's order, then its ornament days, and then
// the green days fly to their cells and the empty ones whiten and fall as snow. In milliseconds, each from when its
// part starts: the pops from when the calendar has settled and GitHub has answered, the rest from the gathering.
const LAY_SPREAD = 400;
const SLANT = 1.5;
const GREEN_BEAT = 30;
const GREEN_SPREAD = 1800;
const QUICKEST = 150;
const POPPED = 400;
const BALL_BEAT = 60;
const BALL_SPREAD = 450;
const GATHER_SPREAD = 1300;
const STAGGER = 250;
const FALL = 700;
// The calendar keeps this per cent of the grid's width clear at each side, 13 pt on a 390 pt phone, and draws a day's
// square as GitHub does, inset by INSET of the distance between days at each side: a 10 px square on a 13 px pitch
// (gpu/src/intro.rs, EDGE and SQUARE). The last week has no gap after it.
const EDGE = 100 / 30;
const INSET = 1.5 / 13;
const pitchOf = (weeks: number) => (100 - 2 * EDGE) / (weeks - 2 * INSET);

// A box `b` per cent of the grid's width across, whose square is `side` per cent of it across, its top left `x` per cent
// of the grid's width from its left and `y` of those per cent down from the grid's middle: where it moves to, in per
// cent of the box, and how far it scales. The box moves and scales about its middle, so that it only translates and
// scales, which every host animates.
const pose = (b: number, side: number, x: number, y: number) => {
  const s = side / b;
  return { x: 100 * (x / b + s / 2 - 0.5), y: 100 * (y / b + s / 2 - 0.5), s };
};

// A day's box in the calendar, which lies across the grid's middle as the scene's does, before there is a tree: a box
// as wide as a day's place.
function laid(week: number, weekday: number, weeks: number): Square {
  const w = pitchOf(weeks);
  const at = pose(w, w, EDGE - INSET * w + w * week, (weekday - 3.5) * w);
  const lay = Math.round((LAY_SPREAD * (week + SLANT * weekday)) / (weeks - 1 + SLANT * 6));
  return {
    id: `w${week}d${weekday}`, b: w, cx: at.x, cy: at.y, cs: at.s, tx: at.x, ty: at.y, ts: at.s, lay,
    colour: '', ball: '', pop: 0, ballAt: 0, go: 0, fall: 0, steps: 1, whiten: 0, snowy: false, gone: false,
  };
}

// Each day's box through the intro, now as wide as a cell of the tree: a green day pops on its beat, an ornament day
// pops into its ball after them all, and at the gathering a green day flies to its cell, lowest rows first, and a snow
// day whitens and falls a day's place at a time to the grid's floor.
function squares({ grid, roles, homes, columns }: Planted, all: Day[], flakes: Flake[], next: () => number) {
  const weeks = Math.max(...all.map((d) => d.week)) + 1;
  const rows = grid.length;
  const b = 100 / columns;
  const w = pitchOf(weeks);
  const green = all.filter((d) => homes.has(d));
  const balls = green.filter((d) => roles.get(d) === 'ornament');
  const beat = Math.min(GREEN_BEAT, GREEN_SPREAD / Math.max(1, green.length - 1));
  const popMs = Math.round(Math.min(POPPED, Math.max(QUICKEST, (POPPED * beat) / GREEN_BEAT)));
  const greened = green.length ? beat * (green.length - 1) + popMs : 0;
  const ballBeat = Math.min(BALL_BEAT, BALL_SPREAD / Math.max(1, balls.length - 1));
  const pops = Math.round(greened + (balls.length ? ballBeat * (balls.length - 1) + POPPED : 0));
  const homeRows = green.map((d) => homes.get(d)![0]);
  const [lowest, highest] = [Math.max(...homeRows), Math.min(...homeRows)];
  const born = all.filter((d) => roles.get(d) === 'snow');
  const unborn = flakes.length - born.length;
  let lands = 0;
  const days = all.map((d): Square => {
    const left = EDGE - INSET * w + w * d.week;
    const from = pose(b, w, left, (d.weekday - 3.5) * w);
    const box = { ...laid(d.week, d.weekday, weeks), b, cx: from.x, cy: from.y, cs: from.s, tx: from.x, ty: from.y, ts: from.s };
    const home = homes.get(d);
    if (home) {
      const [r, c] = home;
      const to = pose(b, b, b * c, b * (r - rows / 2));
      const go = Math.round((GATHER_SPREAD * (lowest - r)) / Math.max(1, lowest - highest) + STAGGER * next());
      lands = Math.max(lands, go + FALL);
      const ball = roles.get(d) === 'ornament' ? grid[r][c]!.color : '';
      return {
        ...box, tx: to.x, ty: to.y, ts: to.s, colour: colourOf(d), ball, pop: Math.round(beat * green.indexOf(d)),
        ballAt: ball ? Math.round(greened + ballBeat * balls.indexOf(d)) : 0, go,
      };
    }
    const k = born.indexOf(d);
    if (k < 0 || unborn + k >= flakes.length) return { ...box, gone: true };
    const f = flakes[unborn + k];
    // Down to the grid's floor, half its height below its middle, by whole day's places.
    const steps = Math.max(1, Math.round((b * rows) / 2 / w - 1 - (d.weekday - 3.5)));
    const to = pose(b, w, left, (d.weekday - 3.5) * w + steps * w);
    return { ...box, ty: to.y, snowy: true, whiten: f.delay, fall: f.duration, steps };
  });
  return { days, popMs, pops, lands };
}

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
  const header = [
    SKY,
    ...GROUND_RECORDS,
    `snow ${SNOW.slice(1)}`,
    `lights ${LIGHTS.map((c) => c.slice(1)).join(' ')}`,
    `blank ${EMPTY.slice(1)}`,
    `axis ${axis}`,
  ];
  return [...header, ...paints, ...cells, ...depth, ...days, ...snowfall].join('\n');
}

// The calendar the tree screen lays down while GitHub answers (gpu/src/scene.rs): the days GitHub answers for, its UTC
// dates from a year before `now` to `now`, a column per week from Sunday, every one blank.
function calendar(now: number): { scene: string; weeks: number; days: Square[] } {
  const first = Math.floor((now - YEAR_MS) / DAY_MS);
  const count = Math.floor(now / DAY_MS) - first + 1;
  // 1 January 1970 was a Thursday.
  const from = (first + 4) % WEEK;
  const days = Array.from({ length: count }, (_, i) => `day ${Math.floor((from + i) / WEEK)} ${(from + i) % WEEK} e`);
  const blank = EMPTY.slice(1);
  const weeks = Math.floor((from + count - 1) / WEEK) + 1;
  return {
    scene: [SKY, ...GROUND_RECORDS, `snow ${SNOW.slice(1)}`, `blank ${blank}`, `paint e empty ${blank}`, ...days].join('\n'),
    weeks,
    days: Array.from({ length: count }, (_, i) => laid(Math.floor((from + i) / WEEK), (from + i) % WEEK, weeks)),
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
  return [SKY, `ground ${FIELD.slice(1)}`, `snow ${SNOW.slice(1)}`, `trunk ${TRUNK.slice(1)}`, ...letters].join('\n');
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
    // The night's gradient shows through the cells the tree leaves empty.
    rows: rows(planted.grid.map((cells) => cells.map((c) => c?.color ?? 'transparent'))),
    scene: scene(planted, all, flakes),
    snow: SNOW,
    flakes,
    ...squares(planted, all, flakes, next),
  };
}

const sources: Sources = {
  loadHome: ([seed], _store, _storage, native) => home(seed, native),
  loadTree: ([userName, seed, now], _store, _storage, native) => tree(userName, seed, now, native),
  loadCalendar: async ([now]) => calendar(now),
};
export const answer: Answer = (source, args, store, storage, native) => sources[source](args, store, storage, native);
