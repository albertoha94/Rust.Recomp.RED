//! A small MPEG-4 Part 2 video decoder and MP4 reader, for the game's intro
//! movie (`intro.mp4`: 480 x 270, 30 frames a second). Written for this port
//! from the standard (ISO/IEC 14496-2), so that the movie plays the same on
//! Windows, macOS and Linux with no codec of the system.
//!
//! What it reads: rectangular progressive video with I and P pictures, H.263
//! quantisation, half-pixel motion, one or four vectors a macroblock, AC / DC
//! prediction and video packets. Anything else (B pictures, quarter pixel,
//! interlaced, sprites, data partitioning) is an error, and the movie is
//! skipped.

/// The video track of an MP4 file: the decoder's header, and each picture's
/// place in the file (start, length) with its time and length in seconds.
pub struct Track {
    pub header: Vec<u8>,
    pub samples: Vec<(usize, usize, f64, f64)>,
}

fn be(d: &[u8], at: usize, n: usize) -> Option<usize> {
    Some(d.get(at..at.checked_add(n)?)?.iter().fold(0, |v, &b| v << 8 | b as usize))
}

/// The boxes of `d`: (name, contents).
fn boxes(d: &[u8]) -> Vec<(&[u8], &[u8])> {
    let (mut out, mut at) = (Vec::new(), 0);
    while let Some(n) = be(d, at, 4).filter(|&n| n >= 8) {
        let Some(b) = at.checked_add(n).and_then(|end| d.get(at..end)) else { break };
        out.push((&b[4..8], &b[8..]));
        at += n;
    }
    out
}

fn find<'a>(d: &'a [u8], path: &[&[u8]]) -> Option<&'a [u8]> {
    let Some((first, rest)) = path.split_first() else { return Some(d) };
    boxes(d).into_iter().filter(|b| b.0 == *first).find_map(|b| find(b.1, rest))
}

/// Finds the MPEG-4 video track of an MP4 file.
pub fn track(d: &[u8]) -> Result<Track, String> {
    let moov = find(d, &[b"moov"]).ok_or("not an MP4 file")?;
    boxes(moov).into_iter().filter(|b| b.0 == b"trak").find_map(|b| video_track(d, b.1)).ok_or("no MPEG-4 video in it".into())
}

fn video_track(d: &[u8], trak: &[u8]) -> Option<Track> {
    let mdhd = find(trak, &[b"mdia", b"mdhd"])?;
    let scale = be(mdhd, if mdhd.first() == Some(&1) { 20 } else { 12 }, 4)?.max(1) as f64;
    let stbl = find(trak, &[b"mdia", b"minf", b"stbl"])?;
    let entry = find(find(stbl, &[b"stsd"])?.get(8..)?, &[b"mp4v"])?;
    let esds = find(entry.get(78..)?, &[b"esds"])?;
    // The decoder's header (DecoderSpecificInfo): from its first start code.
    let header = esds[esds.windows(3).position(|w| w == [0, 0, 1])?..].to_vec();

    let stsz = find(stbl, &[b"stsz"])?;
    let (one, count) = (be(stsz, 4, 4)?, be(stsz, 8, 4)?);
    if count > d.len() {
        return None;
    }
    // Each sample's length in ticks.
    let stts = find(stbl, &[b"stts"])?;
    let mut steps = Vec::with_capacity(count);
    for e in 0..be(stts, 4, 4)? {
        let n = be(stts, 8 + e * 8, 4)?.min(count - steps.len());
        steps.extend(std::iter::repeat_n(be(stts, 12 + e * 8, 4)?, n));
    }
    // The samples lie in chunks, so many in each.
    let (chunks, wide) = match find(stbl, &[b"stco"]) {
        Some(c) => (c, 4),
        None => (find(stbl, &[b"co64"])?, 8),
    };
    let stsc = find(stbl, &[b"stsc"])?;
    let runs = be(stsc, 4, 4)?;
    let mut samples = Vec::with_capacity(count);
    let (mut run, mut tick) = (0, 0);
    for chunk in 0..be(chunks, 4, 4)? {
        while run + 1 < runs && be(stsc, 8 + (run + 1) * 12, 4)? <= chunk + 1 {
            run += 1;
        }
        let mut at = be(chunks, 8 + chunk * wide, wide)?;
        for _ in 0..be(stsc, 12 + run * 12, 4)? {
            let i = samples.len();
            if i == count {
                break;
            }
            let n = if one != 0 { one } else { be(stsz, 12 + i * 4, 4)? };
            d.get(at..at.checked_add(n)?)?;
            let step = *steps.get(i)?;
            samples.push((at, n, tick as f64 / scale, step as f64 / scale));
            tick += step;
            at += n;
        }
    }
    (!samples.is_empty()).then_some(Track { header, samples })
}

// ---------------------------------------------------------------- bits

struct Bits<'a> {
    d: &'a [u8],
    pos: usize,
}

impl Bits<'_> {
    /// The next `n` (up to 25) bits, zeros past the end.
    fn peek(&self, n: usize) -> u32 {
        let at = self.pos / 8;
        let w = (0..4).fold(0u32, |v, i| v << 8 | self.d.get(at + i).copied().unwrap_or(0) as u32);
        if n == 0 { 0 } else { (w << (self.pos % 8)) >> (32 - n) }
    }
    fn get(&mut self, n: usize) -> u32 {
        let v = self.peek(n);
        self.pos += n;
        v
    }
    fn bit(&mut self) -> bool {
        self.get(1) != 0
    }
    /// A row of ones and the zero after it (stops at the end of the data).
    fn ones(&mut self) {
        while self.bit() {}
    }
    fn over(&self) -> bool {
        self.pos > self.d.len() * 8
    }
}

const DAMAGED: &str = "damaged picture data";

/// A code table: for every `bits`-bit prefix, (value, length; 0 = no code).
struct Vlc {
    bits: usize,
    t: Vec<(u8, u8)>,
}

impl Vlc {
    /// From (code, length) pairs; a value is its place in the list.
    fn new(codes: &[(u8, u8)]) -> Vlc {
        let bits = codes.iter().map(|c| c.1).max().unwrap_or(1) as usize;
        let mut t = vec![(0, 0); 1 << bits];
        for (i, &(code, len)) in codes.iter().enumerate() {
            let free = bits - len as usize;
            t[(code as usize) << free..(code as usize + 1) << free].fill((i as u8, len));
        }
        Vlc { bits, t }
    }
    fn read(&self, b: &mut Bits) -> Result<usize, String> {
        let (v, len) = self.t[b.peek(self.bits) as usize];
        if len == 0 || b.over() {
            return Err(DAMAGED.into());
        }
        b.pos += len as usize;
        Ok(v as usize)
    }
}

// Macroblock kind and chroma pattern. I pictures: kinds 3, 4, then stuffing.
// P pictures: 0 inter, 3 intra, 1 inter + dquant, 4 intra + dquant, 2 four
// vectors, then stuffing.
const MCBPC_I: [(u8, u8); 9] = [(1, 1), (1, 3), (2, 3), (3, 3), (1, 4), (1, 6), (2, 6), (3, 6), (1, 9)];
const MCBPC_P: [(u8, u8); 21] = [
    (1, 1), (3, 4), (2, 4), (5, 6), (3, 5), (4, 8), (3, 8), (3, 7), (3, 3), (7, 7), (6, 7), (5, 9), (4, 6), (4, 9), (3, 9), (2, 9), (2, 3),
    (5, 7), (4, 7), (5, 8), (1, 9),
];
const CBPY: [(u8, u8); 16] = [
    (3, 4), (5, 5), (4, 5), (9, 4), (3, 5), (7, 4), (2, 6), (11, 4), (2, 5), (3, 6), (5, 4), (10, 4), (4, 4), (8, 4), (6, 4), (3, 2),
];
const MVD: [(u8, u8); 33] = [
    (1, 1), (1, 2), (1, 3), (1, 4), (3, 6), (5, 7), (4, 7), (3, 7), (11, 9), (10, 9), (9, 9), (17, 10), (16, 10), (15, 10), (14, 10), (13, 10),
    (12, 10), (11, 10), (10, 10), (9, 10), (8, 10), (7, 10), (6, 10), (5, 10), (4, 10), (7, 11), (6, 11), (5, 11), (4, 11), (3, 11), (2, 11),
    (3, 12), (2, 12),
];
const DC_Y: [(u8, u8); 13] = [(3, 3), (3, 2), (2, 2), (2, 3), (1, 3), (1, 4), (1, 5), (1, 6), (1, 7), (1, 8), (1, 9), (1, 10), (1, 11)];
const DC_C: [(u8, u8); 13] = [(3, 2), (2, 2), (1, 2), (1, 3), (1, 4), (1, 5), (1, 6), (1, 7), (1, 8), (1, 9), (1, 10), (1, 11), (1, 12)];

/// The coefficient tables' last entry: the escape code.
#[cfg(test)]
const ESCAPE: usize = 102;
const AC_INTRA: [(u8, u8); 103] = [
    (0x2, 2), (0x6, 3), (0xf, 4), (0xd, 5), (0xc, 5), (0x15, 6), (0x13, 6), (0x12, 6), (0x17, 7), (0x1f, 8), (0x1e, 8), (0x1d, 8), (0x25, 9),
    (0x24, 9), (0x23, 9), (0x21, 9), (0x21, 10), (0x20, 10), (0xf, 10), (0xe, 10), (0x7, 11), (0x6, 11), (0x20, 11), (0x21, 11), (0x50, 12),
    (0x51, 12), (0x52, 12), (0xe, 4), (0x14, 6), (0x16, 7), (0x1c, 8), (0x20, 9), (0x1f, 9), (0xd, 10), (0x22, 11), (0x53, 12), (0x55, 12),
    (0xb, 5), (0x15, 7), (0x1e, 9), (0xc, 10), (0x56, 12), (0x11, 6), (0x1b, 8), (0x1d, 9), (0xb, 10), (0x10, 6), (0x22, 9), (0xa, 10),
    (0xd, 6), (0x1c, 9), (0x8, 10), (0x12, 7), (0x1b, 9), (0x54, 12), (0x14, 7), (0x1a, 9), (0x57, 12), (0x19, 8), (0x9, 10), (0x18, 8),
    (0x23, 11), (0x17, 8), (0x19, 9), (0x18, 9), (0x7, 10), (0x58, 12), (0x7, 4), (0xc, 6), (0x16, 8), (0x17, 9), (0x6, 10), (0x5, 11),
    (0x4, 11), (0x59, 12), (0xf, 6), (0x16, 9), (0x5, 10), (0xe, 6), (0x4, 10), (0x11, 7), (0x24, 11), (0x10, 7), (0x25, 11), (0x13, 7),
    (0x5a, 12), (0x15, 8), (0x5b, 12), (0x14, 8), (0x13, 8), (0x1a, 8), (0x15, 9), (0x14, 9), (0x13, 9), (0x12, 9), (0x11, 9), (0x26, 11),
    (0x27, 11), (0x5c, 12), (0x5d, 12), (0x5e, 12), (0x5f, 12), (0x3, 7),
];
const AC_INTER: [(u8, u8); 103] = [
    (0x2, 2), (0xf, 4), (0x15, 6), (0x17, 7), (0x1f, 8), (0x25, 9), (0x24, 9), (0x21, 10), (0x20, 10), (0x7, 11), (0x6, 11), (0x20, 11),
    (0x6, 3), (0x14, 6), (0x1e, 8), (0xf, 10), (0x21, 11), (0x50, 12), (0xe, 4), (0x1d, 8), (0xe, 10), (0x51, 12), (0xd, 5), (0x23, 9),
    (0xd, 10), (0xc, 5), (0x22, 9), (0x52, 12), (0xb, 5), (0xc, 10), (0x53, 12), (0x13, 6), (0xb, 10), (0x54, 12), (0x12, 6), (0xa, 10),
    (0x11, 6), (0x9, 10), (0x10, 6), (0x8, 10), (0x16, 7), (0x55, 12), (0x15, 7), (0x14, 7), (0x1c, 8), (0x1b, 8), (0x21, 9), (0x20, 9),
    (0x1f, 9), (0x1e, 9), (0x1d, 9), (0x1c, 9), (0x1b, 9), (0x1a, 9), (0x22, 11), (0x23, 11), (0x56, 12), (0x57, 12), (0x7, 4), (0x19, 9),
    (0x5, 11), (0xf, 6), (0x4, 11), (0xe, 6), (0xd, 6), (0xc, 6), (0x13, 7), (0x12, 7), (0x11, 7), (0x10, 7), (0x1a, 8), (0x19, 8),
    (0x18, 8), (0x17, 8), (0x16, 8), (0x15, 8), (0x14, 8), (0x13, 8), (0x18, 9), (0x17, 9), (0x16, 9), (0x15, 9), (0x14, 9), (0x13, 9),
    (0x12, 9), (0x11, 9), (0x7, 10), (0x6, 10), (0x5, 10), (0x4, 10), (0x24, 11), (0x25, 11), (0x26, 11), (0x27, 11), (0x58, 12),
    (0x59, 12), (0x5a, 12), (0x5b, 12), (0x5c, 12), (0x5d, 12), (0x5e, 12), (0x5f, 12), (0x3, 7),
];
/// The highest level of each run, in the tables' order: not the last
/// coefficient of the block, and the last.
const LEVELS_INTRA: [&[u8]; 2] = [&[27, 10, 5, 4, 3, 3, 3, 3, 2, 2, 1, 1, 1, 1, 1], &[8, 3, 2, 2, 2, 2, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1]];
const LEVELS_INTER: [&[u8]; 2] = [
    &[12, 6, 4, 3, 3, 3, 3, 2, 2, 2, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1],
    &[3, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1],
];

/// Coefficients: the codes, what each means, and each run's highest level.
struct Ac {
    vlc: Vlc,
    /// (last, run, level)
    means: Vec<(bool, usize, u8)>,
    levels: [&'static [u8]; 2],
}

impl Ac {
    fn new(codes: &[(u8, u8)], levels: [&'static [u8]; 2]) -> Ac {
        let mut means = Vec::new();
        for (last, runs) in levels.iter().enumerate() {
            for (run, &top) in runs.iter().enumerate() {
                means.extend((1..=top).map(|l| (last == 1, run, l)));
            }
        }
        Ac { vlc: Vlc::new(codes), means, levels }
    }

    fn code(&self, b: &mut Bits) -> Result<Option<(bool, usize, u8)>, String> {
        Ok(self.means.get(self.vlc.read(b)?).copied())
    }

    /// One coefficient: (last, run, level with its sign).
    fn read(&self, b: &mut Bits) -> Result<(bool, usize, i32), String> {
        let sign = |b: &mut Bits, l: u8| if b.bit() { -(l as i32) } else { l as i32 };
        if let Some((last, run, l)) = self.code(b)? {
            return Ok((last, run, sign(b, l)));
        }
        if !b.bit() {
            // Escape 1: a level above the table's highest for its run.
            let (last, run, l) = self.code(b)?.ok_or(DAMAGED)?;
            return Ok((last, run, sign(b, l + self.levels[last as usize][run])));
        }
        if !b.bit() {
            // Escape 2: a run above the table's longest for its level.
            let (last, run, l) = self.code(b)?.ok_or(DAMAGED)?;
            let longest = self.levels[last as usize].iter().rposition(|&t| t >= l).unwrap_or(0);
            return Ok((last, run + longest + 1, sign(b, l)));
        }
        // Escape 3: written out, with marker bits around the level.
        let (last, run) = (b.bit(), b.get(6) as usize);
        b.get(1);
        let level = (b.get(12) as i32) << 20 >> 20;
        b.get(1);
        Ok((last, run, level))
    }
}

const ZIGZAG: [u8; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43,
    36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];
const HORIZONTAL: [u8; 64] = [
    0, 1, 2, 3, 8, 9, 16, 17, 10, 11, 4, 5, 6, 7, 15, 14, 13, 12, 19, 18, 24, 25, 32, 33, 26, 27, 20, 21, 22, 23, 28, 29, 30, 31, 34, 35, 40, 41, 48,
    49, 42, 43, 36, 37, 38, 39, 44, 45, 46, 47, 50, 51, 56, 57, 58, 59, 52, 53, 54, 55, 60, 61, 62, 63,
];
const VERTICAL: [u8; 64] = [
    0, 8, 16, 24, 1, 9, 2, 10, 17, 25, 32, 40, 48, 56, 57, 49, 41, 33, 26, 18, 3, 11, 4, 12, 19, 27, 34, 42, 50, 58, 35, 43, 51, 59, 20, 28, 5, 13, 6,
    14, 21, 29, 36, 44, 52, 60, 37, 45, 53, 61, 22, 30, 7, 15, 23, 31, 38, 46, 54, 62, 39, 47, 55, 63,
];

/// The inverse transform of a block (rows of 8), in place.
fn idct(b: &mut [i32; 64]) {
    static COS: std::sync::OnceLock<[[f32; 8]; 8]> = std::sync::OnceLock::new();
    let k = COS.get_or_init(|| {
        std::array::from_fn(|x| {
            std::array::from_fn(|u| {
                let c = if u == 0 { std::f64::consts::FRAC_1_SQRT_2 } else { 1.0 };
                (0.5 * c * ((2 * x + 1) as f64 * u as f64 * std::f64::consts::PI / 16.0).cos()) as f32
            })
        })
    });
    let mut rows = [0f32; 64];
    for y in 0..8 {
        if b[y * 8..y * 8 + 8].iter().any(|&v| v != 0) {
            for x in 0..8 {
                rows[y * 8 + x] = (0..8).map(|u| k[x][u] * b[y * 8 + u] as f32).sum();
            }
        }
    }
    for x in 0..8 {
        for y in 0..8 {
            b[y * 8 + x] = (0..8).map(|v| k[y][v] * rows[v * 8 + x]).sum::<f32>().round() as i32;
        }
    }
}

// ---------------------------------------------------------------- pictures

/// One picture: planes Y, U, V, whole macroblocks.
type Planes = [Vec<u8>; 3];

/// What prediction needs of a block already read.
#[derive(Clone, Copy)]
struct Seen {
    /// The video packet it belongs to (0: none, or not an intra block).
    packet: u32,
    dc: i32,
    q: i32,
    /// The first row's and the first column's coefficients (1 to 7 used).
    row: [i32; 8],
    col: [i32; 8],
}
const UNSEEN: Seen = Seen { packet: 0, dc: 1024, q: 1, row: [0; 8], col: [0; 8] };

/// What a picture's header and its packets say.
struct State {
    /// A P picture (else I).
    p: bool,
    rounding: i32,
    /// Quantiser; under `dc_limit`, first coefficients have their own code.
    q: i32,
    dc_limit: i32,
    fcode: usize,
    packet: u32,
}

const DC_LIMITS: [i32; 8] = [99, 13, 15, 17, 19, 21, 23, 0];

pub struct Decoder {
    pub width: usize,
    pub height: usize,
    /// Size in macroblocks.
    mbw: usize,
    mbh: usize,
    time_bits: usize,
    packets: bool,
    frame: Planes,
    last: Planes,
    /// Blocks' prediction values: Y (2 x 2 a macroblock), U, V.
    seen: [Vec<Seen>; 3],
    /// Vectors of the picture's 8 x 8 blocks, with their packet.
    mv: Vec<(u32, [i32; 2])>,
    intra: Ac,
    inter: Ac,
    mcbpc: [Vlc; 2],
    cbpy: Vlc,
    mvd: Vlc,
    dc: [Vlc; 2],
}

/// The bits it takes to write up to `n`.
fn width_of(n: usize) -> usize {
    (usize::BITS - n.leading_zeros()).max(1) as usize
}

impl Decoder {
    /// From the track's header (its video object layer).
    pub fn new(header: &[u8]) -> Result<Decoder, String> {
        let at = header.windows(4).position(|w| w[..3] == [0, 0, 1] && w[3] & 0xF0 == 0x20).ok_or("no video header")?;
        let mut b = Bits { d: header, pos: (at + 4) * 8 };
        b.get(1 + 8);
        let mut version = 1;
        if b.bit() {
            version = b.get(4);
            b.get(3);
        }
        if b.get(4) == 15 {
            b.get(16); // the pixels' own shape
        }
        if b.bit() {
            b.get(3);
            if b.bit() {
                b.pos += 79;
            }
        }
        let shape = b.get(2);
        b.get(1);
        let resolution = b.get(16) as usize;
        b.get(1);
        let time_bits = width_of(resolution.saturating_sub(1));
        if b.bit() {
            b.get(time_bits);
        }
        b.get(1);
        let width = b.get(13) as usize;
        b.get(1);
        let height = b.get(13) as usize;
        b.get(1);
        let interlaced = b.bit();
        b.get(1); // overlapped motion is off
        let sprite = b.get(if version == 1 { 1 } else { 2 }) != 0;
        let (deep, other_quant) = (b.bit(), b.bit());
        let quarter = version != 1 && b.bit();
        let complexity = !b.bit();
        let packets = !b.bit();
        let partitioned = b.bit();
        let more = version != 1 && b.get(2) != 0;
        let scalable = b.bit();
        if b.over() || width == 0 || height == 0 || width > 4096 || height > 4096 {
            return Err("damaged video header".into());
        }
        if shape != 0 || interlaced || sprite || deep || other_quant || quarter || complexity || partitioned || more || scalable {
            return Err("video tools this player doesn't have".into());
        }
        let (mbw, mbh) = (width.div_ceil(16), height.div_ceil(16));
        let n = mbw * mbh;
        let frame = [vec![16; n * 256], vec![128; n * 64], vec![128; n * 64]];
        Ok(Decoder {
            width,
            height,
            mbw,
            mbh,
            time_bits,
            packets,
            last: frame.clone(),
            frame,
            seen: [vec![UNSEEN; n * 4], vec![UNSEEN; n], vec![UNSEEN; n]],
            mv: vec![(0, [0; 2]); n * 4],
            intra: Ac::new(&AC_INTRA, LEVELS_INTRA),
            inter: Ac::new(&AC_INTER, LEVELS_INTER),
            mcbpc: [Vlc::new(&MCBPC_I), Vlc::new(&MCBPC_P)],
            cbpy: Vlc::new(&CBPY),
            mvd: Vlc::new(&MVD),
            dc: [Vlc::new(&DC_Y), Vlc::new(&DC_C)],
        })
    }

    /// Decodes one picture.
    pub fn decode(&mut self, data: &[u8]) -> Result<(), String> {
        let at = data.windows(4).position(|w| w == [0, 0, 1, 0xB6]).ok_or("no picture in the data")?;
        let mut b = Bits { d: data, pos: (at + 4) * 8 };
        let kind = b.get(2);
        if kind > 1 {
            return Err("a kind of picture this player doesn't have".into());
        }
        b.ones();
        b.get(1 + self.time_bits + 1);
        if !b.bit() {
            return Ok(()); // not coded: the last picture stays
        }
        let p = kind == 1;
        let rounding = if p { b.get(1) as i32 } else { 0 };
        let dc_limit = DC_LIMITS[b.get(3) as usize];
        let q = b.get(5).max(1) as i32;
        let fcode = if p { b.get(3).max(1) as usize } else { 1 };
        let mut s = State { p, rounding, q, dc_limit, fcode, packet: 1 };
        std::mem::swap(&mut self.frame, &mut self.last);
        for v in &mut self.seen {
            v.fill(UNSEEN);
        }
        self.mv.fill((0, [0; 2]));
        let count = self.mbw * self.mbh;
        let mut mb = 0;
        while mb < count {
            if self.packets && mb > 0 {
                if let Some(to) = self.packet_header(&mut b, &mut s)? {
                    if to < mb || to >= count {
                        return Err(DAMAGED.into());
                    }
                    // Macroblocks missing before it stay as they were.
                    while mb < to {
                        self.predict(mb, [[0; 2]; 4], s.rounding);
                        mb += 1;
                    }
                }
            }
            self.macroblock(&mut b, mb, &mut s)?;
            mb += 1;
        }
        Ok(())
    }

    /// A video packet's header, if one starts here: its first macroblock.
    fn packet_header(&self, b: &mut Bits, s: &mut State) -> Result<Option<usize>, String> {
        // Filled up to the byte (a zero, then ones), then zeros and a one.
        let fill = 8 - b.pos % 8;
        let zeros = if s.p { 15 + s.fcode } else { 16 };
        let mut n = Bits { d: b.d, pos: b.pos + fill };
        if b.peek(fill) != (1 << (fill - 1)) - 1 || n.get(zeros) != 0 || !n.bit() {
            return Ok(None);
        }
        let mb = n.get(width_of(self.mbw * self.mbh - 1)) as usize;
        s.q = n.get(5).max(1) as i32;
        s.packet += 1;
        if n.bit() {
            // The picture's header again.
            n.ones();
            n.get(1 + self.time_bits + 1);
            if (n.get(2) == 1) != s.p {
                return Err(DAMAGED.into());
            }
            s.dc_limit = DC_LIMITS[n.get(3) as usize];
            if s.p {
                s.fcode = n.get(3).max(1) as usize;
            }
        }
        b.pos = n.pos;
        Ok(Some(mb))
    }

    /// The place in `mv` of 8 x 8 block `i` of macroblock (x, y).
    fn mv_at(&self, x: usize, y: usize, i: usize) -> usize {
        (y * 2 + i / 2) * self.mbw * 2 + x * 2 + i % 2
    }

    fn macroblock(&mut self, b: &mut Bits, mb: usize, s: &mut State) -> Result<(), String> {
        let (x, y) = (mb % self.mbw, mb / self.mbw);
        for i in 0..4 {
            let at = self.mv_at(x, y, i);
            self.mv[at] = (s.packet, [0; 2]);
        }
        let (kind, cbpc) = loop {
            if s.p && b.bit() {
                // Not coded: as in the last picture.
                self.predict(mb, [[0; 2]; 4], s.rounding);
                return Ok(());
            }
            let v = self.mcbpc[s.p as usize].read(b)?;
            let kinds: &[i32] = if s.p { &[0, 3, 1, 4, 2] } else { &[3, 4] };
            if let Some(&k) = kinds.get(v / 4) {
                break (k, v % 4);
            } // else stuffing: again
        };
        let intra = kind >= 3;
        let ac_pred = intra && b.bit();
        let coded = (self.cbpy.read(b)? ^ if intra { 0 } else { 15 }) << 2 | cbpc;
        let dc_coded = s.q < s.dc_limit;
        if kind == 1 || kind == 4 {
            s.q = (s.q + [-1, -2, 1, 2][b.get(2) as usize]).clamp(1, 31);
        }
        if !intra {
            let mut mvs = [[0; 2]; 4];
            if kind == 2 {
                for i in 0..4 {
                    mvs[i] = self.vector(b, x, y, i, s)?;
                    let at = self.mv_at(x, y, i);
                    self.mv[at].1 = mvs[i];
                }
            } else {
                mvs = [self.vector(b, x, y, 0, s)?; 4];
                for i in 0..4 {
                    let at = self.mv_at(x, y, i);
                    self.mv[at].1 = mvs[i];
                }
            }
            self.predict(mb, mvs, s.rounding);
        }
        for i in 0..6 {
            let coded = coded >> (5 - i) & 1 != 0;
            let mut block = [0i32; 64];
            if intra {
                self.intra_block(b, &mut block, (x, y, i), s, [dc_coded, coded, ac_pred])?;
            } else if coded {
                coefficients(&self.inter, b, &mut block, 0, &ZIGZAG)?;
                dequantise(&mut block, s.q, 0);
            } else {
                continue;
            }
            idct(&mut block);
            let (plane, bx, by, pitch) = match i {
                0..=3 => (0, x * 16 + i % 2 * 8, y * 16 + i / 2 * 8, self.mbw * 16),
                _ => (i - 3, x * 8, y * 8, self.mbw * 8),
            };
            for (r, row) in block.chunks_exact(8).enumerate() {
                let at = (by + r) * pitch + bx;
                for (o, &v) in self.frame[plane][at..at + 8].iter_mut().zip(row) {
                    *o = (if intra { v } else { *o as i32 + v }).clamp(0, 255) as u8;
                }
            }
        }
        Ok(())
    }

    fn intra_block(&mut self, b: &mut Bits, block: &mut [i32; 64], (x, y, i): (usize, usize, usize), s: &State, [dc_coded, coded, ac_pred]: [bool; 3]) -> Result<(), String> {
        let luma = i < 4;
        let (plane, bx, by, pitch) = if luma { (0, x * 2 + i % 2, y * 2 + i / 2, self.mbw * 2) } else { (i - 3, x, y, self.mbw) };
        let q = s.q;
        // The first coefficient's own step.
        let step = match (luma, q) {
            (_, ..=4) => 8,
            (true, 5..=8) => 2 * q,
            (true, 9..=24) => q + 8,
            (true, _) => 2 * q - 16,
            (false, 5..=24) => (q + 13) / 2,
            (false, _) => q - 6,
        };
        // Predicted from the block on the left or the one above, whichever
        // way the picture changes less.
        let seen = |dx: usize, dy: usize| {
            let v = if bx >= dx && by >= dy { self.seen[plane][(by - dy) * pitch + bx - dx] } else { UNSEEN };
            if v.packet == s.packet { v } else { UNSEEN }
        };
        let (left, corner, top) = (seen(1, 0), seen(1, 1), seen(0, 1));
        let above = (left.dc - corner.dc).abs() < (corner.dc - top.dc).abs();
        let from = if above { top } else { left };
        if dc_coded {
            let n = self.dc[!luma as usize].read(b)?;
            if n > 0 {
                let v = b.get(n) as i32;
                block[0] = if v >> (n - 1) == 0 { v - (1 << n) + 1 } else { v };
                if n > 8 {
                    b.get(1);
                }
            }
        }
        if coded {
            let scan = match (ac_pred, above) {
                (false, _) => &ZIGZAG,
                (true, true) => &HORIZONTAL,
                (true, false) => &VERTICAL,
            };
            coefficients(&self.intra, b, block, dc_coded as usize, scan)?;
        }
        block[0] += (from.dc + step / 2) / step;
        if ac_pred {
            for k in 1..8 {
                let (v, at) = if above { (from.row[k], k) } else { (from.col[k], k * 8) };
                // To this block's quantiser, rounded to the nearest.
                let v = v * from.q;
                block[at] += (v.abs() + q / 2) / q * v.signum();
            }
        }
        for v in block.iter_mut() {
            *v = (*v).clamp(-2048, 2047);
        }
        let dc = (block[0] * step).clamp(0, 2047);
        self.seen[plane][by * pitch + bx] =
            Seen { packet: s.packet, dc, q, row: std::array::from_fn(|k| block[k]), col: std::array::from_fn(|k| block[k * 8]) };
        dequantise(block, q, 1);
        block[0] = dc;
        Ok(())
    }

    /// The vector of 8 x 8 block `i` (0: also the whole macroblock's).
    fn vector(&self, b: &mut Bits, x: usize, y: usize, i: usize, s: &State) -> Result<[i32; 2], String> {
        let (bx, by) = ((x * 2 + i % 2) as isize, (y * 2 + i / 2) as isize);
        let w = self.mbw as isize * 2;
        let at = |dx: isize, dy: isize| {
            let (px, py) = (bx + dx, by + dy);
            (px >= 0 && px < w && py >= 0).then(|| self.mv[(py * w + px) as usize]).filter(|m| m.0 == s.packet).map(|m| m.1)
        };
        // The middle one of three neighbours'; with only one there, that one.
        let near = [at(-1, 0), at(0, -1), at([2, 1, 1, -1][i], -1)];
        let near = match near {
            [Some(m), None, None] | [None, Some(m), None] | [None, None, Some(m)] => [m; 3],
            _ => near.map(|m| m.unwrap_or_default()),
        };
        let mut out = [0; 2];
        for (k, o) in out.iter_mut().enumerate() {
            let [p, q, r] = near.map(|m| m[k]);
            let middle = p.max(q).min(p.min(q).max(r));
            let mut v = self.mvd.read(b)? as i32;
            if v != 0 {
                let minus = b.bit();
                v = ((v - 1) << (s.fcode - 1) | b.get(s.fcode - 1) as i32) + 1;
                if minus {
                    v = -v;
                }
            }
            // Wraps around within its range.
            let bits = 27 - s.fcode as u32;
            *o = (v + middle) << bits >> bits;
        }
        Ok(out)
    }

    /// Fills a macroblock from the last picture, moved by its vectors.
    fn predict(&mut self, mb: usize, mvs: [[i32; 2]; 4], rounding: i32) {
        let (x, y) = (mb % self.mbw * 16, mb / self.mbw * 16);
        let (w, h) = (self.mbw * 16, self.mbh * 16);
        for (i, mv) in mvs.iter().enumerate() {
            moved(&self.last[0], &mut self.frame[0], (w, h), (x + i % 2 * 8, y + i / 2 * 8), *mv, rounding);
        }
        // Colour: the mean of the four, in half pixels of its own.
        let mv = [0, 1].map(|k| {
            let sum: i32 = mvs.iter().map(|m| m[k]).sum();
            let s = sum.abs();
            ([0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 2][(s & 15) as usize] + (s >> 4) * 2) * sum.signum()
        });
        for k in 1..3 {
            moved(&self.last[k], &mut self.frame[k], (w / 2, h / 2), (x / 2, y / 2), mv, rounding);
        }
    }

    /// The picture as RGB rows, top down.
    pub fn rgb(&self, out: &mut Vec<u8>) {
        let (w, h) = (self.width, self.height);
        out.resize(w * h * 3, 0);
        let pitch = self.mbw * 16;
        let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
        // Colour has half the pixels each way: the nearest one and the next.
        let near = |v: usize, n: usize| (v / 2, if v % 2 == 0 { (v / 2).saturating_sub(1) } else { (v / 2 + 1).min(n - 1) });
        for (y, row) in out.chunks_exact_mut(w * 3).enumerate() {
            let (r0, r1) = near(y, ch);
            for (x, o) in row.chunks_exact_mut(3).enumerate() {
                let (c0, c1) = near(x, cw);
                let colour = |p: &[u8]| {
                    let at = |r: usize, c: usize| p[r * pitch / 2 + c] as i32;
                    ((9 * at(r0, c0) + 3 * at(r0, c1) + 3 * at(r1, c0) + at(r1, c1) + 8) >> 4) - 128
                };
                let (l, u, v) = ((self.frame[0][y * pitch + x] as i32 - 16) * 298, colour(&self.frame[1]), colour(&self.frame[2]));
                for (o, c) in o.iter_mut().zip([l + 409 * v, l - 100 * u - 208 * v, l + 516 * u]) {
                    *o = ((c + 128) >> 8).clamp(0, 255) as u8;
                }
            }
        }
    }
}

/// A block's coefficients from place `at` of the scan on, as written.
fn coefficients(t: &Ac, b: &mut Bits, block: &mut [i32; 64], mut at: usize, scan: &[u8; 64]) -> Result<(), String> {
    loop {
        let (last, run, level) = t.read(b)?;
        at += run;
        block[*scan.get(at).ok_or(DAMAGED)? as usize] = level;
        at += 1;
        if last {
            return Ok(());
        }
    }
}

/// H.263 steps: levels to coefficients, from place `from` on.
fn dequantise(block: &mut [i32; 64], q: i32, from: usize) {
    for v in &mut block[from..] {
        *v = ((q * (2 * v.abs() + 1) - (q % 2 == 0) as i32) * v.signum()).clamp(-2048, 2047);
    }
}

/// Copies an 8 x 8 block from `src`, moved by `mv` half pixels; past the
/// picture's edge its last pixel goes on.
fn moved(src: &[u8], dst: &mut [u8], (w, h): (usize, usize), (x, y): (usize, usize), mv: [i32; 2], rounding: i32) {
    let (sx, sy) = (x as i32 + (mv[0] >> 1), y as i32 + (mv[1] >> 1));
    let half = (mv[0] & 1 != 0, mv[1] & 1 != 0);
    let cols: [usize; 9] = std::array::from_fn(|i| (sx + i as i32).clamp(0, w as i32 - 1) as usize);
    let px: [[i32; 9]; 9] = std::array::from_fn(|j| {
        let row = (sy + j as i32).clamp(0, h as i32 - 1) as usize * w;
        cols.map(|c| src[row + c] as i32)
    });
    for j in 0..8 {
        for (i, o) in dst[(y + j) * w + x..][..8].iter_mut().enumerate() {
            *o = match half {
                (false, false) => px[j][i],
                (true, false) => (px[j][i] + px[j][i + 1] + 1 - rounding) >> 1,
                (false, true) => (px[j][i] + px[j + 1][i] + 1 - rounding) >> 1,
                (true, true) => (px[j][i] + px[j][i + 1] + px[j + 1][i] + px[j + 1][i + 1] + 2 - rounding) >> 2,
            } as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No code starts with another, and the coefficient tables are whole.
    #[test]
    fn code_tables() {
        for t in [&MCBPC_I[..], &MCBPC_P, &CBPY, &MVD, &DC_Y, &DC_C, &AC_INTRA, &AC_INTER] {
            for (i, a) in t.iter().enumerate() {
                assert!((a.0 as u32) < 1 << a.1);
                for b in &t[i + 1..] {
                    let n = a.1.min(b.1);
                    assert_ne!(a.0 as u32 >> (a.1 - n), b.0 as u32 >> (b.1 - n), "{a:?} {b:?}");
                }
            }
        }
        assert_eq!(Ac::new(&AC_INTRA, LEVELS_INTRA).means.len(), ESCAPE);
        assert_eq!(Ac::new(&AC_INTER, LEVELS_INTER).means.len(), ESCAPE);
        for s in [ZIGZAG, HORIZONTAL, VERTICAL] {
            let mut s = s.to_vec();
            s.sort();
            assert!(s.iter().enumerate().all(|(i, &v)| i == v as usize));
        }
    }

    #[test]
    fn idct_of_a_flat_block() {
        let mut b = [0; 64];
        b[0] = 800;
        idct(&mut b);
        assert_eq!(b, [100; 64]);
    }

    #[test]
    fn damaged_files_are_errors() {
        assert!(track(b"not a movie").is_err());
        assert!(track(&[0, 0, 0, 16, b'm', b'o', b'o', b'v', 0, 0, 0, 99, 0, 0, 0, 0]).is_err());
        assert!(Decoder::new(&[0, 0, 1, 0x20, 1]).is_err());
    }

    /// By hand, with the game's own movie and the same one decoded by FFmpeg
    /// (yuv420p; s16le): RED_MP4=intro.mp4 RED_YUV=ref.yuv RED_PCM=ref.pcm
    /// cargo test --release -p red-run like_ffmpeg -- --ignored --nocapture
    #[test]
    #[ignore]
    fn like_ffmpeg() {
        let d = std::fs::read(std::env::var("RED_MP4").unwrap()).unwrap();
        let want = std::fs::read(std::env::var("RED_YUV").unwrap()).unwrap();
        let t = track(&d).unwrap();
        let mut v = Decoder::new(&t.header).unwrap();
        let (w, h) = (v.width, v.height);
        let (mut worst, mut most) = ((f64::INFINITY, 0, 0), 0);
        let mut spent = std::time::Duration::ZERO;
        for (n, f) in want.chunks_exact(w * h * 3 / 2).enumerate() {
            let s = t.samples[n];
            let started = std::time::Instant::now();
            v.decode(&d[s.0..s.0 + s.1]).unwrap_or_else(|e| panic!("picture {n}: {e}"));
            spent += started.elapsed();
            let mut at = 0;
            for (k, (pw, ph)) in [(w, h), (w / 2, h / 2), (w / 2, h / 2)].into_iter().enumerate() {
                let pitch = v.mbw * if k == 0 { 16 } else { 8 };
                let mut sum = 0u64;
                for y in 0..ph {
                    for x in 0..pw {
                        let e = v.frame[k][y * pitch + x].abs_diff(f[at + y * pw + x]);
                        most = most.max(e);
                        sum += e as u64 * e as u64;
                    }
                }
                at += pw * ph;
                let psnr = 10.0 * (255.0 * 255.0 * (pw * ph) as f64 / sum.max(1) as f64).log10();
                if psnr < worst.0 {
                    worst = (psnr, n, k);
                }
            }
        }
        if let Ok(p) = std::env::var("RED_PCM") {
            let want: Vec<i16> = std::fs::read(p).unwrap().chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
            let (got, rate, channels) = crate::audio::decode(d.clone()).unwrap();
            // symphonia may leave out the encoder's first, empty samples.
            let off = |lag: usize| want[lag..].iter().zip(&got).map(|(&a, &b)| (a as i32 - b as i32).unsigned_abs()).max().unwrap();
            let best = (0..=3).map(|k| (off(k * 1024), k * 1024)).min().unwrap();
            println!("sound: {} of {} samples, {rate} Hz, {channels} ch, starts at {}, largest difference {}", got.len(), want.len(), best.1, best.0);
            assert!(best.0 <= 4);
        }
        println!("{} pictures {w} x {h}, {spent:.2?}; worst {:.1} dB (picture {}, plane {}), largest difference {most}", t.samples.len(), worst.0, worst.1, worst.2);
        assert_eq!(t.samples.len(), want.len() / (w * h * 3 / 2));
        assert!(worst.0 > 45.0);
    }
}
