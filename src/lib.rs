#![no_std]

pub mod button;

pub const WIDTH: usize = 240;
pub const HEIGHT: usize = 135;
const CELL: usize = 6;
pub const W: usize = WIDTH / CELL;
pub const H: usize = HEIGHT / CELL;
const TOP: usize = (HEIGHT - H * CELL) / 2;
const BOTTOM: usize = HEIGHT - H * CELL - TOP;
const N: usize = W * H;
const HISTORY: usize = 24;
const SPEEDS: [u32; 5] = [1, 5, 10, 20, 30];
pub const PATTERNS: &[&str] = &[
    "Random",
    "Glider",
    "Acorn",
    "R-pentomino",
    "Diehard",
    "Pulsar",
];
const SEEDS: &[&[&str]] = &[
    &[],
    &[".#.", "..#", "###"],
    &[".#.....", "...#...", "##..###"],
    &[".##", "##.", ".#."],
    &["......#.", "##......", ".#...###"],
    &[
        "..###...###..",
        ".............",
        "#....#.#....#",
        "#....#.#....#",
        "#....#.#....#",
        "..###...###..",
        ".............",
        "..###...###..",
        "#....#.#....#",
        "#....#.#....#",
        "#....#.#....#",
        ".............",
        "..###...###..",
    ],
];

pub const PALETTES: &[&str] = &[
    "Lagoon", "Embers", "Phosphor", "Classic", "Orchid", "Glacier",
];
// Newborn, young, mature, old and afterglow, in RGB.
const COLORS: [[u32; 5]; 6] = [
    [0xeaffff, 0x49ffde, 0x15baff, 0x906aff, 0x165faa],
    [0xfff9cf, 0xffc642, 0xff611a, 0xd92339, 0x992118],
    [0xeeffcc, 0x94ff70, 0x38ee62, 0x00ad55, 0x19713b],
    [0xffffff, 0xffffff, 0xffffff, 0xffffff, 0],
    [0xfff6ff, 0xff96da, 0xcb6eff, 0x836eff, 0x7c2e85],
    [0xffffff, 0xbefcff, 0x6fceff, 0x397aff, 0x296395],
];

// Positive values are live ages. Negative values are purely visual trails.
type Grid = [i8; N];
pub struct Life {
    cells: Grid,
    history: [Grid; HISTORY],
    saved: usize,
    cursor: usize,
    repeating: u32,
    rng: u32,
    speed: usize,
    pattern: usize,
    palette: usize,
    pub generation: u64,
    pub paused: bool,
    pub auto: bool,
}

impl Life {
    pub const fn new(seed: u32) -> Self {
        Self {
            cells: [0; N],
            history: [[0; N]; HISTORY],
            saved: 0,
            cursor: 0,
            repeating: 0,
            rng: seed | 1,
            speed: 3,
            pattern: 0,
            palette: 0,
            generation: 0,
            paused: false,
            auto: true,
        }
    }
    pub fn randomize(&mut self) {
        self.pattern = 0;
        self.reset();
        for cell in &mut self.cells {
            self.rng ^= self.rng << 13;
            self.rng ^= self.rng >> 17;
            self.rng ^= self.rng << 5;
            *cell = i8::from(self.rng % 100 < 31);
        }
    }
    fn reset(&mut self) {
        self.generation = 0;
        self.saved = 0;
        self.repeating = 0;
        self.cells.fill(0);
    }
    pub fn next_pattern(&mut self) {
        self.pattern = (self.pattern + 1) % SEEDS.len();
        if self.pattern == 0 {
            return self.randomize();
        }
        self.reset();
        let rows = SEEDS[self.pattern];
        for (y, row) in rows.iter().enumerate() {
            for (x, c) in row.bytes().enumerate() {
                self.cells[((H - rows.len()) / 2 + y) * W + (W - row.len()) / 2 + x] =
                    i8::from(c == b'#');
            }
        }
    }
    pub fn next_palette(&mut self) {
        self.palette = (self.palette + 1) % COLORS.len()
    }
    pub fn next_speed(&mut self) {
        self.speed = (self.speed + 1) % SPEEDS.len()
    }
    pub fn fps(&self) -> u32 {
        SPEEDS[self.speed]
    }
    pub fn palette(&self) -> &'static str {
        PALETTES[self.palette]
    }
    pub fn pattern(&self) -> &'static str {
        PATTERNS[self.pattern]
    }
    pub fn population(&self) -> usize {
        self.cells.iter().filter(|&&c| c > 0).count()
    }
    pub fn rewind(&mut self) {
        self.paused = true;
        if self.saved == 0 {
            return;
        }
        self.cursor = (self.cursor + HISTORY - 1) % HISTORY;
        self.cells = self.history[self.cursor];
        self.saved -= 1;
        self.generation -= 1;
        self.repeating = 0;
    }
    pub fn tick(&mut self) {
        if self.paused {
            return;
        }
        if self.auto && self.repeating >= self.fps() * 5 {
            self.randomize()
        } else {
            self.step()
        }
    }
    pub fn step(&mut self) {
        self.history[self.cursor] = self.cells;
        let old = &self.history[self.cursor];
        for y in 0..H {
            let above = (y + H - 1) % H * W;
            let below = (y + 1) % H * W;
            let row = y * W;
            for x in 0..W {
                let left = (x + W - 1) % W;
                let right = (x + 1) % W;
                let count = [
                    above + left,
                    above + x,
                    above + right,
                    row + left,
                    row + right,
                    below + left,
                    below + x,
                    below + right,
                ]
                .iter()
                .filter(|&&i| old[i] > 0)
                .count();
                let c = old[row + x];
                self.cells[row + x] = match (c > 0, count) {
                    (true, 2 | 3) => c.saturating_add(1),
                    (false, 3) => 1,
                    (true, _) => -6,
                    _ => (c + 1).min(0),
                };
            }
        }
        self.cursor = (self.cursor + 1) % HISTORY;
        self.saved = (self.saved + 1).min(HISTORY);
        self.generation += 1;
        // Ignore color changes when checking for short cycles.
        let repeats = (1..=self.saved.min(8)).any(|period| {
            let past = &self.history[(self.cursor + HISTORY - period) % HISTORY];
            self.cells
                .iter()
                .zip(past)
                .all(|(&a, &b)| (a > 0) == (b > 0))
        });
        self.repeating = if repeats {
            self.repeating.saturating_add(1)
        } else {
            0
        };
    }
    /// Emit a screen-width RGB row and its vertical repeat count.
    pub fn render(&self, mut emit: impl FnMut(&[u32; WIDTH], usize)) {
        let mut row = [0; WIDTH];
        emit(&row, TOP);
        let mut colors = self.colors();
        for _ in 0..H {
            for cell in row.as_chunks_mut::<CELL>().0 {
                cell.fill(colors.next().unwrap());
            }
            emit(&row, CELL);
        }
        row.fill(0);
        emit(&row, BOTTOM);
    }

    pub fn colors(&self) -> impl Iterator<Item = u32> + '_ {
        let p = COLORS[self.palette];
        self.cells.iter().map(move |&c| match c {
            0 => 0,
            1 => p[0],
            2..=4 => p[1],
            5..=12 => p[2],
            13.. => p[3],
            _ => {
                let k = (-c) as u32;
                let channel = |shift: u32| (((p[4] >> shift) & 255) * k / 6) << shift;
                channel(16) | channel(8) | channel(0)
            }
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn full_frame_has_six_pixel_squares_and_black_margins() {
        let mut life = Life::new(1);
        life.cells[0] = 1;
        life.cells[N - 1] = 1;
        let mut y = 0;
        life.render(|row, copies| {
            for _ in 0..copies {
                for (x, &color) in row.iter().enumerate() {
                    let lit =
                        (x < 6 && (1..7).contains(&y)) || (x >= 234 && (127..133).contains(&y));
                    assert_eq!(color != 0, lit, "pixel ({x}, {y})");
                }
                y += 1;
            }
        });
        assert_eq!(y, 135);
    }

    use super::*;
    #[test]
    fn block_survives_age_saturation() {
        let mut life = Life::new(1);
        for i in [0, 1, W, W + 1] {
            life.cells[i] = 1;
        }
        for _ in 0..150 {
            life.step();
        }
        assert_eq!(life.population(), 4);
        assert_eq!(life.cells[0], 127);
    }
    #[test]
    fn corner_blinker_wraps_on_both_axes() {
        let mut life = Life::new(1);
        for i in [W - 1, 0, 1] {
            life.cells[i] = 1;
        }
        life.step();
        assert_eq!(life.population(), 3);
        for i in [N - W, 0, W] {
            assert!(life.cells[i] > 0);
        }
        life.step();
        assert_eq!(life.population(), 3);
        for i in [W - 1, 0, 1] {
            assert!(life.cells[i] > 0);
        }
    }
    #[test]
    fn glider_moves_diagonally() {
        let mut life = Life::new(1);
        life.next_pattern();
        let before = life.cells;
        for _ in 0..4 {
            life.step();
        }
        assert_eq!(life.population(), 5);
        for (i, c) in before.iter().enumerate() {
            if *c > 0 {
                assert!(life.cells[i + W + 1] > 0);
            }
        }
    }
    #[test]
    fn trails_fade_without_giving_birth() {
        let mut life = Life::new(1);
        life.cells[0] = 1;
        life.step();
        assert_eq!(life.population(), 0);
        assert_ne!(life.colors().next(), Some(0));
        for _ in 0..6 {
            life.step();
        }
        assert!(life.colors().all(|c| c == 0));
    }
    #[test]
    fn rewind_wraps_and_restores_colors() {
        let mut life = Life::new(1);
        life.randomize();
        for _ in 0..7 {
            life.step();
        }
        let past = life.cells;
        for _ in 0..HISTORY {
            life.step();
        }
        let future = life.cells;
        for _ in 0..=HISTORY {
            life.rewind();
        }
        life.tick();
        assert_eq!(life.generation, 7);
        assert_eq!(life.cells, past);
        for _ in 0..HISTORY {
            life.step();
        }
        assert_eq!(life.cells, future);
    }
    #[test]
    fn short_cycle_reseeds_only_when_enabled() {
        let mut life = Life::new(1);
        life.next_speed();
        life.next_speed();
        assert_eq!(life.fps(), 1);
        for i in [1, 2, 3] {
            life.cells[i] = 1;
        }
        life.auto = false;
        for _ in 0..10 {
            life.tick();
        }
        assert_eq!(life.population(), 3);
        life.auto = true;
        life.tick();
        assert_eq!(life.generation, 0);
        assert!(life.population() > 3);
        life.rewind();
        assert_eq!(life.generation, 0);
    }
}
