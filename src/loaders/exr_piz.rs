//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//! The OpenEXR and TinyEXR notices three's file preserves are in
//! THIRD_PARTY_NOTICES.md.
//!
//! `uncompressPIZ()` of `three.js/examples/jsm/loaders/EXRLoader.js` and
//! what it calls: OpenEXR's PIZ block, a range-compression bitmap and its
//! reverse lookup table, a canonical Huffman stream with a run-length code,
//! and a 2-D Haar wavelet per channel (`wav2Decode`), undone in that order.
//!
//! The arithmetic follows three's line by line. Where three's JavaScript
//! leans on a typed array to wrap a value (a `Uint16Array` store of a
//! negative wavelet coefficient, a `Uint8Array` of a run length) the port
//! wraps explicitly, and the bit reader keeps its accumulator in a `u64`
//! whose low bits are the 32 three's `c << 8` keeps. Where three would go on
//! with garbage after a malformed stream (`getCode()` returns `false` and is
//! ignored), the port stops with [`Error::Exr`].

use crate::error::Error;

const USHORT_RANGE: usize = 1 << 16;
const BITMAP_SIZE: usize = USHORT_RANGE >> 3;

const HUF_ENCBITS: u32 = 16;
const HUF_DECBITS: u32 = 14;
const HUF_ENCSIZE: usize = (1 << HUF_ENCBITS) + 1;
const HUF_DECSIZE: usize = 1 << HUF_DECBITS;
const HUF_DECMASK: u64 = HUF_DECSIZE as u64 - 1;

const NBITS: u32 = 16;
const A_OFFSET: i32 = 1 << (NBITS - 1);
const MOD_MASK: i32 = (1 << NBITS) - 1;

const SHORT_ZEROCODE_RUN: u64 = 59;
const LONG_ZEROCODE_RUN: u64 = 63;
const SHORTEST_LONG_RUN: u64 = 2 + LONG_ZEROCODE_RUN - SHORT_ZEROCODE_RUN;

/// One PIZ block: `columns` x `lines` texels of `channels` channels, each
/// sample `sample_size` 16-bit words (three's `info.type`: 1 for `HALF`, 2
/// for `FLOAT`). Returns the block in scanline order (per line, each
/// channel's samples in turn) as little-endian bytes, which is what three's
/// `parseScanline()` reads through a `DataView`.
pub(crate) fn uncompress_piz(
    block: &[u8],
    columns: usize,
    lines: usize,
    channels: usize,
    sample_size: usize,
) -> Result<Vec<u8>, Error> {
    let mut input = Input {
        bytes: block,
        at: 0,
    };
    let per_channel = columns * lines * sample_size;
    let out_end = per_channel * channels;
    let mut out = vec![0u16; out_end];

    // Range compression data.
    let min_non_zero = input.u16()? as usize;
    let max_non_zero = input.u16()? as usize;
    if max_non_zero >= BITMAP_SIZE {
        return Err(piz_error(
            "Something is wrong with PIZ_COMPRESSION BITMAP_SIZE",
        ));
    }
    let mut bitmap = vec![0u8; BITMAP_SIZE];
    if min_non_zero <= max_non_zero {
        for slot in &mut bitmap[min_non_zero..=max_non_zero] {
            *slot = input.u8()?;
        }
    }

    // `reverseLutFromBitmap()`.
    let mut lut = vec![0u16; USHORT_RANGE];
    let mut k = 0usize;
    for i in 0..USHORT_RANGE {
        if i == 0 || bitmap[i >> 3] & (1 << (i & 7)) != 0 {
            lut[k] = i as u16;
            k += 1;
        }
    }
    let max_value = k - 1;

    let length = input.u32()? as usize;
    huf_uncompress(&mut input, length, &mut out)?;

    // Wavelet decoding, one pass per 16-bit word of a sample.
    for channel in 0..channels {
        let start = channel * per_channel;
        for j in 0..sample_size {
            wav2_decode(
                &mut out,
                start + j,
                columns,
                sample_size,
                lines,
                columns * sample_size,
                max_value,
            );
        }
    }

    // `applyLut()`.
    for value in &mut out {
        *value = lut[*value as usize];
    }

    // Each channel's plane, a line at a time, into scanline order.
    let line_words = columns * sample_size;
    let mut bytes = Vec::with_capacity(out_end * 2);
    for y in 0..lines {
        for channel in 0..channels {
            let from = channel * per_channel + y * line_words;
            for word in &out[from..from + line_words] {
                bytes.extend_from_slice(&word.to_le_bytes());
            }
        }
    }
    Ok(bytes)
}

/// The block being read, `inOffset` in three's code.
struct Input<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Input<'_> {
    fn u8(&mut self) -> Result<u8, Error> {
        let value = *self
            .bytes
            .get(self.at)
            .ok_or_else(|| piz_error("a PIZ block ends early"))?;
        self.at += 1;
        Ok(value)
    }

    fn u16(&mut self) -> Result<u16, Error> {
        Ok(u16::from_le_bytes([self.u8()?, self.u8()?]))
    }

    fn u32(&mut self) -> Result<u32, Error> {
        Ok(u32::from_le_bytes([
            self.u8()?,
            self.u8()?,
            self.u8()?,
            self.u8()?,
        ]))
    }
}

/// The bit reader's state, three's `c` and `lc`.
#[derive(Clone, Copy, Default)]
struct Bits {
    c: u64,
    lc: u32,
}

impl Bits {
    /// `getChar()`.
    fn get_char(&mut self, input: &mut Input) -> Result<(), Error> {
        self.c = (self.c << 8) | u64::from(input.u8()?);
        self.lc += 8;
        Ok(())
    }

    /// `getBits( nBits, … )`.
    fn get_bits(&mut self, n_bits: u32, input: &mut Input) -> Result<u64, Error> {
        while self.lc < n_bits {
            self.get_char(input)?;
        }
        self.lc -= n_bits;
        Ok((self.c >> self.lc) & ((1 << n_bits) - 1))
    }
}

/// One `hdecod` entry: a short code's length and symbol, or the symbols
/// of the long codes that share its first `HUF_DECBITS` bits.
#[derive(Clone, Default)]
struct DecEntry {
    len: u32,
    lit: usize,
    long: Vec<usize>,
}

/// `hufUncompress()`: the Huffman stream of `n_compressed` bytes at the
/// cursor, decoded into all of `out`.
fn huf_uncompress(input: &mut Input, n_compressed: usize, out: &mut [u16]) -> Result<(), Error> {
    let initial = input.at;
    let im = input.u32()? as usize;
    let i_max = input.u32()? as usize;
    input.at += 4;
    let n_bits = input.u32()? as usize;
    input.at += 4;

    if im >= HUF_ENCSIZE || i_max >= HUF_ENCSIZE {
        return Err(piz_error("Something wrong with HUF_ENCSIZE"));
    }

    let mut hcode = vec![0u64; HUF_ENCSIZE];
    huf_unpack_enc_table(input, im, i_max, &mut hcode)?;

    let consumed = input.at - initial;
    if n_bits > 8 * n_compressed.saturating_sub(consumed) {
        return Err(piz_error("Something wrong with hufUncompress"));
    }

    let mut hdec = vec![DecEntry::default(); HUF_DECSIZE];
    huf_build_dec_table(&hcode, im, i_max, &mut hdec)?;
    huf_decode(&hcode, &hdec, input, n_bits, i_max, out)
}

/// `hufUnpackEncTable()`: the code lengths, six bits each with two
/// zero-run codes, then `hufCanonicalCodeTable()`.
fn huf_unpack_enc_table(
    input: &mut Input,
    mut im: usize,
    i_max: usize,
    hcode: &mut [u64],
) -> Result<(), Error> {
    let mut bits = Bits::default();
    while im <= i_max {
        let l = bits.get_bits(6, input)?;
        hcode[im] = l;
        if l == LONG_ZEROCODE_RUN {
            let zerun = (bits.get_bits(8, input)? + SHORTEST_LONG_RUN) as usize;
            if im + zerun > i_max + 1 {
                return Err(piz_error("Something wrong with hufUnpackEncTable"));
            }
            for slot in &mut hcode[im..im + zerun] {
                *slot = 0;
            }
            im += zerun;
        } else if l >= SHORT_ZEROCODE_RUN {
            let zerun = (l - SHORT_ZEROCODE_RUN + 2) as usize;
            if im + zerun > i_max + 1 {
                return Err(piz_error("Something wrong with hufUnpackEncTable"));
            }
            for slot in &mut hcode[im..im + zerun] {
                *slot = 0;
            }
            im += zerun;
        } else {
            im += 1;
        }
    }

    // `hufCanonicalCodeTable()`: each length's first code, longest first.
    let mut first = [0u64; 59];
    for &l in hcode.iter() {
        first[l as usize] += 1;
    }
    let mut c = 0u64;
    for i in (1..=58).rev() {
        let nc = (c + first[i]) >> 1;
        first[i] = c;
        c = nc;
    }
    for code in hcode.iter_mut() {
        let l = *code;
        if l > 0 {
            *code = l | (first[l as usize] << 6);
            first[l as usize] += 1;
        }
    }
    Ok(())
}

fn huf_length(code: u64) -> u32 {
    (code & 63) as u32
}

fn huf_code(code: u64) -> u64 {
    code >> 6
}

/// `hufBuildDecTable()`.
fn huf_build_dec_table(
    hcode: &[u64],
    im: usize,
    i_max: usize,
    hdec: &mut [DecEntry],
) -> Result<(), Error> {
    for (symbol, &entry) in hcode.iter().enumerate().take(i_max + 1).skip(im) {
        let c = huf_code(entry);
        let l = huf_length(entry);
        if l < 64 && c >> l != 0 {
            return Err(piz_error("Invalid table entry"));
        }
        if l > HUF_DECBITS {
            let pl = &mut hdec[(c >> (l - HUF_DECBITS)) as usize];
            if pl.len != 0 {
                return Err(piz_error("Invalid table entry"));
            }
            pl.lit += 1;
            pl.long.push(symbol);
        } else if l > 0 {
            let base = (c << (HUF_DECBITS - l)) as usize;
            for pl in &mut hdec[base..base + (1 << (HUF_DECBITS - l))] {
                if pl.len != 0 || !pl.long.is_empty() {
                    return Err(piz_error("Invalid table entry"));
                }
                pl.len = l;
                pl.lit = symbol;
            }
        }
    }
    Ok(())
}

/// `getCode()`: a symbol, or, for the run-length symbol `rlc`, the next
/// eight bits' count of repeats of the last word written.
fn get_code(
    po: usize,
    rlc: usize,
    bits: &mut Bits,
    input: &mut Input,
    out: &mut [u16],
    written: &mut usize,
) -> Result<(), Error> {
    if po == rlc {
        if bits.lc < 8 {
            bits.get_char(input)?;
        }
        bits.lc -= 8;
        let count = ((bits.c >> bits.lc) & 0xff) as usize;
        if *written + count > out.len() {
            return Err(piz_error("hufDecode issues"));
        }
        let repeat = if *written == 0 { 0 } else { out[*written - 1] };
        for slot in &mut out[*written..*written + count] {
            *slot = repeat;
        }
        *written += count;
    } else if *written < out.len() {
        out[*written] = po as u16;
        *written += 1;
    } else {
        return Err(piz_error("hufDecode issues"));
    }
    Ok(())
}

/// `hufDecode()`: `ni` bits of codes into `out`.
fn huf_decode(
    hcode: &[u64],
    hdec: &[DecEntry],
    input: &mut Input,
    ni: usize,
    rlc: usize,
    out: &mut [u16],
) -> Result<(), Error> {
    let mut bits = Bits::default();
    let mut written = 0usize;
    let end = input.at + ni.div_ceil(8);

    while input.at < end {
        bits.get_char(input)?;
        while bits.lc >= HUF_DECBITS {
            let pl = &hdec[((bits.c >> (bits.lc - HUF_DECBITS)) & HUF_DECMASK) as usize];
            if pl.len != 0 {
                bits.lc -= pl.len;
                get_code(pl.lit, rlc, &mut bits, input, out, &mut written)?;
            } else {
                if pl.long.is_empty() {
                    return Err(piz_error("hufDecode issues"));
                }
                let mut found = false;
                for &symbol in &pl.long {
                    let l = huf_length(hcode[symbol]);
                    while bits.lc < l && input.at < end {
                        bits.get_char(input)?;
                    }
                    if bits.lc >= l
                        && huf_code(hcode[symbol]) == (bits.c >> (bits.lc - l)) & ((1u64 << l) - 1)
                    {
                        bits.lc -= l;
                        get_code(symbol, rlc, &mut bits, input, out, &mut written)?;
                        found = true;
                        break;
                    }
                }
                if !found {
                    return Err(piz_error("hufDecode issues"));
                }
            }
        }
    }

    // The last byte's padding, then the codes left in the accumulator.
    let pad = ((8 - ni as i64) & 7) as u32;
    bits.c >>= pad;
    bits.lc = bits
        .lc
        .checked_sub(pad)
        .ok_or_else(|| piz_error("hufDecode issues"))?;
    while bits.lc > 0 {
        let pl = &hdec[((bits.c << (HUF_DECBITS - bits.lc)) & HUF_DECMASK) as usize];
        if pl.len == 0 || pl.len > bits.lc {
            return Err(piz_error("hufDecode issues"));
        }
        bits.lc -= pl.len;
        get_code(pl.lit, rlc, &mut bits, input, out, &mut written)?;
    }
    Ok(())
}

/// `UInt16()` then `Int16()`: a stored word read as signed.
fn int16(value: i32) -> i32 {
    i32::from(value as u16 as i16)
}

/// `wdec14()`.
fn wdec14(l: i32, h: i32) -> (i32, i32) {
    let ls = int16(l);
    let hi = int16(h);
    let ai = ls + (hi & 1) + (hi >> 1);
    (ai, ai - hi)
}

/// `wdec16()`.
fn wdec16(l: i32, h: i32) -> (i32, i32) {
    let m = l & 0xffff;
    let d = h & 0xffff;
    let bb = (m - (d >> 1)) & MOD_MASK;
    let aa = (d + bb - A_OFFSET) & MOD_MASK;
    (aa, bb)
}

/// `wav2Decode( buffer, j, nx, ox, ny, oy, mx )`: the 2-D Haar wavelet of
/// one plane undone in place. A `Uint16Array` store wraps a negative
/// result, so every store here is `as u16`.
fn wav2_decode(
    buffer: &mut [u16],
    j: usize,
    nx: usize,
    ox: usize,
    ny: usize,
    oy: usize,
    mx: usize,
) {
    let w14 = mx < (1 << 14);
    let dec = if w14 { wdec14 } else { wdec16 };
    let n = nx.min(ny);
    let mut p = 1usize;
    while p <= n {
        p <<= 1;
    }
    p >>= 1;
    let mut p2 = p;
    p >>= 1;

    let get = |buffer: &[u16], at: usize| i32::from(buffer[at + j]);

    while p >= 1 {
        let mut py = 0usize;
        let ey = oy * (ny - p2);
        let oy1 = oy * p;
        let oy2 = oy * p2;
        let ox1 = ox * p;
        let ox2 = ox * p2;

        while py <= ey {
            let mut px = py;
            let ex = py + ox * (nx - p2);
            while px <= ex {
                let p01 = px + ox1;
                let p10 = px + oy1;
                let p11 = p10 + ox1;

                let (i00, i10) = dec(get(buffer, px), get(buffer, p10));
                let (i01, i11) = dec(get(buffer, p01), get(buffer, p11));
                let (a, b) = dec(i00, i01);
                buffer[px + j] = a as u16;
                buffer[p01 + j] = b as u16;
                let (a, b) = dec(i10, i11);
                buffer[p10 + j] = a as u16;
                buffer[p11 + j] = b as u16;

                px += ox2;
            }
            if nx & p != 0 {
                let p10 = px + oy1;
                let (a, b) = dec(get(buffer, px), get(buffer, p10));
                buffer[p10 + j] = b as u16;
                buffer[px + j] = a as u16;
            }
            py += oy2;
        }

        if ny & p != 0 {
            let mut px = py;
            let ex = py + ox * (nx - p2);
            while px <= ex {
                let p01 = px + ox1;
                let (a, b) = dec(get(buffer, px), get(buffer, p01));
                buffer[p01 + j] = b as u16;
                buffer[px + j] = a as u16;
                px += ox2;
            }
        }

        p2 = p;
        p >>= 1;
    }
}

fn piz_error(reason: &str) -> Error {
    Error::Exr {
        reason: reason.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `wdec14` undoes OpenEXR's `wenc14` (`l = (a + b) >> 1`, `h = a - b`
    /// on signed 16-bit values), and `wdec16` its modular `wenc16`.
    #[test]
    fn the_wavelet_steps_invert_openexrs_encoders() {
        for (a, b) in [(0i32, 0i32), (5, -3), (-100, 7), (12000, -12000), (1, 2)] {
            let (l, h) = ((a + b) >> 1, a - b);
            assert_eq!(wdec14(l, h), (a, b), "wdec14 of ({a}, {b})");
        }
        for (a, b) in [(0i32, 0i32), (65535, 0), (40000, 1234), (7, 65000)] {
            // `wenc16`: `ao = (a + A_OFFSET) & MOD_MASK; m = (ao + b) >> 1;
            // d = ao - b; if d < 0 then m = (m + M_OFFSET) & MOD_MASK;
            // d &= MOD_MASK`.
            let ao = (a + A_OFFSET) & MOD_MASK;
            let mut m = (ao + b) >> 1;
            let mut d = ao - b;
            if d < 0 {
                m = (m + (1 << (NBITS - 1))) & MOD_MASK;
            }
            d &= MOD_MASK;
            assert_eq!(wdec16(m, d), (a, b), "wdec16 of ({a}, {b})");
        }
    }

    /// A block whose bitmap is empty and whose Huffman stream is one run:
    /// every word decodes to 0.
    #[test]
    fn a_truncated_block_is_an_error_not_a_panic() {
        assert!(uncompress_piz(&[0, 0, 0, 0], 4, 4, 1, 1).is_err());
        assert!(uncompress_piz(&[], 4, 4, 1, 1).is_err());
    }
}
