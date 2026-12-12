// The tree a year of contributions grows into: a fir whose leaves are the green days, one each,
// placed so the darker days fall where the tree is in shade. Pure: `next` is the only randomness.

export type Level = 'NONE' | 'FIRST_QUARTILE' | 'SECOND_QUARTILE' | 'THIRD_QUARTILE' | 'FOURTH_QUARTILE';
// A day of the year as GitHub's calendar lays it out: a column per week, a row per weekday from Sunday.
export type Day = { count: number; level: Level; week: number; weekday: number };
export type Kind = 'leaf' | 'ornament' | 'star' | 'trunk';
// What a day of the year becomes: a green day is a leaf or an ornament, a day without a contribution snow.
export type Role = 'leaf' | 'ornament' | 'snow';
export type Cell = { kind: Kind; color: string };
export type Spot = readonly [row: number, column: number];

export type Planted = {
  columns: number;
  rows: number;
  // The column the tree stands on.
  axis: number;
  grid: (Cell | null)[][];
  roles: Map<Day, Role>;
  // The cell each green day became, a leaf or an ornament.
  homes: Map<Day, Spot>;
  // How dark a leaf's place is, about 0 in full light to 1; the darker the day, the darker its place.
  shade: Map<Day, number>;
  // A cell's blocks in the 3D view, back to front, by `row * columns + column`. A leaf or trunk cell
  // missing here is one block of its own colour.
  stacks: Map<number, string[]>;
};

export const TRUNK = '#5b3528';
const STAR = '#eac575';
const ORNAMENTS = ['#a83a30', '#4f6a9a'];
const LEVELS: Level[] = ['NONE', 'FIRST_QUARTILE', 'SECOND_QUARTILE', 'THIRD_QUARTILE', 'FOURTH_QUARTILE'];
// The calendar's colours, GitHub's steps muted into a fir on a snowy night: an empty day, then a green day by tone, lightest first.
export const EMPTY = '#363e5c';
export const GREENS = ['#a9c48a', '#6b9460', '#426648', '#22382c'];

// A green day's tone, 1 (lightest) to 4; a day with contributions is green even when GitHub ranks it NONE.
const tone = (d: Day) => Math.max(1, LEVELS.indexOf(d.level));
export const colourOf = (d: Day) => (d.count > 0 ? GREENS[tone(d) - 1] : EMPTY);

// The canvas keeps the grid's proportions; the tree fills this share of its height and at most this of its width.
const ASPECT = 40 / 55;
const MIN_ROWS = 19;
const FILL_HIGH = 0.86;
const FILL_WIDE = 0.8;
// The crown's half-width at its foot, as a share of its height: a short crown spreads wider, or its tiers
// would be too steep for a step to show in cells.
const SPREAD = [0.34, 0.5];
const SPREAD_BY = [30, 8];
const spread = (height: number) =>
  SPREAD[0] + (SPREAD[1] - SPREAD[0]) * Math.min(1, Math.max(0, (SPREAD_BY[0] - height) / (SPREAD_BY[0] - SPREAD_BY[1])));
// Where a tier meets the one above, it is at most this share as wide as that tier's tips.
const TUCK = 0.4;
// A tier's tips hang below the middle of its hem by this share of the tier's height.
const DROOP = 0.25;
// Hanging tips reach at least this many cells beyond where the tier below them starts.
const CLEAR = 3;
// The most a hem or side strays from its line, in cells: none on a crown up to the first height in rows,
// all of it from the second. A small crown has no cells to spare for it.
const UNEVEN = 0.7;
const UNEVEN_FROM = [12, 36];
// A year's worth of snow: one flake for each of this many days less the green ones.
export const YEAR = 365;
// One ornament for this many green days, rounded down, and at least one on a tree with leaves. They keep off
// the crown's top rows, under the star.
const ORNAMENT_EVERY = 9;
const UNDER_STAR = 2;
// Light comes from the upper left and a little in front: x right, y up, z toward the viewer.
const LIGHT = unit([-0.55, 0.7, 0.45]);
// How far a leaf's shade may stray, so the tones do not lie in clean bands.
const SCATTER = 0.08;
// A tree with no green days is a bare trunk this tall. A crown whose foot reaches this many cells either side
// stands on a trunk three cells wide, a smaller one on a single column.
const BARE = 5;
const TRUNK_WIDE = 6;

const STARS: Record<number, string[]> = {
  1: ['#'],
  3: ['.#.', '###', '.#.'],
  5: ['..#..', '.###.', '#####', '.###.', '.#.#.'],
};

// One layer of branches: a cone with a drooping hem, in rows below the crown's top and columns from the axis.
type Tier = {
  apex: number;
  slope: number;
  // The hem's middle, and how far its tips hang below that.
  hem: number;
  droop: number;
  reach: number;
  // Seeded unevenness of the hem along x and of each side down the tier, in cells.
  ragged: (x: number) => number;
  jagged: (y: number, side: number) => number;
};

// A tier's seeded wobbles, drawn once so the crown keeps them while it is scaled to size.
type Grain = { hem: (u: number) => number; left: (v: number) => number; right: (v: number) => number };

// A cell of the crown in those coordinates, with how far inside each tier it lies, in cells.
type Plot = { x: number; y: number; depth: number; within: number[] };

const key = (x: number, y: number) => (y + 512) * 2048 + (x + 1024);
const odd = (n: number) => (n % 2 === 0 ? n + 1 : n);

function unit(v: number[]): number[] {
  const n = Math.hypot(...v);
  return v.map((c) => c / n);
}

// Values from -1 to 1 at evenly spaced points from 0 to 1, read between them.
function wobble(points: number, next: () => number) {
  const values = Array.from({ length: points }, () => next() * 2 - 1);
  return (u: number) => {
    const at = Math.min(Math.max(u, 0), 1) * (points - 1);
    const i = Math.min(Math.floor(at), points - 2);
    return values[i] + (values[i + 1] - values[i]) * (at - i);
  };
}

function tiersFor(height: number, grains: Grain[]): Tier[] {
  const foot = spread(height) * height;
  const uneven = UNEVEN * Math.min(1, Math.max(0, (height - UNEVEN_FROM[0]) / (UNEVEN_FROM[1] - UNEVEN_FROM[0])));
  const tiers: Tier[] = [];
  grains.forEach((g, i) => {
    // Each tier down is a little taller than the one above and reaches out further.
    const tip = height * ((i + 1) / grains.length) ** 1.15;
    const reach = foot * (tip / height) ** 0.85;
    const above = tiers[i - 1];
    // Below the hem of the tier over it, a tier starts on the next row, narrower each side than that tier's
    // last two rows, so the step shows however small the tree is and even if the last row falls away.
    const [from, start] = above
      ? (() => {
          const last = Math.floor(above.hem);
          return [last + 1, Math.max(-0.3, Math.min(TUCK * above.reach, above.slope * (last - 1 - above.apex) - 0.5))];
        })()
      : [-0.5, 0];
    // Tips that hang less than a row, or not clear of the tier below, would only blur the step.
    const sag = DROOP * (tip - (above ? from : 0));
    const droop = sag >= 1 && reach * (1 - TUCK) >= CLEAR ? sag : 0;
    // The tier is full width on its last row, so the tips hang from its widest row rather than thinning it,
    // and that row is a whole one wherever the hem would fall between rows.
    const last = Math.max(Math.ceil(from) + 1, Math.floor(tip - droop));
    const hem = last + 0.5;
    const slope = (reach - start) / (last - from);
    const apex = from - start / slope;
    tiers.push({
      apex,
      slope,
      hem,
      droop,
      reach,
      // The hem only frays upward, so it never reaches down into the row where the tier below steps in.
      ragged: (x) => (uneven * (g.hem((x / reach + 1.25) / 2.5) - 1)) / 2,
      // Ragged toward the tips, clean where the tier leaves the trunk, so its step stays sharp.
      jagged: (y, side) => {
        const down = Math.min(1, Math.max(0, (y - from) / (tip - from)));
        return 0.7 * uneven * down * (side < 0 ? g.left : g.right)(down);
      },
    });
  });
  return tiers;
}

// How far inside tier `t` a point lies, in cells; negative outside.
function inside(t: Tier, x: number, y: number, height: number): number {
  // The top of the crown stays a clean point.
  const calm = Math.min(1, y / (0.15 * height));
  // Below the hem the tips hang straight down rather than flaring on.
  const half = Math.min(t.reach, t.slope * (y - t.apex)) + calm * t.jagged(y, x);
  // A cell belongs to a row as wide as `half` when it overlaps it, so rows round to whole cells rather than shrink.
  const side = (half + 0.5 - Math.abs(x)) / Math.hypot(1, t.slope);
  const hem = t.hem + t.droop * Math.min(1, Math.abs(x) / t.reach) ** 2 + calm * t.ragged(x);
  return Math.min(side, hem - y);
}

// Every cell the crown could take, deepest inside first.
function rank(tiers: Tier[], height: number): Plot[] {
  const wide = Math.ceil(spread(height) * height) + 3;
  const plots: Plot[] = [];
  for (let y = 0; y <= Math.ceil(height) + 2; y++) {
    for (let x = -wide; x <= wide; x++) {
      const within = tiers.map((t) => inside(t, x, y, height));
      plots.push({ x, y, depth: Math.max(...within), within });
    }
  }
  return plots.sort((a, b) => b.depth - a.depth || a.y - b.y || Math.abs(a.x) - Math.abs(b.x) || a.x - b.x);
}

const NEIGHBOURS = [[1, 0], [-1, 0], [0, 1], [0, -1]];

// The cells that drift loose of the crown, and the gaps it closes around.
function flaws(chosen: Set<number>, ranked: Plot[]): { loose: number[]; holes: number[] } {
  const plots = ranked.filter((p) => chosen.has(key(p.x, p.y)));
  const root = plots[0];
  const reached = new Set([key(root.x, root.y)]);
  for (const stack = [root]; stack.length; ) {
    const p = stack.pop()!;
    for (const [dx, dy] of NEIGHBOURS) {
      const k = key(p.x + dx, p.y + dy);
      if (chosen.has(k) && !reached.has(k)) {
        reached.add(k);
        stack.push({ ...p, x: p.x + dx, y: p.y + dy });
      }
    }
  }
  const xs = plots.map((p) => p.x), ys = plots.map((p) => p.y);
  const [x0, x1, y0, y1] = [Math.min(...xs) - 1, Math.max(...xs) + 1, Math.min(...ys) - 1, Math.max(...ys) + 1];
  const outside = new Set([key(x0, y0)]);
  for (const stack = [[x0, y0]]; stack.length; ) {
    const [x, y] = stack.pop()!;
    for (const [dx, dy] of NEIGHBOURS) {
      const [nx, ny] = [x + dx, y + dy];
      const k = key(nx, ny);
      if (nx >= x0 && nx <= x1 && ny >= y0 && ny <= y1 && !chosen.has(k) && !outside.has(k)) {
        outside.add(k);
        stack.push([nx, ny]);
      }
    }
  }
  const holes: number[] = [];
  for (let y = y0; y <= y1; y++) for (let x = x0; x <= x1; x++) {
    const k = key(x, y);
    if (!chosen.has(k) && !outside.has(k)) holes.push(k);
  }
  return { loose: [...chosen].filter((k) => !reached.has(k)), holes };
}

// The `size` deepest cells, mended until every one holds on to the crown and no gap is closed in.
// The spire is one cell wide, so its cells look shallow; trimming them would blunt the top.
function settle(ranked: Plot[], size: number, spire: number): Plot[] {
  const chosen = new Set(ranked.slice(0, size).map((p) => key(p.x, p.y)));
  const touches = (p: Plot, wanted: boolean) => NEIGHBOURS.some(([dx, dy]) => chosen.has(key(p.x + dx, p.y + dy)) === wanted);
  for (let round = 0; round < 64; round++) {
    const { loose, holes } = flaws(chosen, ranked);
    if (loose.length === 0 && holes.length === 0) break;
    holes.forEach((k) => chosen.add(k));
    loose.forEach((k) => chosen.delete(k));
    for (let i = ranked.length - 1; chosen.size > size && i > 0; i--) {
      const p = ranked[i];
      if (p.y > spire && chosen.has(key(p.x, p.y)) && touches(p, false)) chosen.delete(key(p.x, p.y));
    }
    for (let i = 0; chosen.size < size && i < ranked.length; i++) {
      const p = ranked[i];
      if (!chosen.has(key(p.x, p.y)) && touches(p, true)) chosen.add(key(p.x, p.y));
    }
  }
  return ranked.filter((p) => chosen.has(key(p.x, p.y)));
}

// Exactly `size` cells of a crown, its tiers scaled so their outline holds about that many.
function crown(size: number, next: () => number): { plots: Plot[]; height: number; edge: number } {
  let height = Math.sqrt(size / 0.27);
  const count = Math.min(5, Math.max(3, Math.round(height / 9)));
  const grains = Array.from({ length: count }, () => ({ hem: wobble(12, next), left: wobble(6, next), right: wobble(6, next) }));
  for (let round = 0; round < 4; round++) {
    const within = rank(tiersFor(height, grains), height).filter((p) => p.depth > 0).length;
    height *= Math.sqrt(size / Math.max(1, within));
  }
  const tiers = tiersFor(height, grains);
  const ranked = rank(tiers, height);
  return { plots: settle(ranked, size, 0.2 * height), height, edge: ranked[size - 1].depth };
}

// The uppermost tier a plot lies in at the crown's edge: an upper tier's hem covers the top of the one below.
function tierOf(p: Plot, edge: number): number {
  const i = p.within.findIndex((d) => d >= edge - 1e-9);
  return i >= 0 ? i : p.within.indexOf(p.depth);
}

// What each day becomes. The green days fall in as many equal stretches of the year as there are ornaments,
// and `next` picks one day in each to be an ornament, so they light up all through the year; the other green
// days are leaves. The year's last days without a contribution are the snow, as many as a year's worth of
// flakes allows.
export function roles(days: Day[], next: () => number): Map<Day, Role> {
  const green = days.filter((d) => d.count > 0);
  const balls = green.length ? Math.max(1, Math.floor(green.length / ORNAMENT_EVERY)) : 0;
  const picked = Array.from({ length: balls }, (_, j) => {
    const from = Math.floor((j * green.length) / balls);
    const to = Math.floor(((j + 1) * green.length) / balls);
    return green[from + Math.floor(next() * (to - from))];
  });
  const empty = days.filter((d) => d.count === 0);
  const snow = empty.slice(Math.max(0, empty.length - Math.max(0, YEAR - green.length)));
  const roles = new Map<Day, Role>(green.map((d) => [d, 'leaf']));
  for (const d of picked) roles.set(d, 'ornament');
  for (const d of snow) roles.set(d, 'snow');
  return roles;
}

const apart = (a: Plot, b: Plot) => (a.x - b.x) ** 2 + (a.y - b.y) ** 2;

// Cells that sit at the middles of as many equal parts of `cells`, starting from `points`: each part is the
// cells nearest its centre, and each centre moves to the cell nearest its part's middle until none moves. A
// centre stays among the cells that share its `place`.
function relax(cells: Plot[], points: Plot[], place: (p: Plot) => number): Plot[] {
  for (let round = 0; round < 50 && points.length; round++) {
    const parts = points.map(() => [] as Plot[]);
    for (const p of cells) {
      let near = 0;
      points.forEach((q, j) => { if (apart(p, q) < apart(p, points[near])) near = j; });
      parts[near].push(p);
    }
    const moved = parts.map((part, j) => {
      if (!part.length) return points[j];
      const middle = { x: part.reduce((s, p) => s + p.x, 0) / part.length, y: part.reduce((s, p) => s + p.y, 0) / part.length } as Plot;
      const home = place(points[j]);
      return cells.filter((p) => place(p) === home).reduce((a, b) => (apart(b, middle) < apart(a, middle) ? b : a));
    });
    if (moved.every((p, j) => p === points[j])) break;
    points = moved;
  }
  return points;
}

// `count` cells spread through a region row by row.
const sample = (region: Plot[], count: number) => {
  const rows = [...region].sort((a, b) => a.y - b.y || a.x - b.x);
  return Array.from({ length: count }, (_, j) => rows[Math.floor(((j + 0.5) * rows.length) / count)]);
};

// Ornaments spread evenly over the crown. Each tier takes a share as large as its share of the crown, at
// least one while there are enough to go round, half on each side of the axis; within its tier and side each
// settles at the middle of an equal part of the crown, so none crowds toward a hem, an edge or another.
function hang(plots: Plot[], edge: number, count: number, next: () => number): Plot[] {
  const pool = plots.filter((p) => p.x !== 0 && p.y >= UNDER_STAR);
  // A crown of a few cells has no tiers or sides to share out.
  if (pool.length < 4 * count) return apartFrom(plots, relax(plots, sample(plots, Math.min(count, plots.length)), () => 0));
  const tierAt = new Map(pool.map((p) => [p, tierOf(p, edge)]));
  const order = [...new Set(tierAt.values())].sort((a, b) => a - b);
  const sizes = order.map((t) => pool.filter((p) => tierAt.get(p) === t).length);
  const quotas = sizes.map((n) => (count * n) / pool.length);
  const given = quotas.map((q) => Math.max(count >= order.length ? 1 : 0, Math.floor(q)));
  const byRemainder = quotas.map((q, i) => [q - given[i], i]).sort((a, b) => b[0] - a[0] || a[1] - b[1]).map(([, i]) => i);
  for (let k = 0; given.reduce((a, b) => a + b, 0) < count; k++) given[byRemainder[k % order.length]]++;
  for (let k = order.length - 1; given.reduce((a, b) => a + b, 0) > count; k--) if (given[byRemainder[k]] > 1) given[byRemainder[k]]--;
  // The tiers whose ornaments do not halve evenly give the extra one to each side in turn.
  let side = next() < 0.5 ? -1 : 1;
  const start: Plot[] = [];
  order.forEach((t, i) => {
    const extra = given[i] % 2;
    for (const s of [-1, 1]) {
      const half = pool.filter((p) => tierAt.get(p) === t && Math.sign(p.x) === s);
      start.push(...sample(half, Math.min(half.length, Math.floor(given[i] / 2) + (extra && s === side ? 1 : 0))));
    }
    if (extra) side = -side;
  });
  return apartFrom(pool, relax(pool, start, (p) => 2 * tierAt.get(p)! + (p.x > 0 ? 1 : 0)));
}

// Two middles can still touch: the later one moves to the nearest cell clear of all.
function apartFrom(cells: Plot[], points: Plot[]): Plot[] {
  const placed: Plot[] = [];
  const clear = (p: Plot) => placed.every((q) => Math.max(Math.abs(p.x - q.x), Math.abs(p.y - q.y)) > 1);
  for (const p of points) {
    const near = [...cells].sort((a, b) => apart(a, p) - apart(b, p));
    placed.push(near.find(clear) ?? near.find((q) => !placed.includes(q))!);
  }
  return placed;
}

// How far each cell's column of blocks reaches in front and behind in the 3D view: its row turns
// about the axis, each run of foliage or trunk out to its own far end on that side.
function depths(grid: (Cell | null)[][], axis: number): number[][] {
  const group = (c: Cell | null) => (c === null || c.kind === 'star' ? '' : c.kind === 'trunk' ? 'trunk' : 'foliage');
  return grid.map((row) => {
    const deep = row.map(() => -1);
    for (let start = 0; start < row.length; ) {
      let end = start;
      while (end + 1 < row.length && group(row[end + 1]) === group(row[start])) end++;
      if (group(row[start])) {
        for (let c = start; c <= end; c++) {
          const dx = c - axis;
          const far = dx < 0 ? axis - start : end - axis;
          deep[c] = Math.floor(Math.sqrt(Math.max(0, far * far - dx * dx)));
        }
      }
      start = end + 1;
    }
    return deep;
  });
}

// How dark a block lies, about 0 in full light to 1: turned from the light, in the shadow of the
// branches between it and the light, and closed in by the tree around it.
function shading(deep: number[][]) {
  const filled = (c: number, r: number, z: number) => (deep[r]?.[c] ?? -1) >= Math.abs(z);
  return (c: number, r: number, z: number): number => {
    const normal = [0, 0, 0];
    let around = 0, all = 0;
    for (let dr = -2; dr <= 2; dr++) for (let dc = -2; dc <= 2; dc++) for (let dz = -2; dz <= 2; dz++) {
      if (dr === 0 && dc === 0 && dz === 0) continue;
      const full = filled(c + dc, r + dr, z + dz);
      all++;
      if (full) around++;
      else if (Math.max(Math.abs(dr), Math.abs(dc), Math.abs(dz)) === 1) {
        const d = Math.hypot(dc, dr, dz);
        normal[0] += dc / d;
        normal[1] -= dr / d;
        normal[2] += dz / d;
      }
    }
    const facing = Math.hypot(...normal);
    if (facing < 1e-6) return 1;
    const lit = Math.max(0, normal.reduce((sum, n, i) => sum + n * LIGHT[i], 0) / facing);
    let shadow = 0;
    for (let t = 1.5; t <= 14 && !shadow; t += 0.75) {
      if (filled(Math.round(c + LIGHT[0] * t), Math.round(r - LIGHT[1] * t), Math.round(z + LIGHT[2] * t))) shadow = 1;
    }
    return 0.4 * shadow + 0.35 * (1 - lit) + 0.25 * (around / all);
  };
}

export function plant(days: Day[], next: () => number): Planted {
  const role = roles(days, next);
  const green = days.filter((d) => d.count > 0);
  const ornaments = green.filter((d) => role.get(d) === 'ornament');
  const { plots, height, edge } = green.length ? crown(green.length, next) : { plots: [] as Plot[], height: 0, edge: 0 };
  // The ornament days go to their places left to right in the order of the year, so they fly in without crossing.
  const hung = hang(plots, edge, ornaments.length, next).sort((a, b) => a.x - b.x || a.y - b.y);
  const balls = new Set(hung.map((p) => key(p.x, p.y)));

  // Everything in crown coordinates first: x columns from the axis, y rows down from the crown's top.
  const parts: { x: number; y: number; kind: Kind }[] = plots.map((p) => ({
    x: p.x, y: p.y, kind: balls.has(key(p.x, p.y)) ? 'ornament' : 'leaf',
  }));
  const lowest = new Map<number, number>();
  for (const p of plots) lowest.set(p.x, Math.max(lowest.get(p.x) ?? -1, p.y));
  const ground = plots.length ? Math.max(...plots.map((p) => p.y)) + Math.max(1, Math.round(0.08 * height)) : BARE - 1;
  const trunk = spread(height) * height >= TRUNK_WIDE ? 1 : 0;
  for (let x = -trunk; x <= trunk; x++) {
    for (let y = (lowest.get(x) ?? -1) + 1; y <= ground; y++) parts.push({ x, y, kind: 'trunk' });
  }
  const size = height < 26 && (height >= 12 || green.length === 0) ? 3 : height < 26 ? 1 : 5;
  const star = STARS[size];
  // The star stands on the topmost cell; a big one straddles it with its legs.
  const peak = parts.reduce((a, b) => (b.y < a.y || (b.y === a.y && Math.abs(b.x) < Math.abs(a.x)) ? b : a));
  const taken = new Set(parts.map((p) => key(p.x, p.y)));
  const legs = size === 5 && !taken.has(key(peak.x - 1, peak.y)) && !taken.has(key(peak.x + 1, peak.y));
  const bottom = peak.y - (legs ? 0 : 1);
  star.forEach((line, i) => [...line].forEach((c, j) => {
    if (c === '#') parts.push({ x: peak.x + j - (size >> 1), y: bottom - (size - 1 - i), kind: 'star' });
  }));

  const top = Math.min(...parts.map((p) => p.y));
  const wide = 2 * Math.max(...parts.map((p) => Math.abs(p.x))) + 1;
  let rows = Math.max(MIN_ROWS, Math.ceil((ground - top + 1) / FILL_HIGH));
  let columns = odd(Math.round(rows * ASPECT));
  if (columns * FILL_WIDE < wide) {
    columns = odd(Math.ceil(wide / FILL_WIDE));
    rows = Math.max(rows, Math.round(columns / ASPECT));
  }
  const axis = (columns - 1) / 2;
  const spot = (x: number, y: number): Spot => [y - ground + rows - 1, x + axis];
  const grid = Array.from({ length: rows }, () => Array<Cell | null>(columns).fill(null));
  const colour: Record<Kind, string> = { leaf: '', ornament: '', star: STAR, trunk: TRUNK };
  for (const p of parts) {
    const [r, c] = spot(p.x, p.y);
    grid[r][c] = { kind: p.kind, color: colour[p.kind] };
  }
  const homes = new Map<Day, Spot>();
  // Side by side, the balls take red and blue in turn.
  const first = Math.floor(next() * ORNAMENTS.length);
  hung.forEach((p, i) => {
    const [r, c] = spot(p.x, p.y);
    grid[r][c] = { kind: 'ornament', color: ORNAMENTS[(first + i) % ORNAMENTS.length] };
    homes.set(ornaments[i], [r, c]);
  });

  const deep = depths(grid, axis);
  const dark = shading(deep);
  const scatter = () => (next() * 2 - 1) * SCATTER;
  const leaves = parts.filter((p) => p.kind === 'leaf').map((p) => {
    const [r, c] = spot(p.x, p.y);
    return { r, c, dark: dark(c, r, deep[r][c]) + scatter() };
  }).sort((a, b) => b.dark - a.dark || a.r - b.r || a.c - b.c);
  const byTone = green.filter((d) => role.get(d) === 'leaf').map((d, i) => ({ d, i }))
    .sort((a, b) => tone(b.d) - tone(a.d) || a.i - b.i).map(({ d }) => d);
  const shade = new Map<Day, number>();
  // The least shade each tone was given, darkest tone first: a block behind takes the tone its shade reaches.
  const bands: [number, string][] = [];
  byTone.forEach((d, i) => {
    const { r, c } = leaves[i];
    grid[r][c] = { kind: 'leaf', color: colourOf(d) };
    homes.set(d, [r, c]);
    shade.set(d, leaves[i].dark);
    const last = bands.at(-1);
    if (last?.[1] === colourOf(d)) last[0] = leaves[i].dark;
    else bands.push([leaves[i].dark, colourOf(d)]);
  });
  const shadeOf = (d: number) => (bands.find(([least]) => d >= least) ?? bands.at(-1)!)[1];

  const stacks = new Map<number, string[]>();
  grid.forEach((row, r) => row.forEach((cell, c) => {
    if (!cell || cell.kind === 'star' || (deep[r][c] === 0 && cell.kind !== 'ornament')) return;
    const blocks: string[] = [];
    for (let z = -deep[r][c]; z <= deep[r][c]; z++) {
      blocks.push(cell.kind === 'trunk' ? TRUNK : z === deep[r][c] && cell.kind === 'leaf' ? cell.color : shadeOf(dark(c, r, z) + scatter()));
    }
    stacks.set(r * columns + c, blocks);
  }));
  return { columns, rows, axis, grid, roles: role, homes, shade, stacks };
}

export const generator = (a: number) => () => {
  a = (a + 0x6d2b79f5) | 0;
  let t = Math.imul(a ^ (a >>> 15), 1 | a);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};
