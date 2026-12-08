// Writes the text the app hands the tree's GPU surface for a few made-up years, through the app's
// own data module with GitHub's reply stood in, so the snow's motion tests (gpu/src/world.rs) run
// on trees shaped as the app shapes them. Run from the repository: bun gpu/fixtures/make.ts
import { answer } from '../../app.ts';
import { YEAR } from '../../tree.ts';

const NOW = Date.UTC(2026, 11, 8);
// Name, the share of days with contributions, and the seed the screen would pass.
const YEARS: [string, number, number][] = [
  ['full', 0.98, 11],
  ['half', 0.38, 22],
  ['sparse', 0.08, 33],
];

const LEVELS = ['NONE', 'FIRST_QUARTILE', 'SECOND_QUARTILE', 'THIRD_QUARTILE', 'FOURTH_QUARTILE'];

function reply(green: number, seed: number) {
  let s = seed;
  const next = () => ((s = (s * 1103515245 + 12345) % 2147483648) / 2147483648);
  const weeks = Array.from({ length: 53 }, (_, w) => ({
    contributionDays: Array.from({ length: w === 0 ? 1 : 7 }, () => {
      const count = next() < green ? 1 + Math.floor(next() * 20) : 0;
      return { contributionCount: count, contributionLevel: LEVELS[count && Math.min(4, 1 + Math.floor(count / 5))] };
    }),
  }));
  return { data: { user: { contributionsCollection: { contributionCalendar: { weeks } } } } };
}

for (const [name, green, seed] of YEARS) {
  globalThis.fetch = (async () => new Response(JSON.stringify(reply(green, seed)))) as typeof fetch;
  const tree = await answer('loadTree', [name, seed, NOW], undefined as never, undefined as never, null);
  await Bun.write(new URL(`${name}.scene`, import.meta.url), `${tree.scene}\n`);
  console.log(`${name}: ${YEAR - tree.flakes.length} green days, ${tree.flakes.length} flakes`);
}
