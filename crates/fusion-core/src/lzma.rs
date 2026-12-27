//! An LZMA stream unpacked in memory: the blocks of a `.paramesh` file (docs/fusion/FORMAT.md
//! "Mesh bodies") are packed so.

const TOP: u32 = 1 << 24;
const HALF: u16 = 1 << 10;

struct Range<'a> {
    data: &'a [u8],
    at: usize,
    range: u32,
    code: u32,
}

impl Range<'_> {
    fn normalize(&mut self) -> Option<()> {
        if self.range < TOP {
            self.range <<= 8;
            self.code = self.code << 8 | u32::from(*self.data.get(self.at)?);
            self.at += 1;
        }
        Some(())
    }

    fn bit(&mut self, p: &mut u16) -> Option<usize> {
        let bound = (self.range >> 11) * u32::from(*p);
        let bit = if self.code < bound {
            self.range = bound;
            *p += ((1 << 11) - *p) >> 5;
            0
        } else {
            self.range -= bound;
            self.code -= bound;
            *p -= *p >> 5;
            1
        };
        self.normalize()?;
        Some(bit)
    }

    fn direct(&mut self, bits: u32) -> Option<usize> {
        let mut out = 0;
        for _ in 0..bits {
            self.range >>= 1;
            let one = self.code >= self.range;
            if one {
                self.code -= self.range;
            }
            out = out << 1 | usize::from(one);
            self.normalize()?;
        }
        Some(out)
    }

    /// `bits` bits, the highest first.
    fn tree(&mut self, p: &mut [u16], bits: u32) -> Option<usize> {
        let mut m = 1;
        for _ in 0..bits {
            m = m << 1 | self.bit(&mut p[m])?;
        }
        Some(m - (1 << bits))
    }

    /// `bits` bits, the lowest first.
    fn reverse(&mut self, p: &mut [u16], bits: u32) -> Option<usize> {
        let (mut m, mut out) = (1, 0);
        for k in 0..bits {
            let bit = self.bit(&mut p[m])?;
            m = m << 1 | bit;
            out |= bit << k;
        }
        Some(out)
    }
}

struct Length {
    choice: [u16; 2],
    low: [[u16; 8]; 16],
    mid: [[u16; 8]; 16],
    high: [u16; 256],
}

impl Length {
    fn new() -> Self {
        Length { choice: [HALF; 2], low: [[HALF; 8]; 16], mid: [[HALF; 8]; 16], high: [HALF; 256] }
    }

    fn read(&mut self, r: &mut Range, pos: usize) -> Option<usize> {
        if r.bit(&mut self.choice[0])? == 0 {
            return r.tree(&mut self.low[pos], 3);
        }
        if r.bit(&mut self.choice[1])? == 0 {
            return Some(8 + r.tree(&mut self.mid[pos], 3)?);
        }
        Some(16 + r.tree(&mut self.high, 8)?)
    }
}

/// The `size` bytes the LZMA stream `data` unpacks to; `properties`: the byte that packs its
/// numbers of literal context, literal position and position bits. `None`: it is damaged or shorter.
pub(crate) fn unpack(properties: u8, data: &[u8], size: usize) -> Option<Vec<u8>> {
    let p = usize::from(properties);
    if p >= 9 * 5 * 5 || data.first() != Some(&0) {
        return None;
    }
    let (lc, lp, pb) = (p % 9, p / 9 % 5, p / 45);
    let mut r = Range { data, at: 5, range: u32::MAX, code: u32::from_be_bytes(data.get(1..5)?.try_into().ok()?) };
    let mut literals = vec![[HALF; 0x300]; 1 << (lc + lp)];
    let mut is_match = [[HALF; 16]; 12];
    let mut is_long = [[HALF; 16]; 12];
    let (mut is_rep, mut is_rep0, mut is_rep1, mut is_rep2) = ([HALF; 12], [HALF; 12], [HALF; 12], [HALF; 12]);
    let mut slots = [[HALF; 64]; 4];
    let mut near = [HALF; 128];
    let mut align = [HALF; 16];
    let (mut lengths, mut again) = (Length::new(), Length::new());
    // the sizes come from the file: what a damaged one claims is not set aside at once
    let mut out: Vec<u8> = Vec::with_capacity(size.min(1 << 24));
    let mut state = 0;
    let mut rep = [0usize; 4];
    while out.len() < size {
        let pos = out.len() & ((1 << pb) - 1);
        if r.bit(&mut is_match[state][pos])? == 0 {
            let before = usize::from(out.last().copied().unwrap_or(0));
            let probs = &mut literals[((out.len() & ((1 << lp) - 1)) << lc) + (before >> (8 - lc))];
            let mut symbol = 1;
            if state >= 7 {
                let mut matched = usize::from(*out.get(out.len().checked_sub(rep[0] + 1)?)?);
                while symbol < 0x100 {
                    let theirs = matched >> 7 & 1;
                    matched <<= 1;
                    let bit = r.bit(&mut probs[((1 + theirs) << 8) + symbol])?;
                    symbol = symbol << 1 | bit;
                    if bit != theirs {
                        break;
                    }
                }
            }
            while symbol < 0x100 {
                symbol = symbol << 1 | r.bit(&mut probs[symbol])?;
            }
            out.push(symbol as u8);
            state = match state {
                0..=3 => 0,
                4..=9 => state - 3,
                _ => state - 6,
            };
            continue;
        }
        let length;
        if r.bit(&mut is_rep[state])? == 1 {
            if r.bit(&mut is_rep0[state])? == 0 {
                if r.bit(&mut is_long[state][pos])? == 0 {
                    state = if state < 7 { 9 } else { 11 };
                    out.push(*out.get(out.len().checked_sub(rep[0] + 1)?)?);
                    continue;
                }
            } else {
                let which = if r.bit(&mut is_rep1[state])? == 0 { 1 } else { 2 + r.bit(&mut is_rep2[state])? };
                rep[..=which].rotate_right(1);
            }
            length = again.read(&mut r, pos)?;
            state = if state < 7 { 8 } else { 11 };
        } else {
            rep.rotate_right(1);
            length = lengths.read(&mut r, pos)?;
            state = if state < 7 { 7 } else { 10 };
            let slot = r.tree(&mut slots[length.min(3)], 6)?;
            rep[0] = if slot < 4 {
                slot
            } else {
                let bits = (slot >> 1) as u32 - 1;
                let base = (2 | slot & 1) << bits;
                if slot < 14 {
                    base + r.reverse(&mut near[base - slot..], bits)?
                } else {
                    base + (r.direct(bits - 4)? << 4) + r.reverse(&mut align, 4)?
                }
            };
            if rep[0] == 0xFFFF_FFFF {
                return None;
            }
        }
        let from = out.len().checked_sub(rep[0] + 1)?;
        for k in 0..(length + 2).min(size - out.len()) {
            out.push(out[from + k]);
        }
    }
    Some(out)
}
