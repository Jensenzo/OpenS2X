//! The AI's resource map (AI-CON-1.1): one record per 4 x 4 square with, per
//! good, kind (1 underground, 2 surface) and landmass (the stored continent
//! index of the fields holding it, AI-CON-3.5, 1.1b), the amount. Every field
//! counts, explored or not (AI-CON-1.1c). max(1, N / 600) squares are
//! refreshed per tick, after the think, in block order (AI-CON T116); and the
//! cell-coordinate map (16 x 16 fields) keeps per coordinate the sums of its
//! squares as they were at its own refresh, one coordinate when n x c is a
//! multiple of 16 (AI-CON-1.1c).

use s2_sim::grid::Point;
use s2_sim::{Deposit, World};

use crate::config::AiConfig;

/// Square size in fields (AI-CON-1.1).
pub const SQUARE: u32 = 4;
/// AI-CON-1.1c: squares refreshed per tick: max(1, trunc(N / this)), N the
/// squares of the map (3 on 43 x 43 squares, 1 on 20 x 20).
const SQUARES_PER_REFRESH: u32 = 600;
/// AI-CON-1.1c: one cell coordinate is refreshed when n x c is a multiple of
/// this (n the squares per tick, c the AI counter).
const COORDINATE_PERIOD: u64 = 16;
/// A block is the 4 x 4 squares of one cell coordinate (AI-CON-1.1c).
const BLOCK: u32 = crate::cells::CELL / SQUARE;

/// A square by its coordinates (field coordinates / 4).
pub type Square = (u32, u32);

pub fn square_of(at: Point) -> Square {
    (at.0 / SQUARE, at.1 / SQUARE)
}

/// The squares of a cell in row order.
pub fn squares_of(cell: crate::cells::CellPos) -> impl Iterator<Item = Square> {
    let (x0, y0) = crate::cells::origin(cell);
    let per_side = crate::cells::CELL / SQUARE;
    (0..per_side)
        .flat_map(move |sy| (0..per_side).map(move |sx| (x0 / SQUARE + sx, y0 / SQUARE + sy)))
}

/// The top-left field of a square.
pub fn square_origin(square: Square) -> Point {
    (square.0 * SQUARE, square.1 * SQUARE)
}

/// Kind of a resource: underground ore, stone; or on the surface (trees,
/// rocks, fish).
pub const UNDERGROUND: u8 = 1;
pub const SURFACE: u8 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    pub good: u32,
    pub kind: u8,
    /// The stored continent index of the fields it counts (AI-CON-3.5).
    pub landmass: i32,
    pub amount: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceMap {
    pub cols: u32,
    pub rows: u32,
    squares: Vec<Vec<Entry>>,
    /// The square refreshed next, as its index in block order (blocks x
    /// fastest, the squares of a block x fastest), off-map squares of the edge
    /// blocks included (AI-CON-1.1c).
    cursor: u32,
    /// The cell-coordinate map, per coordinate (x fastest) the entries of its
    /// squares summed when it was refreshed (AI-CON-1.1c).
    coordinates: Vec<Vec<Entry>>,
    coordinate_cursor: u32,
}

impl ResourceMap {
    pub fn new(width: u32, height: u32) -> Self {
        let (cols, rows) = (width.div_ceil(SQUARE), height.div_ceil(SQUARE));
        let (ccols, crows) = (
            width.div_ceil(crate::cells::CELL),
            height.div_ceil(crate::cells::CELL),
        );
        Self {
            cols,
            rows,
            squares: vec![Vec::new(); (cols * rows) as usize],
            cursor: 0,
            coordinates: vec![Vec::new(); (ccols * crows) as usize],
            coordinate_cursor: 0,
        }
    }

    pub fn clear(&mut self) {
        for s in &mut self.squares {
            s.clear();
        }
        self.cursor = 0;
        for c in &mut self.coordinates {
            c.clear();
        }
        self.coordinate_cursor = 0;
    }

    /// Its squares are `cols x rows` and its cursors are on an entry (or 0
    /// on an empty map): what a save's map must be to be refreshed.
    pub fn is_whole(&self) -> bool {
        let total = u64::from(self.cols) * u64::from(self.rows);
        let on = |cursor: u32, len: u64| u64::from(cursor) < len || (len == 0 && cursor == 0);
        self.squares.len() as u64 == total
            && on(self.cursor, u64::from(self.block_order_len()))
            && on(self.coordinate_cursor, self.coordinates.len() as u64)
    }

    /// The cell coordinates per row of the map.
    fn coordinate_cols(&self) -> u32 {
        (self.cols * SQUARE).div_ceil(crate::cells::CELL)
    }

    /// AI-CON-1.1c: the entries of the cell coordinate `cell` as its last
    /// refresh summed them (per good, kind and stored landmass).
    pub fn coordinate(&self, cell: crate::cells::CellPos) -> &[Entry] {
        let ccols = self.coordinate_cols();
        let index = (cell.1 * ccols + cell.0) as usize;
        if cell.0 >= ccols {
            return &[];
        }
        self.coordinates.get(index).map_or(&[], Vec::as_slice)
    }

    /// The coordinate `index` (x fastest) summed from its squares as they are
    /// now (AI-CON-1.1c).
    fn refresh_coordinate(&mut self, index: u32) {
        let ccols = self.coordinate_cols();
        let cell = (index % ccols, index / ccols);
        let mut entries: Vec<Entry> = Vec::new();
        for square in squares_of(cell) {
            for e in self.entries(square) {
                match entries
                    .iter_mut()
                    .find(|x| (x.good, x.kind, x.landmass) == (e.good, e.kind, e.landmass))
                {
                    Some(x) => x.amount += e.amount,
                    None => entries.push(*e),
                }
            }
        }
        entries.sort_by_key(|e| (e.good, e.kind, e.landmass));
        self.coordinates[index as usize] = entries;
    }

    /// After the think of the AI counter `c`, the next n squares and, when n x
    /// c is a multiple of 16, the next cell coordinate from its squares as they
    /// are then (AI-CON-1.1c).
    pub fn refresh_after_think(&mut self, world: &World, config: &AiConfig, c: u64) {
        self.refresh_next(world, config);
        let n = u64::from(self.per_tick());
        if (n * c).is_multiple_of(COORDINATE_PERIOD) && !self.coordinates.is_empty() {
            let index = self.coordinate_cursor;
            self.coordinate_cursor = (index + 1) % self.coordinates.len() as u32;
            self.refresh_coordinate(index);
        }
    }

    pub fn entries(&self, square: Square) -> &[Entry] {
        if square.0 >= self.cols || square.1 >= self.rows {
            return &[];
        }
        &self.squares[(square.1 * self.cols + square.0) as usize]
    }

    /// The amount of `good` of `kind` in the square, on every landmass.
    pub fn amount(&self, square: Square, good: u32, kind: u8) -> u32 {
        self.entries(square)
            .iter()
            .filter(|e| e.good == good && e.kind == kind)
            .map(|e| e.amount)
            .sum()
    }

    /// Set the entries of a square (tests), and its cell coordinate's from
    /// the squares as they are then, as a refresh would.
    #[cfg(test)]
    pub(crate) fn set_entries(&mut self, square: Square, entries: Vec<Entry>) {
        self.squares[(square.1 * self.cols + square.0) as usize] = entries;
        let (cx, cy) = (
            square.0 * SQUARE / crate::cells::CELL,
            square.1 * SQUARE / crate::cells::CELL,
        );
        self.refresh_coordinate(cy * self.coordinate_cols() + cx);
    }

    /// All squares in square order (row by row).
    pub fn all_squares(&self) -> impl Iterator<Item = Square> {
        let cols = self.cols;
        (0..self.cols * self.rows).map(move |i| (i % cols, i / cols))
    }

    /// Squares refreshed per tick, max(1, trunc(N / 600)) (AI-CON-1.1c).
    fn per_tick(&self) -> u32 {
        (self.cols * self.rows / SQUARES_PER_REFRESH).max(1)
    }

    /// AI-CON-1.1c: the square at `index` of the block order, none when it lies
    /// off the map (in an edge block).
    fn block_square(&self, index: u32) -> Option<Square> {
        let block_cols = self.cols.div_ceil(BLOCK);
        let (block, within) = (index / (BLOCK * BLOCK), index % (BLOCK * BLOCK));
        let square = (
            (block % block_cols) * BLOCK + within % BLOCK,
            (block / block_cols) * BLOCK + within / BLOCK,
        );
        (square.0 < self.cols && square.1 < self.rows).then_some(square)
    }

    /// The length of the block order, off-map squares included (AI-CON-1.1c).
    fn block_order_len(&self) -> u32 {
        self.cols.div_ceil(BLOCK) * self.rows.div_ceil(BLOCK) * BLOCK * BLOCK
    }

    /// AI-2.3 resource system, AI-CON-1.1c: refresh the next n squares in block
    /// order, cycling; an off-map square is skipped and costs no count.
    pub fn refresh_next(&mut self, world: &World, config: &AiConfig) {
        let len = self.block_order_len();
        if self.cols * self.rows == 0 {
            return;
        }
        for _ in 0..self.per_tick() {
            let square = loop {
                let index = self.cursor;
                self.cursor = (self.cursor + 1) % len;
                if let Some(square) = self.block_square(index) {
                    break square;
                }
            };
            self.refresh(square, world, config);
        }
    }

    pub fn refresh_all(&mut self, world: &World, config: &AiConfig) {
        for index in 0..self.cols * self.rows {
            self.refresh((index % self.cols, index / self.cols), world, config);
        }
        for index in 0..self.coordinates.len() as u32 {
            self.refresh_coordinate(index);
        }
    }

    /// AI-CON-1.1c: per field of the square, explored or not, a deposit
    /// gives a surface entry of its good; a field without one its
    /// underground resource (water excepted).
    fn refresh(&mut self, square: Square, world: &World, config: &AiConfig) {
        let terrain = world.terrain();
        let (x0, y0) = square_origin(square);
        let mut entries: Vec<Entry> = Vec::new();
        let mut add = |good: u32, kind: u8, landmass: i32, amount: u32| match entries
            .iter_mut()
            .find(|e| e.good == good && e.kind == kind && e.landmass == landmass)
        {
            Some(e) => e.amount += amount,
            None => entries.push(Entry {
                good,
                kind,
                landmass,
                amount,
            }),
        };
        for y in y0..(y0 + SQUARE).min(terrain.height) {
            for x in x0..(x0 + SQUARE).min(terrain.width) {
                let f = (x, y);
                let landmass = world.continent_of(f).unwrap_or(-1);
                if let Some(d) = world.deposit(f) {
                    if let Some((good, amount)) = deposit_entry(world, d) {
                        add(good, SURFACE, landmass, amount);
                    }
                } else if let Some(r) = world.resource_at(f) {
                    if r.amount > 0 && r.good != config.names.water {
                        // AI-CON-1.4: fish lies in the resource map as an
                        // underground good.
                        add(r.good, UNDERGROUND, landmass, u32::from(r.amount));
                    }
                }
            }
        }
        entries.sort_by_key(|e| (e.good, e.kind, e.landmass));
        self.squares[(square.1 * self.cols + square.0) as usize] = entries;
    }
}

/// The surface entry a deposit gives, whatever its state (a sapling being
/// planted, a tree growing or being felled, a pile being quarried): its good
/// and 1 + its next-deposit links (AI-CON-1.1c).
fn deposit_entry(world: &World, deposit: &Deposit) -> Option<(u32, u32)> {
    let kind = world.deposit_kind(deposit.kind)?;
    Some((kind.good?, 1 + next_links(world, kind.next)))
}

/// The next-deposit links (`dp_nextDeposit`) from a deposit type followed to
/// the end: a stone pile of six has five, a tree none (AI-CON-1.1c).
fn next_links(world: &World, mut next: Option<u32>) -> u32 {
    let mut links = 0;
    while let Some(id) = next {
        links += 1;
        // A chain that came back to itself (no rules do that) ends here.
        if links > 64 {
            break;
        }
        next = world.deposit_kind(id).and_then(|k| k.next);
    }
    links
}

// The snapshot (docs/snapshot.md) of the types whose fields are private
// to this module.
s2_sim::snap_struct!(ResourceMap {
    cols,
    rows,
    squares,
    cursor,
    coordinates,
    coordinate_cursor
});

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::*;

    // A save's resource map is refreshed only when its squares are its
    // columns times its rows and both cursors are on an entry: a damaged one
    // would index past its squares.
    // spec: none (our own save format, docs/snapshot.md "The checks")
    #[test]
    fn a_damaged_resource_map_is_not_whole() {
        let map = ResourceMap::new(172, 172);
        assert!(map.is_whole());
        assert!(ResourceMap::new(0, 0).is_whole());
        let damages: [fn(&mut ResourceMap); 5] = [
            |m| m.cols += 1,
            |m| m.rows = u32::MAX,
            |m| m.cursor = u32::MAX,
            |m| m.coordinate_cursor = m.coordinates.len() as u32,
            |m| {
                m.squares.pop();
            },
        ];
        for (i, damage) in damages.iter().enumerate() {
            let mut m = map.clone();
            damage(&mut m);
            assert!(!m.is_whole(), "damage {i}");
        }
    }

    // AI-CON-1.1c (AI-CON T52): three squares are refreshed after each
    // think; one cell coordinate every 16 counts, by its own cursor (x
    // fastest), summed from its squares as they are then.
    // spec: AI-CON-1.1c (AI-CON T52)
    #[test]
    fn three_squares_a_tick_and_a_coordinate_every_16_counts() {
        let world = world(&[0]);
        let config = config();
        // 43 x 43 squares: 3 a tick (AI-CON T116).
        let mut map = ResourceMap::new(172, 172);
        for c in 1..16 {
            map.refresh_after_think(&world, &config, c);
        }
        assert_eq!((map.cursor, map.coordinate_cursor), (45, 0));
        map.refresh_after_think(&world, &config, 16);
        assert_eq!((map.cursor, map.coordinate_cursor), (48, 1));
        let mut sum: Vec<Entry> = Vec::new();
        for square in squares_of((0, 0)) {
            for e in map.entries(square) {
                match sum
                    .iter_mut()
                    .find(|x| (x.good, x.kind, x.landmass) == (e.good, e.kind, e.landmass))
                {
                    Some(x) => x.amount += e.amount,
                    None => sum.push(*e),
                }
            }
        }
        sum.sort_by_key(|e| (e.good, e.kind, e.landmass));
        assert_eq!(map.coordinate((0, 0)), sum.as_slice());
        // Until its next turn a coordinate keeps what it held.
        assert!(map.coordinate((1, 0)).is_empty());
        for c in 17..32 {
            map.refresh_after_think(&world, &config, c);
        }
        assert_eq!(map.coordinate_cursor, 1);
    }

    /// The square refreshed next.
    fn next_square(map: &ResourceMap) -> Option<Square> {
        map.block_square(map.cursor)
    }

    // AI-CON-1.1c 'refresh rate, order and deposit states' (AI-CON T116): (a)
    // 20 x 20 squares: 1 a tick (trunc(400 / 600) = 0, at least 1), in block
    // order: after 102, 202 and 301 squares the cursor is on (6, 5), (10, 10),
    // (13, 15) (the war's dumps at 4 502, 5 002, 5 501), and a coordinate every
    // 16 counts; (b) 43 x 43 squares: 3 a tick, the off-map squares of the edge
    // blocks skipped, (20, 16) to (19, 10) in 500 ticks (the dense recording's
    // dumps 9 500, 10 000); (c) every deposit counts whatever its state.
    // spec: AI-CON-1.1c (AI-CON T116)
    #[test]
    fn refresh_rate_block_order_and_every_deposit() {
        let world = world(&[0]);
        let config = config();
        let mut map = ResourceMap::new(80, 80);
        assert_eq!(map.per_tick(), 1);
        for (done, square) in [(102, (6, 5)), (202, (10, 10)), (301, (13, 15))] {
            while map.cursor < done {
                map.refresh_next(&world, &config);
            }
            assert_eq!(next_square(&map), Some(square), "after {done}");
        }
        let mut map = ResourceMap::new(80, 80);
        for c in 1..16 {
            map.refresh_after_think(&world, &config, c);
        }
        assert_eq!(map.coordinate_cursor, 0);
        map.refresh_after_think(&world, &config, 16);
        assert_eq!(map.coordinate_cursor, 1, "n x c = 16");
        // (b)
        let mut map = ResourceMap::new(172, 172);
        assert_eq!(map.per_tick(), 3);
        assert_eq!(map.block_order_len(), 11 * 11 * 16);
        assert_eq!(map.block_square(10 * 16 + 3), None, "x = 43 is off the map");
        map.cursor = (0..map.block_order_len())
            .find(|&i| map.block_square(i) == Some((20, 16)))
            .unwrap();
        for _ in 0..500 {
            map.refresh_next(&world, &config);
        }
        assert_eq!(next_square(&map), Some((19, 10)), "1 500 squares on");
        // (c)
        let world = crate::fixture::world_with(
            &[0],
            &crate::fixture::Extras {
                trees: vec![(30, 30)],
                rocks: vec![],
                fish: vec![],
            },
        );
        let (field, d) = world.deposits().next().expect("a deposit");
        let mut d = *d;
        let entry = deposit_entry(&world, &d);
        assert!(entry.is_some(), "a deposit of a good at {field:?}");
        for state in [
            s2_sim::DepositState::Sapling,
            s2_sim::DepositState::Removing {
                since: 0,
                gone_at: 20,
            },
        ] {
            d.state = state;
            assert_eq!(deposit_entry(&world, &d), entry, "{state:?}");
        }
    }
}
