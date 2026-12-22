//! zlib inflate exactly as in stb_image (`stbi__zbuf`): same error strings, same EOF padding quirks,
//! same output-buffer growth rules. `stbi_zlib_decode_*` public functions are thin wrappers.

use crate::convert::try_vec;
use crate::ctx::Reason;

const ZFAST_BITS: usize = 9;
const ZFAST_MASK: u32 = (1 << ZFAST_BITS) - 1;
const ZNSYMS: usize = 288;

/// Failure of a zlib step: `Some(msg)` sets the failure reason; `None` fails silently (as C does in a few places).
#[derive(Clone, Copy, Debug)]
pub(crate) struct ZFail(pub Option<&'static str>);

fn zerr<T>(msg: &'static str) -> Result<T, ZFail> {
    Err(ZFail(Some(msg)))
}

/// `stbi__zhuffman`. Tables persist between blocks (C reuses the struct, so stale `size`/`value`
/// entries of an earlier block stay visible); initial contents are zero (C: uninitialised stack).
struct ZHuffman {
    fast: [u16; 1 << ZFAST_BITS],
    firstcode: [u16; 16],
    maxcode: [i32; 17],
    firstsymbol: [u16; 16],
    size: [u8; ZNSYMS],
    value: [u16; ZNSYMS],
}

impl ZHuffman {
    fn new() -> Box<ZHuffman> {
        Box::new(ZHuffman {
            fast: [0; 1 << ZFAST_BITS],
            firstcode: [0; 16],
            maxcode: [0; 17],
            firstsymbol: [0; 16],
            size: [0; ZNSYMS],
            value: [0; ZNSYMS],
        })
    }

    /// `stbi__zbuild_huffman`
    fn build(&mut self, sizelist: &[u8], num: usize) -> Result<(), ZFail> {
        let mut next_code = [0i32; 16];
        let mut sizes = [0i32; 17];
        self.fast = [0; 1 << ZFAST_BITS];
        for &s in &sizelist[..num] {
            sizes[s as usize] += 1;
        }
        sizes[0] = 0;
        for (i, &sz) in sizes.iter().enumerate().take(16).skip(1) {
            if sz > (1 << i) {
                return zerr("bad sizes");
            }
        }
        let mut code: i32 = 0;
        let mut k: i32 = 0;
        for i in 1..16 {
            next_code[i] = code;
            self.firstcode[i] = code as u16;
            self.firstsymbol[i] = k as u16;
            code += sizes[i];
            if sizes[i] != 0 && code > (1 << i) {
                return zerr("bad codelengths");
            }
            self.maxcode[i] = code << (16 - i); // preshift for inner loop
            code <<= 1;
            k += sizes[i];
        }
        self.maxcode[16] = 0x10000; // sentinel
        for (i, &s) in sizelist[..num].iter().enumerate() {
            let s = s as usize;
            if s != 0 {
                let c = next_code[s] - self.firstcode[s] as i32 + self.firstsymbol[s] as i32;
                let fastv = ((s << 9) | i) as u16;
                self.size[c as usize] = s as u8;
                self.value[c as usize] = i as u16;
                if s <= ZFAST_BITS {
                    let mut j = bit_reverse(next_code[s] as u32, s as u32) as usize;
                    while j < (1 << ZFAST_BITS) {
                        self.fast[j] = fastv;
                        j += 1 << s;
                    }
                }
                next_code[s] += 1;
            }
        }
        Ok(())
    }
}

/// `stbi__bit_reverse(v, bits)` (only the low 16 bits of `v` matter)
#[inline]
fn bit_reverse(v: u32, bits: u32) -> u32 {
    (((v & 0xffff) as u16).reverse_bits() as u32) >> (16 - bits)
}

const ZLENGTH_BASE: [i32; 31] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258, 0, 0,
];
const ZLENGTH_EXTRA: [u32; 31] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0, 0, 0,
];
const ZDIST_BASE: [i32; 32] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577, 0, 0,
];
const ZDIST_EXTRA: [u32; 32] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13, 0, 0,
];

fn zdefault_length() -> [u8; ZNSYMS] {
    let mut t = [8u8; ZNSYMS];
    t[144..256].fill(9);
    t[256..280].fill(7);
    t
}

/// The bit reader part of `stbi__zbuf`.
struct Bits<'a> {
    input: &'a [u8],
    pos: usize,
    num_bits: i32,
    hit_zeof_once: bool,
    code_buffer: u32,
}

impl Bits<'_> {
    #[inline]
    fn zeof(&self) -> bool {
        self.pos >= self.input.len()
    }

    #[inline]
    fn zget8(&mut self) -> u8 {
        if self.zeof() {
            0
        } else {
            let b = self.input[self.pos];
            self.pos += 1;
            b
        }
    }

    fn fill_bits(&mut self) {
        loop {
            if self.code_buffer >= 1u32.wrapping_shl(self.num_bits as u32) {
                self.pos = self.input.len(); // treat this as EOF so we fail
                return;
            }
            self.code_buffer |= (self.zget8() as u32).wrapping_shl(self.num_bits as u32);
            self.num_bits += 8;
            if self.num_bits > 24 {
                break;
            }
        }
    }

    #[inline]
    fn zreceive(&mut self, n: u32) -> u32 {
        if self.num_bits < n as i32 {
            self.fill_bits();
        }
        let k = self.code_buffer & ((1u32 << n) - 1);
        self.code_buffer >>= n;
        self.num_bits -= n as i32;
        k
    }

    fn decode_slowpath(&mut self, z: &ZHuffman) -> i32 {
        // not resolved by fast table, so compute it the slow way; use jpeg approach, which requires MSbits at top
        let k = bit_reverse(self.code_buffer, 16) as i32;
        let mut s = ZFAST_BITS + 1;
        while k >= z.maxcode[s] {
            s += 1;
        }
        if s >= 16 {
            return -1; // invalid code!
        }
        let b = (k >> (16 - s)) - z.firstcode[s] as i32 + z.firstsymbol[s] as i32;
        if !(0..ZNSYMS as i32).contains(&b) {
            return -1; // some data was corrupt somewhere!
        }
        let b = b as usize;
        if z.size[b] as usize != s {
            return -1;
        }
        self.code_buffer >>= s;
        self.num_bits -= s as i32;
        z.value[b] as i32
    }

    /// `stbi__zhuffman_decode`
    #[inline]
    fn decode(&mut self, z: &ZHuffman) -> i32 {
        if self.num_bits < 16 {
            if self.zeof() {
                if !self.hit_zeof_once {
                    // first time we hit eof: insert 16 implicit zero bits; consuming any of them is caught later
                    self.hit_zeof_once = true;
                    self.num_bits += 16;
                } else {
                    return -1; // stream actually prematurely terminated
                }
            } else {
                self.fill_bits();
            }
        }
        let b = z.fast[(self.code_buffer & ZFAST_MASK) as usize] as i32;
        if b != 0 {
            let s = b >> 9;
            self.code_buffer >>= s;
            self.num_bits -= s;
            return b & 511;
        }
        self.decode_slowpath(z)
    }
}

/// `stbi__zbuf`
pub(crate) struct Zbuf<'a> {
    bits: Bits<'a>,
    /// decoded bytes; `out.len()` is the C `zout - zout_start`
    pub out: Vec<u8>,
    /// C `zout_end - zout_start`
    limit: usize,
    expandable: bool,
    z_length: Box<ZHuffman>,
    z_distance: Box<ZHuffman>,
}

impl<'a> Zbuf<'a> {
    /// `out` is the (already allocated, empty) output vector; `olen` is the initial `zout_end - zout_start`.
    pub fn new(input: &'a [u8], out: Vec<u8>, olen: usize, expandable: bool) -> Zbuf<'a> {
        Zbuf {
            bits: Bits {
                input,
                pos: 0,
                num_bits: 0,
                hit_zeof_once: false,
                code_buffer: 0,
            },
            out,
            limit: olen,
            expandable,
            z_length: ZHuffman::new(),
            z_distance: ZHuffman::new(),
        }
    }

    /// `stbi__zexpand`: make room for `n` more bytes
    fn zexpand(&mut self, n: usize) -> Result<(), ZFail> {
        if !self.expandable {
            return zerr("output buffer limit");
        }
        let cur = self.out.len() as u32;
        let mut limit = self.limit as u32;
        let n32 = n as u32;
        if u32::MAX - cur < n32 {
            return zerr("outofmem");
        }
        if limit == 0 {
            // C loops forever here (`limit *= 2` stays 0): deliberate fix, start from 1.
            limit = 1;
        }
        while cur.wrapping_add(n32) > limit {
            if limit > u32::MAX / 2 {
                return zerr("outofmem");
            }
            limit *= 2;
        }
        let extra = (limit as usize).saturating_sub(self.out.len());
        if self.out.try_reserve_exact(extra).is_err() {
            return zerr("outofmem");
        }
        self.limit = limit as usize;
        Ok(())
    }

    /// `stbi__parse_huffman_block`
    fn parse_huffman_block(&mut self) -> Result<(), ZFail> {
        loop {
            let mut z = self.bits.decode(&self.z_length);
            if z < 256 {
                if z < 0 {
                    return zerr("bad huffman code");
                }
                if self.out.len() >= self.limit {
                    self.zexpand(1)?;
                }
                self.out.push(z as u8);
            } else {
                if z == 256 {
                    if self.bits.hit_zeof_once && self.bits.num_bits < 16 {
                        // consumed some of the 16 padding bits: the stream read past its end
                        return zerr("unexpected end");
                    }
                    return Ok(());
                }
                if z >= 286 {
                    return zerr("bad huffman code"); // length codes 286 and 287 must not appear
                }
                z -= 257;
                let mut len = ZLENGTH_BASE[z as usize];
                if ZLENGTH_EXTRA[z as usize] != 0 {
                    len += self.bits.zreceive(ZLENGTH_EXTRA[z as usize]) as i32;
                }
                z = self.bits.decode(&self.z_distance);
                if !(0..30).contains(&z) {
                    return zerr("bad huffman code"); // distance codes 30 and 31 must not appear
                }
                let mut dist = ZDIST_BASE[z as usize];
                if ZDIST_EXTRA[z as usize] != 0 {
                    dist += self.bits.zreceive(ZDIST_EXTRA[z as usize]) as i32;
                }
                let (len, dist) = (len as usize, dist as usize);
                if self.out.len() < dist {
                    return zerr("bad dist");
                }
                if len > self.limit - self.out.len() {
                    self.zexpand(len)?;
                }
                let start = self.out.len() - dist;
                if dist == 1 {
                    let v = self.out[start];
                    let n = self.out.len() + len;
                    self.out.resize(n, v); // run of one byte; common in images
                } else if dist >= len {
                    self.out.extend_from_within(start..start + len);
                } else {
                    for i in 0..len {
                        let b = self.out[start + i];
                        self.out.push(b);
                    }
                }
            }
        }
    }

    /// `stbi__compute_huffman_codes`
    fn compute_huffman_codes(&mut self) -> Result<(), ZFail> {
        const LENGTH_DEZIGZAG: [u8; 19] = [
            16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
        ];
        let mut z_codelength = ZHuffman::new();
        let mut lencodes = [0u8; 286 + 32 + 137]; // padding for maximum single op
        let mut codelength_sizes = [0u8; 19];
        let hlit = self.bits.zreceive(5) as usize + 257;
        let hdist = self.bits.zreceive(5) as usize + 1;
        let hclen = self.bits.zreceive(4) as usize + 4;
        let ntot = hlit + hdist;
        for &dz in &LENGTH_DEZIGZAG[..hclen] {
            codelength_sizes[dz as usize] = self.bits.zreceive(3) as u8;
        }
        z_codelength.build(&codelength_sizes, 19)?;
        let mut n = 0usize;
        while n < ntot {
            let mut c = self.bits.decode(&z_codelength);
            if !(0..19).contains(&c) {
                return zerr("bad codelengths");
            }
            if c < 16 {
                lencodes[n] = c as u8;
                n += 1;
            } else {
                let mut fill = 0u8;
                if c == 16 {
                    c = self.bits.zreceive(2) as i32 + 3;
                    if n == 0 {
                        return zerr("bad codelengths");
                    }
                    fill = lencodes[n - 1];
                } else if c == 17 {
                    c = self.bits.zreceive(3) as i32 + 3;
                } else {
                    c = self.bits.zreceive(7) as i32 + 11; // c == 18
                }
                let c = c as usize;
                if ntot - n < c {
                    return zerr("bad codelengths");
                }
                lencodes[n..n + c].fill(fill);
                n += c;
            }
        }
        if n != ntot {
            return zerr("bad codelengths");
        }
        self.z_length.build(&lencodes, hlit)?;
        self.z_distance.build(&lencodes[hlit..], hdist)?;
        Ok(())
    }

    /// `stbi__parse_uncompressed_block`
    fn parse_uncompressed_block(&mut self) -> Result<(), ZFail> {
        let mut header = [0u8; 8];
        let b = &mut self.bits;
        if b.num_bits & 7 != 0 {
            b.zreceive((b.num_bits & 7) as u32); // discard
        }
        // drain the bit-packed data into header
        let mut k = 0usize;
        while b.num_bits > 0 {
            if k < header.len() {
                header[k] = (b.code_buffer & 255) as u8;
            }
            k += 1;
            b.code_buffer >>= 8;
            b.num_bits -= 8;
        }
        if b.num_bits < 0 {
            return zerr("zlib corrupt");
        }
        // now fill header the normal way
        while k < 4 {
            header[k] = b.zget8();
            k += 1;
        }
        let len = header[1] as usize * 256 + header[0] as usize;
        let nlen = header[3] as usize * 256 + header[2] as usize;
        if nlen != (len ^ 0xffff) {
            return zerr("zlib corrupt");
        }
        if b.pos + len > b.input.len() {
            return zerr("read past buffer");
        }
        if self.out.len() + len > self.limit {
            self.zexpand(len)?;
        }
        let b = &mut self.bits;
        self.out.extend_from_slice(&b.input[b.pos..b.pos + len]);
        b.pos += len;
        Ok(())
    }

    /// `stbi__parse_zlib_header`
    fn parse_zlib_header(&mut self) -> Result<(), ZFail> {
        let b = &mut self.bits;
        let cmf = b.zget8() as i32;
        let cm = cmf & 15;
        let flg = b.zget8() as i32;
        if b.zeof() {
            return zerr("bad zlib header");
        }
        if (cmf * 256 + flg) % 31 != 0 {
            return zerr("bad zlib header");
        }
        if flg & 32 != 0 {
            return zerr("no preset dict");
        }
        if cm != 8 {
            return zerr("bad compression");
        }
        Ok(())
    }

    /// `stbi__parse_zlib`
    pub fn parse_zlib(&mut self, parse_header: bool) -> Result<(), ZFail> {
        if parse_header {
            self.parse_zlib_header()?;
        }
        self.bits.num_bits = 0;
        self.bits.code_buffer = 0;
        self.bits.hit_zeof_once = false;
        loop {
            let fin = self.bits.zreceive(1);
            let ty = self.bits.zreceive(2);
            if ty == 0 {
                self.parse_uncompressed_block()?;
            } else if ty == 3 {
                return Err(ZFail(None));
            } else {
                if ty == 1 {
                    // use fixed code lengths
                    self.z_length.build(&zdefault_length(), ZNSYMS)?;
                    self.z_distance.build(&[5u8; 32], 32)?;
                } else {
                    self.compute_huffman_codes()?;
                }
                self.parse_huffman_block()?;
            }
            if fin != 0 {
                return Ok(());
            }
        }
    }
}

fn record(reason: &mut Option<Reason>, f: ZFail) {
    if let Some(m) = f.0 {
        *reason = Some(Reason::Msg(m));
    }
}

/// `stbi_zlib_decode_malloc_guesssize_headerflag` (also the base of the other `_malloc` variants).
/// `initial_size` is the C `int`; negative means a failed (huge) malloc. Records the failure reason in `reason`.
pub fn zlib_decode_malloc_guesssize_headerflag(
    input: &[u8],
    initial_size: i32,
    parse_header: bool,
    reason: &mut Option<Reason>,
) -> Option<Vec<u8>> {
    if initial_size < 0 {
        return None;
    }
    let out = try_vec::<u8>(initial_size as usize)?;
    let mut a = Zbuf::new(input, out, initial_size as usize, true);
    match a.parse_zlib(parse_header) {
        Ok(()) => Some(a.out),
        Err(f) => {
            record(reason, f);
            None
        }
    }
}

/// `stbi_zlib_decode_buffer` / `stbi_zlib_decode_noheader_buffer`: decode into a caller buffer of `olen` bytes.
/// Returns the bytes produced (valid even after a failure, as C writes sequentially) and the success flag.
pub fn zlib_decode_buffer(
    input: &[u8],
    olen: usize,
    parse_header: bool,
    reason: &mut Option<Reason>,
) -> (Vec<u8>, bool) {
    let mut a = Zbuf::new(input, Vec::new(), olen, false);
    match a.parse_zlib(parse_header) {
        Ok(()) => (a.out, true),
        Err(f) => {
            record(reason, f);
            (a.out, false)
        }
    }
}
