import { describe, expect, test } from 'bun:test';
import { colourOf, generator, plant, roles, TRUNK, type Cell, type Day, type Level, type Planted } from './tree.ts';

const LEVELS: Level[] = ['FIRST_QUARTILE', 'SECOND_QUARTILE', 'THIRD_QUARTILE', 'FOURTH_QUARTILE'];
const SEEDS = [1, 2, 3, 4, 5, 6];

// A year with `green` days that have contributions, spread over it, their levels taken in turn from `levels`.
function year(green: number, levels: Level[] = LEVELS): Day[] {
  const every = Math.floor(365 / Math.max(1, green));
  return Array.from({ length: 365 }, (_, i) => {
    const nth = i / every;
    if (i % every || nth >= green) return { count: 0, level: 'NONE', week: Math.floor(i / 7), weekday: i % 7 };
    const level = levels[nth % levels.length];
    return { count: LEVELS.indexOf(level) + 1, level, week: Math.floor(i / 7), weekday: i % 7 };
  });
}

const greenOf = (days: Day[]) => days.filter((d) => d.count > 0);
const ORNAMENTS = ['#a83a30', '#4f6a9a'];
// The green days a tree made ornaments.
const ballsOf = (t: Planted, days: Day[]) => new Set(greenOf(days).filter((d) => t.roles.get(d) === 'ornament'));
const mean = (xs: number[]) => xs.reduce((a, b) => a + b, 0) / xs.length;
const cells = (t: Planted) => t.grid.flatMap((row, r) => row.map((cell, c) => ({ r, c, cell })))
  .filter((x): x is { r: number; c: number; cell: Cell } => x.cell !== null);
const ofKind = (t: Planted, ...kinds: Cell['kind'][]) => cells(t).filter((x) => kinds.includes(x.cell.kind));
const foliage = (cell: Cell | null | undefined) => cell?.kind === 'leaf' || cell?.kind === 'ornament';

// The crown's tiers, top to bottom, as the rows each holds. A row's width is the run of crown through the
// axis, so tips hanging beside the tier below stay out of it. A tier begins where the crown, two or more
// cells narrower than the tier above at its widest, widens again.
function tiers(t: Planted): { row: number; width: number }[][] {
  const found: { row: number; width: number }[][] = [[]];
  t.grid.forEach((cells, row) => {
    if (!foliage(cells[t.axis])) return;
    let [left, right] = [t.axis, t.axis];
    while (foliage(cells[left - 1])) left--;
    while (foliage(cells[right + 1])) right++;
    const width = right - left + 1;
    const tier = found.at(-1)!;
    const widest = Math.max(0, ...tier.map((r) => r.width));
    if (tier.length >= 2 && width > tier.at(-1)!.width && widest - tier.at(-1)!.width >= 2) found.push([tier.pop()!, { row, width }]);
    else tier.push({ row, width });
  });
  return found;
}

const SIZES = [30, 120, 250, 365];

describe.each(SIZES)('a year with %d green days', (green) => {
  const days = year(green);
  const trees = SEEDS.map((seed) => plant(days, generator(seed)));

  test('has a cell per green day: one ornament for every nine, the rest leaves in their level colours', () => {
    for (const t of trees) {
      const balls = ballsOf(t, days);
      expect(balls.size).toBe(Math.max(1, Math.floor(green / 9)));
      expect(ofKind(t, 'leaf', 'ornament').length).toBe(green);
      expect(ofKind(t, 'ornament').length).toBe(balls.size);
      expect(t.homes.size).toBe(green);
      const spots = new Set<string>();
      for (const d of greenOf(days)) {
        const [r, c] = t.homes.get(d)!;
        if (balls.has(d)) {
          expect(t.grid[r][c]!.kind).toBe('ornament');
          expect(ORNAMENTS).toContain(t.grid[r][c]!.color);
        } else expect(t.grid[r][c]).toEqual({ kind: 'leaf', color: colourOf(d) });
        spots.add(`${r},${c}`);
      }
      expect(spots.size).toBe(green);
    }
  });

  test('grows three or more tiers, each wider than the one above', () => {
    for (const t of trees) {
      const found = tiers(t);
      expect(found.length).toBeGreaterThanOrEqual(3);
      const widest = found.map((tier) => Math.max(...tier.map((r) => r.width)));
      for (let i = 1; i < widest.length; i++) expect(widest[i]).toBeGreaterThan(widest[i - 1]);
    }
  });

  test('is one piece with no gaps inside', () => {
    for (const t of trees) {
      const all = cells(t);
      const filled = new Set(all.map(({ r, c }) => r * t.columns + c));
      const reached = new Set([all[0].r * t.columns + all[0].c]);
      const queue = [all[0]];
      while (queue.length) {
        const { r, c } = queue.pop()!;
        for (const [dr, dc] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) {
          const k = (r + dr) * t.columns + c + dc;
          if (c + dc < 0 || c + dc >= t.columns || !filled.has(k) || reached.has(k)) continue;
          reached.add(k);
          queue.push({ r: r + dr, c: c + dc });
        }
      }
      expect(reached.size).toBe(all.length);

      // Every empty cell is open to the edge of the grid.
      const open = new Set<number>();
      const edge: [number, number][] = [];
      for (let r = 0; r < t.rows; r++) for (let c = 0; c < t.columns; c++) {
        if ((r === 0 || c === 0 || r === t.rows - 1 || c === t.columns - 1) && !t.grid[r][c]) edge.push([r, c]);
      }
      for (const [r, c] of edge) open.add(r * t.columns + c);
      while (edge.length) {
        const [r, c] = edge.pop()!;
        for (const [dr, dc] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) {
          const [nr, nc] = [r + dr, c + dc];
          if (nr < 0 || nc < 0 || nr >= t.rows || nc >= t.columns || t.grid[nr][nc]) continue;
          if (open.has(nr * t.columns + nc)) continue;
          open.add(nr * t.columns + nc);
          edge.push([nr, nc]);
        }
      }
      expect(open.size + all.length).toBe(t.rows * t.columns);
    }
  });

  test('stands on a trunk under its middle, with the star on top', () => {
    for (const t of trees) {
      const trunk = ofKind(t, 'trunk');
      const columns = [...new Set(trunk.map(({ c }) => c))].sort((a, b) => a - b);
      expect(columns.length).toBeGreaterThan(0);
      expect(columns.reduce((a, b) => a + b, 0) / columns.length).toBe(t.axis);
      expect(t.grid[t.rows - 1].filter(Boolean).every((c) => c!.kind === 'trunk')).toBe(true);
      expect(t.grid[t.rows - 1][t.axis]?.kind).toBe('trunk');
      const foliage = ofKind(t, 'leaf', 'ornament');
      expect(Math.min(...trunk.map(({ r }) => r))).toBeGreaterThan(Math.min(...foliage.map(({ r }) => r)));

      const star = ofKind(t, 'star');
      expect(star.length).toBeGreaterThan(0);
      expect(Math.min(...star.map(({ r }) => r))).toBeLessThan(Math.min(...foliage.map(({ r }) => r)));
      const top = Math.min(...cells(t).map(({ r }) => r));
      expect(t.grid[top].filter(Boolean).every((c) => c!.kind === 'star')).toBe(true);
      expect(star.reduce((sum, { c }) => sum + c, 0) / star.length).toBe(t.axis);
    }
  });

  test('hangs its ornaments on the branches, never two touching, red and blue side by side', () => {
    for (const t of trees) {
      const balls = ofKind(t, 'ornament');
      expect(balls.length).toBe(Math.max(1, Math.floor(green / 9)));
      const colours = [...balls].sort((a, b) => a.c - b.c || a.r - b.r).map(({ cell }) => cell.color);
      colours.forEach((colour, i) => i && expect(colour).not.toBe(colours[i - 1]));
      const leafy = (r: number, c: number) => t.grid[r]?.[c]?.kind === 'leaf';
      for (const { r, c } of balls) {
        expect(leafy(r, c - 1) || leafy(r, c + 1) || leafy(r - 1, c) || leafy(r + 1, c)).toBe(true);
        for (const other of balls) {
          if (other.r === r && other.c === c) continue;
          expect(Math.max(Math.abs(other.r - r), Math.abs(other.c - c))).toBeGreaterThan(1);
        }
      }
    }
  });

  test('spreads its ornaments evenly: every tier, both sides, through each tier and over the whole crown', () => {
    for (const t of trees) {
      const balls = ofKind(t, 'ornament');
      const crown = ofKind(t, 'leaf', 'ornament');
      // Ornaments `spacing` apart in a lattice would cover the crown.
      const spacing = Math.sqrt(crown.length / balls.length);
      const starts = tiers(t).map((tier) => tier[0].row);
      const tierOf = (r: number) => starts.filter((s) => s <= r).length - 1;
      if (balls.length >= starts.length) {
        for (let i = 0; i < starts.length; i++) expect(balls.filter(({ r }) => tierOf(r) === i).length).toBeGreaterThan(0);
      }
      expect(Math.abs(balls.filter(({ c }) => c < t.axis).length - balls.filter(({ c }) => c > t.axis).length)).toBeLessThanOrEqual(1);
      if (balls.length < 6) continue;
      // Within its tier an ornament is as likely high as low: they do not line its hem. (With fewer than six,
      // one row moves the mean by more than this allows.)
      const within = balls.map(({ r }) => {
        const rows = crown.filter((x) => tierOf(x.r) === tierOf(r)).map((x) => x.r);
        return (r - mean(rows)) / (Math.max(...rows) - Math.min(...rows) + 1);
      });
      expect(Math.abs(mean(within))).toBeLessThan(0.15);
      const distance = (a: { r: number; c: number }, b: { r: number; c: number }) => Math.hypot(a.r - b.r, a.c - b.c);
      for (const b of balls) {
        expect(Math.min(...balls.filter((o) => o !== b).map((o) => distance(o, b)))).toBeGreaterThanOrEqual(0.4 * spacing);
      }
      // No part of the crown is far from an ornament. The axis and the rows under the star hold none, a gap
      // that does not shrink as the ornaments grow denser: a cell of slack for it.
      for (const x of crown) expect(Math.min(...balls.map((b) => distance(b, x)))).toBeLessThanOrEqual(1.4 * spacing + 1);
    }
  });

  test('puts darker days in darker places, darkest away from the light', () => {
    for (const t of trees) {
      const placed = greenOf(days).filter((d) => t.roles.get(d) === 'leaf').map((d) => ({ tone: LEVELS.indexOf(d.level), shade: t.shade.get(d)!, at: t.homes.get(d)! }));
      // Sorted by how dark their places are, the days never get lighter.
      placed.sort((a, b) => b.shade - a.shade);
      for (let i = 1; i < placed.length; i++) expect(placed[i].tone).toBeLessThanOrEqual(placed[i - 1].tone);

      // The light comes from the upper left: the right half is darker than the left.
      const left = placed.filter((p) => p.at[1] < t.axis).map((p) => p.tone);
      const right = placed.filter((p) => p.at[1] > t.axis).map((p) => p.tone);
      expect(mean(right)).toBeGreaterThan(mean(left));

      // Where tiers meet, under a tier's hem and in the shade of the tier above, is darker than the rest.
      const meets = new Set(tiers(t).slice(1).flatMap((tier) => [tier[0].row - 1, tier[0].row, tier[0].row + 1]));
      expect(mean(placed.filter((p) => meets.has(p.at[0])).map((p) => p.tone)))
        .toBeGreaterThan(mean(placed.filter((p) => !meets.has(p.at[0])).map((p) => p.tone)));

      // The tips toward the light are lighter than the crown as a whole.
      const tips = placed.filter(({ at: [r, c] }) => !foliage(t.grid[r][c - 1]) && c < t.axis);
      expect(mean(tips.map((p) => p.tone))).toBeLessThan(mean(placed.map((p) => p.tone)));
    }
  });

  test('draws the same tree from the same seed', () => {
    const again = plant(days, generator(SEEDS[0]));
    expect(again.grid).toEqual(trees[0].grid);
    expect([...again.stacks]).toEqual([...trees[0].stacks]);
    expect(trees[1].grid).not.toEqual(trees[0].grid);
  });
});

describe('a year of only light days', () => {
  test('makes a tree of one tone, its depth too', () => {
    const days = year(200, ['FIRST_QUARTILE']);
    for (const seed of SEEDS) {
      const t = plant(days, generator(seed));
      expect(new Set(ofKind(t, 'leaf').map(({ cell }) => cell.color))).toEqual(new Set([colourOf(greenOf(days)[0])]));
      const blocks = new Set([...t.stacks.entries()]
        .filter(([k]) => t.grid[Math.floor(k / t.columns)][k % t.columns]?.kind !== 'trunk')
        .flatMap(([k, s]) => (t.grid[Math.floor(k / t.columns)][k % t.columns]?.kind === 'ornament' ? s.slice(0, -1) : s)));
      expect(blocks).toEqual(new Set([colourOf(greenOf(days)[0])]));
    }
  });
});

describe('a year of even levels', () => {
  test('gives its depth the dark tones toward the back and right', () => {
    const t = plant(year(365), generator(1));
    const darkness = (colour: string) => ['#a9c48a', '#6b9460', '#426648', '#22382c'].indexOf(colour);
    const front: number[] = [];
    const back: number[] = [];
    for (const [k, blocks] of t.stacks) {
      const cell = t.grid[Math.floor(k / t.columns)][k % t.columns];
      if (cell?.kind !== 'leaf' || blocks.length < 5) continue;
      front.push(darkness(blocks.at(-1)!));
      back.push(darkness(blocks[0]));
    }
    expect(mean(back)).toBeGreaterThan(mean(front));
  });
});

describe('a year with a few green days', () => {
  test('still makes a tree with a trunk, a star and one of its days an ornament', () => {
    const days = year(8);
    const t = plant(days, generator(1));
    expect(ofKind(t, 'leaf').length).toBe(7);
    const [r, c] = t.homes.get([...ballsOf(t, days)][0])!;
    expect(t.grid[r][c]?.kind).toBe('ornament');
    expect(ofKind(t, 'trunk').length).toBeGreaterThan(0);
    expect(ofKind(t, 'star').length).toBeGreaterThan(0);
  });
});

describe('the days a year becomes', () => {
  test('its ornaments are one green day in each ninth of them through the year, picked by the seed', () => {
    const days = year(90);
    const green = greenOf(days);
    const picks = SEEDS.map((seed) => {
      const role = roles(days, generator(seed));
      expect(green.filter((d) => role.get(d) === 'leaf').length).toBe(80);
      const balls = green.map((d, i) => (role.get(d) === 'ornament' ? i : -1)).filter((i) => i >= 0);
      expect(balls.map((i) => Math.floor(i / 9))).toEqual([0, 1, 2, 3, 4, 5, 6, 7, 8, 9]);
      return balls.join();
    });
    expect(roles(days, generator(1))).toEqual(roles(days, generator(1)));
    expect(new Set(picks).size).toBeGreaterThan(1);
  });

  test('its last days without a contribution are the snow, one for each of 365 days less the green ones', () => {
    const days = [...year(100), { count: 0, level: 'NONE' as Level, week: 52, weekday: 1 }];
    const role = roles(days, generator(1));
    const snow = days.filter((d) => role.get(d) === 'snow');
    expect(snow.length).toBe(265);
    expect(role.has(days[1])).toBe(false);
    expect(snow.at(-1)).toBe(days.at(-1));
  });
});

describe('a year without a green day', () => {
  test('is a trunk under a star, with no leaves or ornaments', () => {
    const t = plant(year(0), generator(1));
    expect(ofKind(t, 'leaf', 'ornament')).toEqual([]);
    const trunk = ofKind(t, 'trunk');
    expect(trunk.length).toBeGreaterThan(1);
    expect(trunk.every(({ c, cell }) => c === t.axis && cell.color === TRUNK)).toBe(true);
    expect(t.grid[t.rows - 1][t.axis]?.kind).toBe('trunk');
    const star = ofKind(t, 'star');
    expect(Math.max(...star.map(({ r }) => r))).toBeLessThan(Math.min(...trunk.map(({ r }) => r)));
    expect(t.homes.size).toBe(0);
  });
});
