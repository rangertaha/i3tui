//! A QR code encoder: bytes in byte mode, any of the four levels, the
//! smallest version that holds them, and the mask with the least
//! penalty, as ISO/IEC 18004 sets out. It follows Project Nayuki's
//! reference (<https://www.nayuki.io/page/qr-code-generator-library>).

use super::Level;

/// Error correction codewords in each block, by level then version.
const ECC_PER_BLOCK: [[u8; 41]; 4] = [
    [
        0, 7, 10, 15, 20, 26, 18, 20, 24, 30, 18, 20, 24, 26, 30, 22, 24, 28, 30, 28, 28, 28, 28,
        30, 30, 26, 28, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30,
    ],
    [
        0, 10, 16, 26, 18, 24, 16, 18, 22, 22, 26, 30, 22, 22, 24, 24, 28, 28, 26, 26, 26, 26, 28,
        28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28,
    ],
    [
        0, 13, 22, 18, 26, 18, 24, 18, 22, 20, 24, 28, 26, 24, 20, 30, 24, 28, 28, 26, 30, 28, 30,
        30, 30, 30, 28, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30,
    ],
    [
        0, 17, 28, 22, 16, 22, 28, 26, 26, 24, 28, 24, 28, 22, 24, 24, 30, 28, 28, 26, 28, 30, 24,
        30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30,
    ],
];

/// Error correction blocks, by level then version.
const BLOCKS: [[u8; 41]; 4] = [
    [
        0, 1, 1, 1, 1, 1, 2, 2, 2, 2, 4, 4, 4, 4, 4, 6, 6, 6, 6, 7, 8, 8, 9, 9, 10, 12, 12, 12, 13,
        14, 15, 16, 17, 18, 19, 19, 20, 21, 22, 24, 25,
    ],
    [
        0, 1, 1, 1, 2, 2, 4, 4, 4, 5, 5, 5, 8, 9, 9, 10, 10, 11, 13, 14, 16, 17, 17, 18, 20, 21,
        23, 25, 26, 28, 29, 31, 33, 35, 37, 38, 40, 43, 45, 47, 49,
    ],
    [
        0, 1, 1, 2, 2, 4, 4, 6, 6, 8, 8, 8, 10, 12, 16, 12, 17, 16, 18, 21, 20, 23, 23, 25, 27, 29,
        34, 34, 35, 38, 40, 43, 45, 48, 51, 53, 56, 59, 62, 65, 68,
    ],
    [
        0, 1, 1, 2, 4, 4, 4, 5, 6, 8, 8, 11, 11, 16, 16, 18, 16, 19, 21, 25, 25, 25, 34, 30, 32,
        35, 37, 40, 42, 45, 48, 51, 54, 57, 60, 63, 66, 70, 74, 77, 81,
    ],
];

impl Level {
    /// Its row in the tables.
    fn row(self) -> usize {
        match self {
            Self::L => 0,
            Self::M => 1,
            Self::Q => 2,
            Self::H => 3,
        }
    }

    /// Its two bits in the format information.
    fn format_bits(self) -> u32 {
        match self {
            Self::L => 1,
            Self::M => 0,
            Self::Q => 3,
            Self::H => 2,
        }
    }
}

/// A finished code: its modules, dark ones `true`, row by row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Code {
    pub(crate) version: u8,
    pub(crate) size: usize,
    modules: Vec<bool>,
}

impl Code {
    /// Whether the module at column `x`, row `y` is dark.
    pub(crate) fn dark(&self, x: usize, y: usize) -> bool {
        x < self.size && y < self.size && self.modules[y * self.size + x]
    }
}

/// The bytes a code of `version` at `level` holds in byte mode.
pub(crate) fn capacity(version: u8, level: Level) -> usize {
    let bits = data_codewords(version, level) * 8;
    bits.saturating_sub(4 + count_bits(version)) / 8
}

/// The smallest code from `min` to `max` that holds `data` at `level`,
/// or none when it's too long for `max`.
pub(crate) fn encode(data: &[u8], level: Level, min: u8, max: u8) -> Option<Code> {
    let (min, max) = (min.clamp(1, 40), max.clamp(1, 40));
    let version = (min..=max).find(|v| capacity(*v, level) >= data.len())?;
    let codewords = with_ecc(&data_bytes(data, version, level), version, level);
    let mut grid = Grid::new(version);
    grid.function_patterns(level);
    grid.place(&codewords);
    let mask = (0..8)
        .min_by_key(|mask| {
            let mut tried = grid.clone();
            tried.apply_mask(*mask);
            tried.format_bits(level, *mask);
            tried.penalty()
        })
        .unwrap_or(0);
    grid.apply_mask(mask);
    grid.format_bits(level, mask);
    Some(Code {
        version,
        size: grid.size,
        modules: grid.dark,
    })
}

/// Bits a byte-mode count takes at `version`.
fn count_bits(version: u8) -> usize {
    if version <= 9 { 8 } else { 16 }
}

/// Modules that hold data and its correction, past the patterns.
fn raw_modules(version: u8) -> usize {
    let v = usize::from(version);
    let mut n = (16 * v + 128) * v + 64;
    if v >= 2 {
        let align = v / 7 + 2;
        n -= (25 * align - 10) * align - 55;
        if v >= 7 {
            n -= 36;
        }
    }
    n
}

fn data_codewords(version: u8, level: Level) -> usize {
    let v = usize::from(version);
    let row = level.row();
    raw_modules(version) / 8 - usize::from(ECC_PER_BLOCK[row][v]) * usize::from(BLOCKS[row][v])
}

/// `data` as byte-mode codewords, ended and padded to fill `version`.
fn data_bytes(data: &[u8], version: u8, level: Level) -> Vec<u8> {
    let mut bits: Vec<bool> = Vec::new();
    let mut push = |value: usize, n: usize| {
        for i in (0..n).rev() {
            bits.push((value >> i) & 1 == 1);
        }
    };
    push(0b0100, 4);
    push(data.len(), count_bits(version));
    for byte in data {
        push(usize::from(*byte), 8);
    }
    let room = data_codewords(version, level) * 8;
    let end = (room - bits.len()).min(4);
    bits.extend(std::iter::repeat_n(false, end));
    while !bits.len().is_multiple_of(8) {
        bits.push(false);
    }
    let mut bytes: Vec<u8> = bits
        .chunks(8)
        .map(|c| c.iter().fold(0u8, |b, bit| (b << 1) | u8::from(*bit)))
        .collect();
    for pad in [0xEC, 0x11].into_iter().cycle() {
        if bytes.len() * 8 >= room {
            break;
        }
        bytes.push(pad);
    }
    bytes
}

/// GF(256) multiply, modulo x^8 + x^4 + x^3 + x^2 + 1.
fn gf_mul(x: u8, y: u8) -> u8 {
    let mut z: u16 = 0;
    for i in (0..8).rev() {
        z = (z << 1) ^ ((z >> 7) * 0x11D);
        z ^= u16::from((y >> i) & 1) * u16::from(x);
    }
    u8::try_from(z & 0xFF).unwrap_or(0)
}

/// The Reed-Solomon generator of `degree`, leading term left out.
fn divisor(degree: usize) -> Vec<u8> {
    let mut out = vec![0u8; degree];
    out[degree - 1] = 1;
    let mut root = 1u8;
    for _ in 0..degree {
        for j in 0..degree {
            out[j] = gf_mul(out[j], root);
            if j + 1 < degree {
                out[j] ^= out[j + 1];
            }
        }
        root = gf_mul(root, 0x02);
    }
    out
}

fn remainder(data: &[u8], divisor: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8; divisor.len()];
    for byte in data {
        let factor = byte ^ out[0];
        out.remove(0);
        out.push(0);
        for (r, coef) in out.iter_mut().zip(divisor) {
            *r ^= gf_mul(*coef, factor);
        }
    }
    out
}

/// `data` split into blocks, each with its correction, interleaved.
fn with_ecc(data: &[u8], version: u8, level: Level) -> Vec<u8> {
    let v = usize::from(version);
    let blocks = usize::from(BLOCKS[level.row()][v]);
    let ecc_len = usize::from(ECC_PER_BLOCK[level.row()][v]);
    let raw = raw_modules(version) / 8;
    let short = blocks - raw % blocks;
    let short_len = raw / blocks;
    let div = divisor(ecc_len);
    let mut all: Vec<Vec<u8>> = Vec::with_capacity(blocks);
    let mut at = 0;
    for i in 0..blocks {
        let n = short_len - ecc_len + usize::from(i >= short);
        let part = &data[at..at + n];
        at += n;
        let mut block = part.to_vec();
        if i < short {
            // A place held, so every block lines up when interleaved.
            block.push(0);
        }
        block.extend(remainder(part, &div));
        all.push(block);
    }
    let mut out = Vec::with_capacity(raw);
    for i in 0..all[0].len() {
        for (j, block) in all.iter().enumerate() {
            if i != short_len - ecc_len || j >= short {
                out.push(block[i]);
            }
        }
    }
    out
}

/// The modules being laid out, and which of them are patterns.
#[derive(Clone)]
struct Grid {
    version: u8,
    size: usize,
    dark: Vec<bool>,
    fixed: Vec<bool>,
}

impl Grid {
    fn new(version: u8) -> Self {
        let size = usize::from(version) * 4 + 17;
        Self {
            version,
            size,
            dark: vec![false; size * size],
            fixed: vec![false; size * size],
        }
    }

    fn get(&self, x: usize, y: usize) -> bool {
        self.dark[y * self.size + x]
    }

    fn set_fixed(&mut self, x: usize, y: usize, dark: bool) {
        let at = y * self.size + x;
        self.dark[at] = dark;
        self.fixed[at] = true;
    }

    fn function_patterns(&mut self, level: Level) {
        let size = self.size;
        for i in 0..size {
            self.set_fixed(6, i, i % 2 == 0);
            self.set_fixed(i, 6, i % 2 == 0);
        }
        for (x, y) in [(3, 3), (size - 4, 3), (3, size - 4)] {
            self.finder(x, y);
        }
        let places = self.alignment_places();
        let last = places.len().saturating_sub(1);
        for (i, x) in places.iter().enumerate() {
            for (j, y) in places.iter().enumerate() {
                let corner = (i == 0 && (j == 0 || j == last)) || (i == last && j == 0);
                if !corner {
                    self.alignment(*x, *y);
                }
            }
        }
        // Held for now, so the data skips them; set for real after the mask.
        self.format_bits(level, 0);
        self.version_bits();
    }

    fn finder(&mut self, cx: usize, cy: usize) {
        for dy in -4isize..=4 {
            for dx in -4isize..=4 {
                let (Some(x), Some(y)) = (cx.checked_add_signed(dx), cy.checked_add_signed(dy))
                else {
                    continue;
                };
                if x < self.size && y < self.size {
                    let dist = dx.abs().max(dy.abs());
                    self.set_fixed(x, y, dist != 2 && dist != 4);
                }
            }
        }
    }

    fn alignment(&mut self, cx: usize, cy: usize) {
        for dy in -2isize..=2 {
            for dx in -2isize..=2 {
                let x = cx.saturating_add_signed(dx);
                let y = cy.saturating_add_signed(dy);
                self.set_fixed(x, y, dx.abs().max(dy.abs()) != 1);
            }
        }
    }

    fn alignment_places(&self) -> Vec<usize> {
        let v = usize::from(self.version);
        if v == 1 {
            return Vec::new();
        }
        let n = v / 7 + 2;
        let step = (v * 8 + n * 3 + 5) / (n * 4 - 4) * 2;
        let mut out = vec![6; n];
        let mut pos = self.size - 7;
        for slot in out.iter_mut().skip(1).rev() {
            *slot = pos;
            pos -= step;
        }
        out
    }

    fn format_bits(&mut self, level: Level, mask: u32) {
        let data = (level.format_bits() << 3) | mask;
        let mut rem = data;
        for _ in 0..10 {
            rem = (rem << 1) ^ ((rem >> 9) * 0x537);
        }
        let bits = ((data << 10) | rem) ^ 0x5412;
        let bit = |i: usize| (bits >> i) & 1 == 1;
        let size = self.size;
        for i in 0..=5 {
            self.set_fixed(8, i, bit(i));
        }
        self.set_fixed(8, 7, bit(6));
        self.set_fixed(8, 8, bit(7));
        self.set_fixed(7, 8, bit(8));
        for i in 9..15 {
            self.set_fixed(14 - i, 8, bit(i));
        }
        for i in 0..8 {
            self.set_fixed(size - 1 - i, 8, bit(i));
        }
        for i in 8..15 {
            self.set_fixed(8, size - 15 + i, bit(i));
        }
        self.set_fixed(8, size - 8, true);
    }

    fn version_bits(&mut self) {
        if self.version < 7 {
            return;
        }
        let v = u32::from(self.version);
        let mut rem = v;
        for _ in 0..12 {
            rem = (rem << 1) ^ ((rem >> 11) * 0x1F25);
        }
        let bits = (v << 12) | rem;
        for i in 0..18 {
            let dark = (bits >> i) & 1 == 1;
            let a = self.size - 11 + i % 3;
            let b = i / 3;
            self.set_fixed(a, b, dark);
            self.set_fixed(b, a, dark);
        }
    }

    /// The codewords in the zigzag, two columns at a time from the right.
    fn place(&mut self, codewords: &[u8]) {
        let size = self.size;
        let total = codewords.len() * 8;
        let mut i = 0;
        let mut right = size - 1;
        loop {
            if right == 6 {
                right = 5;
            }
            for vert in 0..size {
                for j in 0..2 {
                    let x = right - j;
                    let upward = (right + 1) & 2 == 0;
                    let y = if upward { size - 1 - vert } else { vert };
                    if !self.fixed[y * size + x] && i < total {
                        self.dark[y * size + x] = (codewords[i >> 3] >> (7 - (i & 7))) & 1 == 1;
                        i += 1;
                    }
                }
            }
            if right < 2 {
                break;
            }
            right -= 2;
        }
    }

    fn apply_mask(&mut self, mask: u32) {
        let size = self.size;
        for y in 0..size {
            for x in 0..size {
                let flip = match mask {
                    0 => (x + y) % 2 == 0,
                    1 => y % 2 == 0,
                    2 => x % 3 == 0,
                    3 => (x + y) % 3 == 0,
                    4 => (x / 3 + y / 2) % 2 == 0,
                    5 => x * y % 2 + x * y % 3 == 0,
                    6 => (x * y % 2 + x * y % 3) % 2 == 0,
                    _ => ((x + y) % 2 + x * y % 3) % 2 == 0,
                };
                let at = y * size + x;
                if flip && !self.fixed[at] {
                    self.dark[at] = !self.dark[at];
                }
            }
        }
    }

    /// How hard the code is to scan: long runs, blocks, finder-like
    /// patterns and too much of one colour all count against it.
    fn penalty(&self) -> usize {
        let size = self.size;
        let mut out = 0;
        for across in [true, false] {
            for a in 0..size {
                let mut run_dark = false;
                let mut run = 0;
                let mut history = [0usize; 7];
                for b in 0..size {
                    let dark = if across {
                        self.get(b, a)
                    } else {
                        self.get(a, b)
                    };
                    if dark == run_dark {
                        run += 1;
                        if run == 5 {
                            out += 3;
                        } else if run > 5 {
                            out += 1;
                        }
                    } else {
                        add_history(run, &mut history, size);
                        if !run_dark {
                            out += finders(&history) * 40;
                        }
                        run_dark = dark;
                        run = 1;
                    }
                }
                if run_dark {
                    add_history(run, &mut history, size);
                    run = 0;
                }
                add_history(run + size, &mut history, size);
                out += finders(&history) * 40;
            }
        }
        for y in 0..size - 1 {
            for x in 0..size - 1 {
                let c = self.get(x, y);
                if c == self.get(x + 1, y) && c == self.get(x, y + 1) && c == self.get(x + 1, y + 1)
                {
                    out += 3;
                }
            }
        }
        let dark = self.dark.iter().filter(|d| **d).count();
        let total = size * size;
        let k = (dark * 20)
            .abs_diff(total * 10)
            .div_ceil(total)
            .saturating_sub(1);
        out + k * 10
    }
}

fn add_history(mut run: usize, history: &mut [usize; 7], size: usize) {
    if history[0] == 0 {
        run += size;
    }
    history.copy_within(0..6, 1);
    history[0] = run;
}

fn finders(h: &[usize; 7]) -> usize {
    let n = h[1];
    let core = n > 0 && h[2] == n && h[3] == n * 3 && h[4] == n && h[5] == n;
    usize::from(core && h[0] >= n * 4 && h[6] >= n)
        + usize::from(core && h[6] >= n * 4 && h[0] >= n)
}
