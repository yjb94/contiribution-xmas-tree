//! What the data module drew, read once from the text `scene()` in `app.ts` writes: the pixel
//! tree's cells by kind, the year's days as GitHub's calendar lays them out, and the snow. One
//! record per line, its first word naming it:
//!
//! ```text
//! sky 1b2036 2a3256           the night behind the tree, at the top of the canvas and at its bottom
//! ground 4a5f5a 435650        the grass on the ground's blocks the tree stands on in the 3D view: the
//!                             shades its tops take in patches, the first the most
//! earth 6b5444                the earth under the grass, on the blocks' sides and the ground's cut edge
//! snow f1efe8                 a snowflake's colour
//! lights ffe2a0               the colours the string of lights round the tree takes in turn, from its top;
//!                             a scene without it has no lights
//! blank 363e5c                a day's square before its contributions show
//! axis 20                     the column the rows and the trunk centre on
//! paint a leaf a9c48a         a key for a kind and colour: leaf, ornament, star, trunk, or empty (a day's only)
//! row ..aab..                 a row of cells from the top, `.` for the sky
//! stack 21 40 aacaa           a cell's (column, row) blocks in the 3D view, back to front: leaves, or trunk
//!                             for a trunk cell. A leaf's or trunk's front block is the cell's own colour;
//!                             an ornament's are leaves behind its ball. A cell without one is one block.
//! day 3 0 a ornament 21 40    week, weekday, paint (leaf or empty), and for a green day what it became, a
//!                             leaf or an ornament, at which cell (column, row)
//! flake 12.5 -0.3 1200 6400 7 centre column, depth from -1 (back) to 1 (front) that it lands at, delay
//!                             and fall in ms, and the empty day (counted from 0) it falls from, if any
//! ```
//!
//! A scene without rows, axis or flakes is the calendar alone, every day empty: the scene lays it
//! down while GitHub answers.

pub type Rgb = [u8; 3];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Leaf,
    Ornament,
    Star,
    Trunk,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub kind: Kind,
    pub rgb: Rgb,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spot {
    pub column: usize,
    pub row: usize,
}

/// The cell a green day became, a leaf or an ornament.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Home {
    pub spot: Spot,
    pub ornament: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Day {
    pub week: usize,
    pub weekday: usize,
    pub rgb: Rgb,
    /// Where it went, for a day with a contribution.
    pub home: Option<Home>,
}

impl Day {
    pub fn green(&self) -> bool {
        self.home.is_some()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flake {
    pub column: f32,
    pub depth: f32,
    /// Seconds after the snow begins before it starts to fall, and how long it falls.
    pub delay: f32,
    pub fall: f32,
    /// The day without a contribution it was, in `Scene::days`.
    pub day: Option<usize>,
}

#[derive(Debug, PartialEq)]
pub struct Scene {
    pub sky: [Rgb; 2],
    /// The grass's shades, at least one.
    pub ground: Vec<Rgb>,
    pub earth: Rgb,
    pub snow: Rgb,
    /// The string of lights' colours in turn; none without a string.
    pub lights: Vec<Rgb>,
    pub blank: Rgb,
    pub axis: usize,
    pub columns: usize,
    pub rows: usize,
    cells: Vec<Option<Cell>>,
    stacks: Vec<Option<Vec<Rgb>>>,
    pub days: Vec<Day>,
    pub flakes: Vec<Flake>,
}

impl Scene {
    pub fn cell(&self, spot: Spot) -> Option<Cell> {
        self.cells[spot.row * self.columns + spot.column]
    }

    pub fn row(&self, row: usize) -> &[Option<Cell>] {
        &self.cells[row * self.columns..(row + 1) * self.columns]
    }

    /// The cell's blocks in the 3D view, back to front; the middle one sits on the grid's plane.
    pub fn blocks(&self, spot: Spot) -> Vec<Rgb> {
        let at = spot.row * self.columns + spot.column;
        match (&self.stacks[at], self.cells[at]) {
            (Some(stack), _) => stack.clone(),
            (None, Some(cell)) => vec![cell.rgb],
            (None, None) => Vec::new(),
        }
    }

    /// Whether it is the calendar alone, before the tree is known.
    pub fn waiting(&self) -> bool {
        self.columns == 0
    }

    /// The calendar's columns.
    pub fn weeks(&self) -> usize {
        self.days.iter().map(|d| d.week + 1).max().unwrap_or(0)
    }

    pub fn parse(text: &str) -> Result<Scene, String> {
        let mut read = Reader::default();
        for (n, line) in text.lines().enumerate() {
            let words: Vec<&str> = line.split_ascii_whitespace().collect();
            read.record(&words)
                .map_err(|e| format!("scene line {}: {e}: {line:?}", n + 1))?;
        }
        let columns = read.grid.first().map_or(0, Vec::len);
        let waiting = read.grid.is_empty() && read.axis.is_none() && read.flakes.is_empty();
        if (columns == 0 && !waiting) || read.grid.iter().any(|r| r.len() != columns) {
            return Err("scene: rows of different lengths, or none".into());
        }
        let rows = read.grid.len();
        let cells: Vec<Option<Cell>> = std::mem::take(&mut read.grid)
            .into_iter()
            .flatten()
            .collect();
        let mut stacks = vec![None; cells.len()];
        for (spot, keys) in &read.stacks {
            let spot = *spot;
            let at = spot.row * columns + spot.column;
            let cell = (spot.column < columns && spot.row < rows)
                .then(|| cells[at])
                .flatten()
                .filter(|c| c.kind != Kind::Star)
                .ok_or_else(|| {
                    format!("scene: a stack at {spot:?} stands on no leaf, ornament or trunk")
                })?;
            let paints = keys
                .iter()
                .map(|&k| read.paint(k))
                .collect::<Result<Vec<_>, String>>()?;
            let blocks = match cell.kind {
                Kind::Trunk => Kind::Trunk,
                _ => Kind::Leaf,
            };
            if paints.len() % 2 == 0
                || paints.iter().any(|&(kind, _)| kind != Some(blocks))
                || (cell.kind != Kind::Ornament && paints.last().map(|p| p.1) != Some(cell.rgb))
                || stacks[at]
                    .replace(paints.iter().map(|p| p.1).collect())
                    .is_some()
            {
                return Err(format!(
                    "scene: the stack at {spot:?} does not fit its {cell:?}"
                ));
            }
        }
        let scene = Scene {
            sky: read.sky.ok_or("scene: no sky")?,
            ground: Some(read.ground)
                .filter(|g| !g.is_empty())
                .ok_or("scene: no ground")?,
            earth: read.earth.ok_or("scene: no earth")?,
            snow: read.snow.ok_or("scene: no snow")?,
            lights: read.lights,
            blank: read.blank.ok_or("scene: no blank")?,
            axis: match read.axis {
                None if waiting => 0,
                axis => axis
                    .filter(|&a| a < columns)
                    .ok_or("scene: no axis in the grid")?,
            },
            columns,
            rows,
            cells,
            stacks,
            days: read.days,
            flakes: read.flakes,
        };
        for day in &scene.days {
            if let Some(Home { spot, ornament }) = day.home {
                let kind = if ornament { Kind::Ornament } else { Kind::Leaf };
                if spot.column >= columns
                    || spot.row >= rows
                    || scene.cell(spot).map(|c| c.kind) != Some(kind)
                {
                    return Err(format!("scene: {day:?} goes to no cell of its kind"));
                }
            }
        }
        let mut taken = vec![false; scene.days.len()];
        for f in &scene.flakes {
            if let Some(d) = f.day {
                if scene.days.get(d).is_none_or(Day::green)
                    || std::mem::replace(&mut taken[d], true)
                {
                    return Err(format!("scene: {f:?} falls from no empty day of its own"));
                }
            }
        }
        if let Some(f) = scene
            .flakes
            .iter()
            .find(|f| !(0.0..=columns as f32).contains(&f.column))
        {
            return Err(format!("scene: {f:?} is outside the grid"));
        }
        Ok(scene)
    }
}

#[derive(Default)]
struct Reader {
    sky: Option<[Rgb; 2]>,
    ground: Vec<Rgb>,
    earth: Option<Rgb>,
    snow: Option<Rgb>,
    lights: Vec<Rgb>,
    blank: Option<Rgb>,
    axis: Option<usize>,
    /// A paint without a kind colours days only.
    paints: Vec<(char, Option<Kind>, Rgb)>,
    grid: Vec<Vec<Option<Cell>>>,
    stacks: Vec<(Spot, Vec<char>)>,
    days: Vec<Day>,
    flakes: Vec<Flake>,
}

impl Reader {
    fn paint(&self, key: char) -> Result<(Option<Kind>, Rgb), String> {
        self.paints
            .iter()
            .find(|p| p.0 == key)
            .map(|&(_, kind, rgb)| (kind, rgb))
            .ok_or_else(|| format!("no paint {key:?}"))
    }

    fn record(&mut self, words: &[&str]) -> Result<(), String> {
        match words {
            [] => {}
            ["sky", top, bottom] => self.sky = Some([rgb(top)?, rgb(bottom)?]),
            ["ground", hexes @ ..] if !hexes.is_empty() => {
                self.ground = hexes.iter().map(|h| rgb(h)).collect::<Result<_, _>>()?;
            }
            ["earth", hex] => self.earth = Some(rgb(hex)?),
            ["snow", hex] => self.snow = Some(rgb(hex)?),
            ["lights", hexes @ ..] if !hexes.is_empty() => {
                self.lights = hexes.iter().map(|h| rgb(h)).collect::<Result<_, _>>()?;
            }
            ["blank", hex] => self.blank = Some(rgb(hex)?),
            ["axis", column] => self.axis = Some(number(column)?),
            ["paint", key, kind, hex] => {
                let key = one(key)?;
                if key == '.' || self.paint(key).is_ok() {
                    return Err(format!("paint {key:?} again"));
                }
                let kind = match *kind {
                    "leaf" => Some(Kind::Leaf),
                    "ornament" => Some(Kind::Ornament),
                    "star" => Some(Kind::Star),
                    "trunk" => Some(Kind::Trunk),
                    "empty" => None,
                    other => return Err(format!("{other:?} is not a kind")),
                };
                self.paints.push((key, kind, rgb(hex)?));
            }
            ["row", cells] => {
                let row = cells
                    .chars()
                    .map(|c| match c {
                        '.' => Ok(None),
                        _ => match self.paint(c)? {
                            (Some(kind), rgb) => Ok(Some(Cell { kind, rgb })),
                            (None, _) => Err(format!("an empty paint {c:?} in a row")),
                        },
                    })
                    .collect::<Result<_, String>>()?;
                self.grid.push(row);
            }
            ["stack", column, row, keys] => self.stacks.push((
                Spot {
                    column: number(column)?,
                    row: number(row)?,
                },
                keys.chars().collect(),
            )),
            ["day", week, weekday, key, home @ ..] => {
                let home = match home {
                    [] => None,
                    [role, column, row] => Some(Home {
                        spot: Spot {
                            column: number(column)?,
                            row: number(row)?,
                        },
                        ornament: match *role {
                            "leaf" => false,
                            "ornament" => true,
                            other => return Err(format!("a day becomes no {other:?}")),
                        },
                    }),
                    _ => return Err("a day's cell is a role, a column and a row".into()),
                };
                let weekday = number(weekday)?;
                if weekday >= 7 {
                    return Err(format!("weekday {weekday}"));
                }
                let (kind, rgb) = self.paint(one(key)?)?;
                if !matches!(kind, None | Some(Kind::Leaf)) {
                    return Err("a day is a leaf or empty".into());
                }
                if kind.is_some() != home.is_some() {
                    return Err("a green day, and only a green day, goes to a cell".into());
                }
                self.days.push(Day {
                    week: number(week)?,
                    weekday,
                    rgb,
                    home,
                });
            }
            ["flake", column, depth, delay, fall, day @ ..] => {
                let flake = Flake {
                    column: number(column)?,
                    depth: number(depth)?,
                    delay: number::<f32>(delay)? / 1000.0,
                    fall: number::<f32>(fall)? / 1000.0,
                    day: match day {
                        [] => None,
                        [d] => Some(number(d)?),
                        _ => return Err("a flake falls from one day".into()),
                    },
                };
                if !(-1.0..=1.0).contains(&flake.depth) || flake.delay < 0.0 || flake.fall <= 0.0 {
                    return Err(format!("flake {flake:?}"));
                }
                self.flakes.push(flake);
            }
            _ => return Err("not a record".into()),
        }
        Ok(())
    }
}

fn one(word: &str) -> Result<char, String> {
    let mut chars = word.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => Ok(c),
        _ => Err(format!("{word:?} is not one character")),
    }
}

pub(crate) fn number<T: std::str::FromStr>(word: &str) -> Result<T, String> {
    word.parse()
        .map_err(|_| format!("{word:?} is not a number"))
}

pub(crate) fn rgb(hex: &str) -> Result<Rgb, String> {
    let v = u32::from_str_radix(hex, 16)
        .ok()
        .filter(|_| hex.len() == 6)
        .ok_or_else(|| format!("{hex:?} is not a colour"))?;
    Ok([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "sky 1b2036 2a3256\nground 4a5f5a 435650\nearth 4a3f3a\nsnow f1efe8\nlights ffe2a0 a83a30\nblank 363e5c\naxis 1\npaint a leaf a9c48a\npaint b trunk 5b3528\npaint c empty 363e5c\npaint d leaf 22382c\npaint o ornament a83a30\nrow .ao\nrow .b.\nstack 1 0 dda\nday 0 6 c\nday 1 0 a leaf 1 0\nday 1 1 d ornament 2 0\nflake 2.5 -0.5 100 5000 0";

    #[test]
    fn reads_every_record() {
        let s = Scene::parse(TEXT).unwrap();
        assert_eq!((s.columns, s.rows, s.axis), (3, 2, 1));
        assert_eq!(
            (s.sky, s.ground.as_slice(), s.earth),
            (
                [[0x1b, 0x20, 0x36], [0x2a, 0x32, 0x56]],
                [[0x4a, 0x5f, 0x5a], [0x43, 0x56, 0x50]].as_slice(),
                [0x4a, 0x3f, 0x3a]
            )
        );
        assert_eq!(s.lights, vec![[0xff, 0xe2, 0xa0], [0xa8, 0x3a, 0x30]]);
        assert!(
            Scene::parse(&TEXT.replace("lights ffe2a0 a83a30\n", ""))
                .unwrap()
                .lights
                .is_empty(),
            "a scene without the record has no lights"
        );
        assert_eq!(
            s.cell(Spot { column: 1, row: 1 }),
            Some(Cell {
                kind: Kind::Trunk,
                rgb: [0x5b, 0x35, 0x28]
            })
        );
        assert_eq!(s.cell(Spot { column: 0, row: 0 }), None);
        assert_eq!(
            s.days[0],
            Day {
                week: 0,
                weekday: 6,
                rgb: [0x36, 0x3e, 0x5c],
                home: None
            }
        );
        assert_eq!(
            s.days[1].home,
            Some(Home {
                spot: Spot { column: 1, row: 0 },
                ornament: false
            })
        );
        assert_eq!(
            s.days[2].home,
            Some(Home {
                spot: Spot { column: 2, row: 0 },
                ornament: true
            })
        );
        assert_eq!(
            s.blocks(Spot { column: 1, row: 0 }),
            vec![[0x22, 0x38, 0x2c], [0x22, 0x38, 0x2c], [0xa9, 0xc4, 0x8a]]
        );
        assert_eq!(
            s.blocks(Spot { column: 1, row: 1 }),
            vec![[0x5b, 0x35, 0x28]]
        );
        assert_eq!(s.weeks(), 2);
        assert_eq!(
            s.flakes,
            vec![Flake {
                column: 2.5,
                depth: -0.5,
                delay: 0.1,
                fall: 5.0,
                day: Some(0)
            }]
        );
    }

    #[test]
    fn refuses_what_it_cannot_draw() {
        for (bad, why) in [
            (
                TEXT.replace("row .b.", "row .b"),
                "rows of different lengths",
            ),
            (TEXT.replace("row .b.", "row .c."), "an empty paint"),
            (
                TEXT.replace("day 1 0 a leaf 1 0", "day 1 0 a leaf 0 0"),
                "goes to no cell",
            ),
            (
                TEXT.replace("day 1 0 a leaf 1 0", "day 1 0 a ornament 1 0"),
                "goes to no cell of its kind",
            ),
            (
                TEXT.replace("ornament 2 0", "leaf 2 0"),
                "goes to no cell of its kind",
            ),
            (
                TEXT.replace("day 1 0 a leaf 1 0", "day 1 0 a"),
                "only a green day",
            ),
            (
                TEXT.replace("day 0 6 c", "day 0 6 c leaf 1 0"),
                "only a green day",
            ),
            (
                TEXT.replace("day 1 0 a leaf 1 0", "day 1 0 a 1 0"),
                "a role, a column and a row",
            ),
            (TEXT.replace("a leaf 1 0", "a bauble 1 0"), "becomes no"),
            (TEXT.replace("day 0 6 c", "day 0 7 c"), "weekday 7"),
            (TEXT.replace("flake 2.5 -0.5", "flake 2.5 -1.5"), "flake"),
            (TEXT.replace("5000 0", "5000 1"), "no empty day"),
            (format!("{TEXT}\nflake 1 0 0 1000 0"), "no empty day"),
            (TEXT.replace("day 0 6 c", "day 0 6 b"), "a leaf or empty"),
            (TEXT.replace("axis 1", "axis 3"), "no axis"),
            (TEXT.replace(" 2a3256", ""), "not a record"),
            (TEXT.replace("ground 4a5f5a 435650\n", ""), "no ground"),
            (
                TEXT.replace("ground 4a5f5a 435650", "ground"),
                "not a record",
            ),
            (TEXT.replace("earth 4a3f3a\n", ""), "no earth"),
            (
                TEXT.replace("stack 1 0 dda", "stack 0 0 dda"),
                "stands on no",
            ),
            (
                TEXT.replace("stack 1 0 dda", "stack 1 0 da"),
                "does not fit",
            ),
            (
                TEXT.replace("stack 1 0 dda", "stack 1 0 dad"),
                "does not fit",
            ),
            (
                TEXT.replace("stack 1 0 dda", "stack 1 0 bba"),
                "does not fit",
            ),
            (format!("{TEXT}\nstack 1 0 a"), "does not fit"),
            (format!("{TEXT}\ncloud 1"), "not a record"),
            (
                TEXT.replace("lights ffe2a0 a83a30", "lights"),
                "not a record",
            ),
            (TEXT.replace("lights ffe2a0", "lights fff"), "not a colour"),
        ] {
            let error = Scene::parse(&bad).unwrap_err();
            assert!(error.contains(why), "{error}");
        }
    }
}
