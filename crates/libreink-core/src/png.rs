//! Minimal 8-bit grayscale PNG encoder + base64, no dependencies.
//!
//! The zlib stream inside the PNG is REAL deflate now: fixed-Huffman
//! blocks with a greedy single-slot-hash LZ77 matcher. It once used
//! STORED blocks ("compression buys nothing over a local pipe") — wrong
//! the moment pi began keeping every page image in its session history
//! and uploading it to model APIs: a mostly-white 702x936 page is ~660KB
//! stored but ~20-40KB deflated. That factor is the difference between a
//! session file that OOMs node at 400MB and one that stays trim, and
//! between a pause upload that crawls and one that's instant.

fn crc32(data: &[u8]) -> u32 {
    let mut c: u32 = !0;
    for &b in data {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in data {
        a = (a + byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn chunk(out: &mut Vec<u8>, tag: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(tag);
    out.extend_from_slice(data);
    let mut crc_input = tag.to_vec();
    crc_input.extend_from_slice(data);
    out.extend_from_slice(&crc32(&crc_input).to_be_bytes());
}

/* ---- deflate (fixed Huffman + greedy LZ77) -------------------------------- */

struct BitW {
    out: Vec<u8>,
    acc: u32,
    n: u32,
}

impl BitW {
    fn new() -> BitW {
        BitW { out: Vec::new(), acc: 0, n: 0 }
    }
    /// Push `len` bits, LSB-first (extra-bits fields).
    fn bits(&mut self, v: u32, len: u32) {
        self.acc |= v << self.n;
        self.n += len;
        while self.n >= 8 {
            self.out.push((self.acc & 0xFF) as u8);
            self.acc >>= 8;
            self.n -= 8;
        }
    }
    /// Push a Huffman code (deflate stores them MSB-first).
    fn code(&mut self, c: u32, len: u32) {
        let mut r = 0u32;
        for i in 0..len {
            r |= ((c >> i) & 1) << (len - 1 - i);
        }
        self.bits(r, len);
    }
    fn finish(mut self) -> Vec<u8> {
        if self.n > 0 {
            self.out.push((self.acc & 0xFF) as u8);
        }
        self.out
    }
}

fn lit(bw: &mut BitW, b: u8) {
    let b = b as u32;
    if b < 144 {
        bw.code(0x30 + b, 8);
    } else {
        bw.code(0x190 + b - 144, 9);
    }
}

const LEN_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115,
    131, 163, 195, 227, 258,
];
const LEN_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12,
    13, 13,
];

fn emit_match(bw: &mut BitW, len: u32, dist: u32) {
    let li = LEN_BASE.iter().rposition(|&b| b as u32 <= len).unwrap();
    let sym = 257 + li as u32;
    if sym < 280 {
        bw.code(sym - 256, 7);
    } else {
        bw.code(0xC0 + sym - 280, 8);
    }
    bw.bits(len - LEN_BASE[li] as u32, LEN_EXTRA[li] as u32);
    let di = DIST_BASE.iter().rposition(|&b| b as u32 <= dist).unwrap();
    bw.code(di as u32, 5);
    bw.bits(dist - DIST_BASE[di] as u32, DIST_EXTRA[di] as u32);
}

/// One fixed-Huffman deflate block over `raw`: greedy LZ77 with a
/// single-slot hash on 3-byte prefixes (blank paper collapses into
/// distance-1 runs of 258, ink compresses respectably).
fn deflate_fixed(raw: &[u8]) -> Vec<u8> {
    let mut bw = BitW::new();
    bw.bits(1, 1); /* BFINAL */
    bw.bits(1, 2); /* BTYPE = fixed Huffman */
    let mut head = vec![usize::MAX; 1 << 15];
    let hash = |a: u8, b: u8, c: u8| {
        ((a as usize) << 7 ^ (b as usize) << 3 ^ (c as usize)) & 0x7FFF
    };
    let n = raw.len();
    let mut i = 0usize;
    while i < n {
        if i + 3 <= n {
            let h = hash(raw[i], raw[i + 1], raw[i + 2]);
            let cand = head[h];
            head[h] = i;
            if cand != usize::MAX && i - cand <= 32768 {
                let mut l = 0usize;
                let max = (n - i).min(258);
                while l < max && raw[cand + l] == raw[i + l] {
                    l += 1;
                }
                if l >= 3 {
                    emit_match(&mut bw, l as u32, (i - cand) as u32);
                    /* seed the table sparsely inside the match — plenty
                     * for page images, and it keeps the encoder fast */
                    let step = if l > 16 { 7 } else { 1 };
                    let mut j = i + 1;
                    while j + 3 <= n && j < i + l {
                        head[hash(raw[j], raw[j + 1], raw[j + 2])] = j;
                        j += step;
                    }
                    i += l;
                    continue;
                }
            }
        }
        lit(&mut bw, raw[i]);
        i += 1;
    }
    bw.code(0, 7); /* end of block */
    bw.finish()
}

/// `gray` is row-major, w*h bytes, 0 = black.
pub fn encode_gray(w: u32, h: u32, gray: &[u8]) -> Vec<u8> {
    /* raw scanlines: each row prefixed with filter byte 0 (None) */
    let mut raw = Vec::with_capacity((w as usize + 1) * h as usize);
    for row in gray.chunks_exact(w as usize) {
        raw.push(0);
        raw.extend_from_slice(row);
    }

    /* zlib: header, real deflate, adler32 */
    let mut z = vec![0x78, 0x01];
    z.extend_from_slice(&deflate_fixed(&raw));
    z.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 0, 0, 0, 0]); /* 8-bit grayscale */

    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    chunk(&mut png, b"IHDR", &ihdr);
    chunk(&mut png, b"IDAT", &z);
    chunk(&mut png, b"IEND", &[]);
    png
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let b = [c[0], *c.get(1).unwrap_or(&0), *c.get(2).unwrap_or(&0)];
        let n = u32::from_be_bytes([0, b[0], b[1], b[2]]);
        out.push(B64[(n >> 18 & 63) as usize] as char);
        out.push(B64[(n >> 12 & 63) as usize] as char);
        out.push(if c.len() > 1 { B64[(n >> 6 & 63) as usize] as char } else { '=' });
        out.push(if c.len() > 2 { B64[(n & 63) as usize] as char } else { '=' });
    }
    out
}

/// Decode standard base64 (ignores whitespace, stops at padding). Used to
/// reload stored handwriting from the local history file.
pub fn base64_decode(s: &str) -> Vec<u8> {
    let mut inv = [255u8; 256];
    for (i, &c) in B64.iter().enumerate() {
        inv[c as usize] = i as u8;
    }
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    let (mut buf, mut bits) = (0u32, 0u32);
    for &c in s.as_bytes() {
        if c == b'=' {
            break;
        }
        let v = inv[c as usize];
        if v == 255 {
            continue; /* skip newlines / stray chars */
        }
        buf = (buf << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    out
}
