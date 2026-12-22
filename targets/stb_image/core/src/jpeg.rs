//! JPEG: marker/header parsing (used by `stbi__jpeg_test`, `stbi__jpeg_info` and the loader).

use crate::convert::{
    addints_valid, compute_y, mad2sizes_valid, mad3sizes_valid, mul2shorts_valid, try_vec,
};
use crate::ctx::{Ctx, Failed, Res};
use crate::png::Scan;
use crate::Samples;

pub(crate) const FAST_BITS: usize = 9;

pub(crate) const DEZIGZAG: [u8; 64 + 15] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20,
    13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59,
    52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
    // let corrupt input sample past end
    63, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63,
];

/// `stbi__huffman`
#[derive(Clone, Copy)]
pub(crate) struct Huffman {
    pub fast: [u8; 1 << FAST_BITS],
    pub code: [u16; 256],
    pub values: [u8; 256],
    pub size: [u8; 257],
    pub maxcode: [u32; 18],
    pub delta: [i32; 17],
}

impl Huffman {
    fn new() -> Huffman {
        Huffman {
            fast: [0; 1 << FAST_BITS],
            code: [0; 256],
            values: [0; 256],
            size: [0; 257],
            maxcode: [0; 18],
            delta: [0; 17],
        }
    }

    /// `stbi__build_huffman`
    pub fn build(&mut self, ctx: &mut Ctx, count: &[i32; 16]) -> Res<()> {
        let mut k = 0usize;
        // build size list for each symbol (from JPEG spec)
        for (i, &c) in count.iter().enumerate() {
            for _ in 0..c {
                self.size[k] = (i + 1) as u8;
                k += 1;
                if k >= 257 {
                    return ctx.fail("bad size list");
                }
            }
        }
        self.size[k] = 0;
        // compute actual symbols (from jpeg spec)
        let mut code: u32 = 0;
        k = 0;
        for j in 1..=16usize {
            // compute delta to add to code to compute symbol id
            self.delta[j] = (k as u32).wrapping_sub(code) as i32;
            if self.size[k] as usize == j {
                while self.size[k] as usize == j {
                    self.code[k] = code as u16;
                    k += 1;
                    code = code.wrapping_add(1);
                }
                if code.wrapping_sub(1) >= (1u32 << j) {
                    return ctx.fail("bad code lengths");
                }
            }
            // compute largest code + 1 for this size, preshifted as needed later
            self.maxcode[j] = code << (16 - j);
            code <<= 1;
        }
        self.maxcode[17] = 0xffff_ffff;
        // build non-spec acceleration table; 255 is flag for not-accelerated
        self.fast = [255; 1 << FAST_BITS];
        for i in 0..k {
            let s = self.size[i] as usize;
            if s <= FAST_BITS {
                let c = (self.code[i] as usize) << (FAST_BITS - s);
                let m = 1usize << (FAST_BITS - s);
                for j in 0..m {
                    self.fast[c + j] = i as u8;
                }
            }
        }
        Ok(())
    }

    /// `stbi__build_fast_ac`
    pub fn build_fast_ac(&self, fast_ac: &mut [i16; 1 << FAST_BITS]) {
        for (i, fa) in fast_ac.iter_mut().enumerate() {
            let fast = self.fast[i];
            *fa = 0;
            if fast < 255 {
                let rs = self.values[fast as usize] as i32;
                let run = (rs >> 4) & 15;
                let magbits = rs & 15;
                let len = self.size[fast as usize] as i32;
                if magbits != 0 && len + magbits <= FAST_BITS as i32 {
                    // magnitude code followed by receive_extend code
                    let mut k = (((i as i32) << len) & ((1 << FAST_BITS) - 1))
                        >> (FAST_BITS as i32 - magbits);
                    let m = 1 << (magbits - 1);
                    if k < m {
                        k = k.wrapping_add(((!0u32) << magbits).wrapping_add(1) as i32);
                    }
                    // if the result is small enough, we can fit it in fast_ac table
                    if (-128..=127).contains(&k) {
                        *fa = ((k * 256) + (run * 16) + (len + magbits)) as i16;
                    }
                }
            }
        }
    }
}

/// One image component of the frame header (fields beyond the header scan are used by the loader).
#[derive(Clone, Default)]
pub(crate) struct Comp {
    pub id: i32,
    pub h: i32,
    pub v: i32,
    pub tq: i32,
    pub hd: i32,
    pub ha: i32,
    pub dc_pred: i32,
    pub x: i32,
    pub y: i32,
    pub w2: i32,
    pub h2: i32,
    /// decoded 8-bit samples, `w2 * h2` (C: `data`, zero-filled here instead of uninitialised)
    pub data: Vec<u8>,
    /// progressive coefficients, `w2 * h2` shorts
    pub coeff: Vec<i16>,
    pub coeff_w: i32,
    pub linebuf: Vec<u8>,
}

/// `stbi__jpeg` (header-level state; decode state is added with the loader)
pub(crate) struct Jpeg {
    pub huff_dc: [Huffman; 4],
    pub huff_ac: [Huffman; 4],
    pub dequant: [[u16; 64]; 4],
    pub fast_ac: [[i16; 1 << FAST_BITS]; 4],
    pub img_comp: [Comp; 4],
    pub marker: u8,
    pub progressive: bool,
    pub jfif: bool,
    pub app14_color_transform: i32,
    pub rgb: i32,
    pub restart_interval: i32,
    // entropy decoder state
    pub code_buffer: u32,
    pub code_bits: i32,
    pub nomore: bool,
    pub scan_n: i32,
    pub order: [usize; 4],
    pub todo: i32,
    pub spec_start: i32,
    pub spec_end: i32,
    pub succ_high: i32,
    pub succ_low: i32,
    pub eob_run: i32,
    pub img_h_max: i32,
    pub img_v_max: i32,
    pub img_mcu_x: i32,
    pub img_mcu_y: i32,
}

pub(crate) const MARKER_NONE: u8 = 0xff;

impl Jpeg {
    pub fn new() -> Box<Jpeg> {
        Box::new(Jpeg {
            huff_dc: [Huffman::new(); 4],
            huff_ac: [Huffman::new(); 4],
            dequant: [[0; 64]; 4],
            fast_ac: [[0; 1 << FAST_BITS]; 4],
            img_comp: Default::default(),
            marker: MARKER_NONE,
            progressive: false,
            jfif: false,
            app14_color_transform: -1,
            rgb: 0,
            restart_interval: 0,
            code_buffer: 0,
            code_bits: 0,
            nomore: false,
            scan_n: 0,
            order: [0; 4],
            todo: 0,
            spec_start: 0,
            spec_end: 0,
            succ_high: 0,
            succ_low: 0,
            eob_run: 0,
            img_h_max: 0,
            img_v_max: 0,
            img_mcu_x: 0,
            img_mcu_y: 0,
        })
    }

    /// `stbi__get_marker`
    pub fn get_marker(&mut self, ctx: &mut Ctx) -> u8 {
        if self.marker != MARKER_NONE {
            let x = self.marker;
            self.marker = MARKER_NONE;
            return x;
        }
        let mut x = ctx.get8();
        if x != 0xff {
            return MARKER_NONE;
        }
        while x == 0xff {
            x = ctx.get8(); // consume repeated 0xff fill bytes
        }
        x
    }

    /// `stbi__process_marker`
    pub fn process_marker(&mut self, ctx: &mut Ctx, m: u8) -> Res<()> {
        match m {
            MARKER_NONE => return ctx.fail("expected marker"),
            0xDD => {
                // DRI - specify restart interval
                if ctx.get16be() != 4 {
                    return ctx.fail("bad DRI len");
                }
                self.restart_interval = ctx.get16be();
                return Ok(());
            }
            0xDB => {
                // DQT - define quantization table
                let mut l = ctx.get16be() - 2;
                while l > 0 {
                    let q = ctx.get8() as i32;
                    let p = q >> 4;
                    let sixteen = p != 0;
                    let t = (q & 15) as usize;
                    if p != 0 && p != 1 {
                        return ctx.fail("bad DQT type");
                    }
                    if t > 3 {
                        return ctx.fail("bad DQT table");
                    }
                    for &z in DEZIGZAG.iter().take(64) {
                        let v = if sixteen {
                            ctx.get16be()
                        } else {
                            ctx.get8() as i32
                        };
                        self.dequant[t][z as usize] = v as u16;
                    }
                    l -= if sixteen { 129 } else { 65 };
                }
                return if l == 0 { Ok(()) } else { Err(Failed) };
            }
            0xC4 => {
                // DHT - define huffman table
                let mut l = ctx.get16be() - 2;
                while l > 0 {
                    let mut sizes = [0i32; 16];
                    let mut n = 0i32;
                    let q = ctx.get8() as i32;
                    let tc = q >> 4;
                    let th = (q & 15) as usize;
                    if tc > 1 || th > 3 {
                        return ctx.fail("bad DHT header");
                    }
                    for s in sizes.iter_mut() {
                        *s = ctx.get8() as i32;
                        n += *s;
                    }
                    if n > 256 {
                        return ctx.fail("bad DHT header"); // Loop over i < n would write past end of values!
                    }
                    l -= 17;
                    let h = if tc == 0 {
                        &mut self.huff_dc[th]
                    } else {
                        &mut self.huff_ac[th]
                    };
                    h.build(ctx, &sizes)?;
                    for i in 0..n as usize {
                        h.values[i] = ctx.get8();
                    }
                    if tc != 0 {
                        let h = self.huff_ac[th];
                        h.build_fast_ac(&mut self.fast_ac[th]);
                    }
                    l -= n;
                }
                return if l == 0 { Ok(()) } else { Err(Failed) };
            }
            _ => {}
        }
        // check for comment block or APP blocks
        if (0xE0..=0xEF).contains(&m) || m == 0xFE {
            let mut l = ctx.get16be();
            if l < 2 {
                return if m == 0xFE {
                    ctx.fail("bad COM len")
                } else {
                    ctx.fail("bad APP len")
                };
            }
            l -= 2;
            if m == 0xE0 && l >= 5 {
                // JFIF APP0 segment
                const TAG: [u8; 5] = *b"JFIF\0";
                let mut ok = true;
                for &t in &TAG {
                    if ctx.get8() != t {
                        ok = false;
                    }
                }
                l -= 5;
                if ok {
                    self.jfif = true;
                }
            } else if m == 0xEE && l >= 12 {
                // Adobe APP14 segment
                const TAG: [u8; 6] = *b"Adobe\0";
                let mut ok = true;
                for &t in &TAG {
                    if ctx.get8() != t {
                        ok = false;
                    }
                }
                l -= 6;
                if ok {
                    ctx.get8(); // version
                    ctx.get16be(); // flags0
                    ctx.get16be(); // flags1
                    self.app14_color_transform = ctx.get8() as i32; // color transform
                    l -= 6;
                }
            }
            ctx.skip(l);
            return Ok(());
        }
        ctx.fail("unknown marker")
    }

    /// `stbi__process_frame_header` (header/type scans; the loader's allocation part is added with the loader)
    pub fn process_frame_header(&mut self, ctx: &mut Ctx, scan: Scan) -> Res<()> {
        let lf = ctx.get16be();
        if lf < 11 {
            return ctx.fail("bad SOF len");
        }
        let p = ctx.get8();
        if p != 8 {
            return ctx.fail("only 8-bit");
        }
        ctx.img_y = ctx.get16be() as u32;
        if ctx.img_y == 0 {
            return ctx.fail("no header height");
        }
        ctx.img_x = ctx.get16be() as u32;
        if ctx.img_x == 0 {
            return ctx.fail("0 width");
        }
        if ctx.img_y > crate::MAX_DIMENSIONS {
            return ctx.fail("too large");
        }
        if ctx.img_x > crate::MAX_DIMENSIONS {
            return ctx.fail("too large");
        }
        let c = ctx.get8() as i32;
        if c != 3 && c != 1 && c != 4 {
            return ctx.fail("bad component count");
        }
        ctx.img_n = c;
        if lf != 8 + 3 * ctx.img_n {
            return ctx.fail("bad SOF len");
        }
        self.rgb = 0;
        for i in 0..ctx.img_n as usize {
            const RGB: [u8; 3] = *b"RGB";
            self.img_comp[i].id = ctx.get8() as i32;
            if ctx.img_n == 3 && RGB.get(i).is_some_and(|&c| self.img_comp[i].id == c as i32) {
                self.rgb += 1;
            }
            let q = ctx.get8() as i32;
            self.img_comp[i].h = q >> 4;
            if self.img_comp[i].h == 0 || self.img_comp[i].h > 4 {
                return ctx.fail("bad H");
            }
            self.img_comp[i].v = q & 15;
            if self.img_comp[i].v == 0 || self.img_comp[i].v > 4 {
                return ctx.fail("bad V");
            }
            self.img_comp[i].tq = ctx.get8() as i32;
            if self.img_comp[i].tq > 3 {
                return ctx.fail("bad TQ");
            }
        }
        if scan != Scan::Load {
            return Ok(());
        }
        if !mad3sizes_valid(ctx.img_x as i32, ctx.img_y as i32, ctx.img_n, 0) {
            return ctx.fail("too large");
        }
        let n = ctx.img_n as usize;
        let (mut h_max, mut v_max) = (1, 1);
        for c in &self.img_comp[..n] {
            h_max = h_max.max(c.h);
            v_max = v_max.max(c.v);
        }
        // check that plane subsampling factors are integer ratios; our resamplers can't deal with fractional ratios
        for c in &self.img_comp[..n] {
            if h_max % c.h != 0 {
                return ctx.fail("bad H");
            }
            if v_max % c.v != 0 {
                return ctx.fail("bad V");
            }
        }
        // compute interleaved mcu info
        self.img_h_max = h_max;
        self.img_v_max = v_max;
        let (mcu_w, mcu_h) = (h_max * 8, v_max * 8);
        self.img_mcu_x = ((ctx.img_x as i32) + mcu_w - 1) / mcu_w;
        self.img_mcu_y = ((ctx.img_y as i32) + mcu_h - 1) / mcu_h;
        for i in 0..n {
            let (img_x, img_y) = (ctx.img_x as i32, ctx.img_y as i32);
            let (mcu_x, mcu_y) = (self.img_mcu_x, self.img_mcu_y);
            let progressive = self.progressive;
            let c = &mut self.img_comp[i];
            // number of effective pixels (e.g. for non-interleaved MCU)
            c.x = (img_x * c.h + h_max - 1) / h_max;
            c.y = (img_y * c.v + v_max - 1) / v_max;
            // enough memory for the oversized data of interleaved MCUs; discarded at colorspace conversion
            c.w2 = mcu_x * c.h * 8;
            c.h2 = mcu_y * c.v * 8;
            c.coeff = Vec::new();
            c.linebuf = Vec::new();
            // stbi__malloc_mad2(w2, h2, 15)
            if !mad2sizes_valid(c.w2, c.h2, 15)
                || try_vec::<u8>(c.w2 as usize * c.h2 as usize + 15).is_none()
            {
                return ctx.fail("outofmem");
            }
            c.data = vec![0u8; c.w2 as usize * c.h2 as usize];
            if progressive {
                // w2, h2 are multiples of 8 (see above)
                c.coeff_w = c.w2 / 8;
                // stbi__malloc_mad3(w2, h2, sizeof(short), 15)
                if !mad3sizes_valid(c.w2, c.h2, 2, 15)
                    || try_vec::<u8>(c.w2 as usize * c.h2 as usize * 2 + 15).is_none()
                {
                    return ctx.fail("outofmem");
                }
                c.coeff = vec![0i16; c.w2 as usize * c.h2 as usize];
            }
        }
        Ok(())
    }

    /// `stbi__decode_jpeg_header`
    pub fn decode_header(&mut self, ctx: &mut Ctx, scan: Scan) -> Res<()> {
        self.jfif = false;
        self.app14_color_transform = -1; // valid values are 0,1,2
        self.marker = MARKER_NONE; // initialize cached marker to empty
        let m = self.get_marker(ctx);
        if m != 0xd8 {
            return ctx.fail("no SOI");
        }
        if scan == Scan::Type {
            return Ok(());
        }
        let mut m = self.get_marker(ctx);
        while !matches!(m, 0xc0..=0xc2) {
            self.process_marker(ctx, m)?;
            m = self.get_marker(ctx);
            while m == MARKER_NONE {
                // some files have extra padding after their blocks, so ok, we'll scan
                if ctx.at_eof() {
                    return ctx.fail("no SOF");
                }
                m = self.get_marker(ctx);
            }
        }
        self.progressive = m == 0xc2;
        self.process_frame_header(ctx, scan)
    }
}

const BMASK: [u32; 17] = [
    0, 1, 3, 7, 15, 31, 63, 127, 255, 511, 1023, 2047, 4095, 8191, 16383, 32767, 65535,
];
const JBIAS: [i32; 16] = [
    0, -1, -3, -7, -15, -31, -63, -127, -255, -511, -1023, -2047, -4095, -8191, -16383, -32767,
];

#[inline]
fn is_restart(m: u8) -> bool {
    (0xd0..=0xd7).contains(&m)
}

impl Jpeg {
    /// `stbi__grow_buffer_unsafe`
    fn grow_buffer(&mut self, ctx: &mut Ctx) {
        loop {
            let b = if self.nomore { 0 } else { ctx.get8() as u32 };
            if b == 0xff {
                let mut c = ctx.get8();
                while c == 0xff {
                    c = ctx.get8(); // consume fill bytes
                }
                if c != 0 {
                    self.marker = c;
                    self.nomore = true;
                    return;
                }
            }
            // (C: `b << (24 - code_bits)`; the shift count is always in 0..=24 here)
            self.code_buffer |= b.wrapping_shl((24 - self.code_bits) as u32);
            self.code_bits += 8;
            if self.code_bits > 24 {
                break;
            }
        }
    }

    fn table(&self, ac: bool, idx: usize) -> &Huffman {
        if ac {
            &self.huff_ac[idx]
        } else {
            &self.huff_dc[idx]
        }
    }

    /// `stbi__jpeg_huff_decode`. (The C `STBI_ASSERT` that re-derives the code from the symbol id is not
    /// reproduced: it only fires on inconsistent tables, and the Rust returns the same value the C does when
    /// built without assertions.)
    fn huff_decode(&mut self, ctx: &mut Ctx, ac: bool, idx: usize) -> i32 {
        if self.code_bits < 16 {
            self.grow_buffer(ctx);
        }
        // look at the top FAST_BITS and determine what symbol ID it is, if the code is <= FAST_BITS
        let c = ((self.code_buffer >> (32 - FAST_BITS)) & ((1 << FAST_BITS) - 1)) as usize;
        let h = self.table(ac, idx);
        let k = h.fast[c] as usize;
        if k < 255 {
            let sz = h.size[k] as i32;
            let v = h.values[k] as i32;
            if sz > self.code_bits {
                return -1;
            }
            self.code_buffer <<= sz;
            self.code_bits -= sz;
            return v;
        }
        // naive test is to shift the code_buffer down so k bits are valid, then test against maxcode
        let temp = self.code_buffer >> 16;
        let mut k = FAST_BITS + 1;
        while temp >= h.maxcode[k] {
            k += 1;
        }
        if k == 17 {
            // error! code not found
            self.code_bits -= 16;
            return -1;
        }
        if k as i32 > self.code_bits {
            return -1;
        }
        // convert the huffman code to the symbol id
        let c = ((self.code_buffer >> (32 - k)) & BMASK[k]) as i32 + h.delta[k];
        if !(0..256).contains(&c) {
            // symbol id out of bounds!
            return -1;
        }
        let v = h.values[c as usize] as i32;
        // convert the id to a symbol
        self.code_bits -= k as i32;
        self.code_buffer <<= k;
        v
    }

    /// `stbi__extend_receive`
    fn extend_receive(&mut self, ctx: &mut Ctx, n: usize) -> i32 {
        if self.code_bits < n as i32 {
            self.grow_buffer(ctx);
        }
        if self.code_bits < n as i32 {
            return 0; // ran out of bits from stream, return 0s instead of continuing
        }
        let sgn = (self.code_buffer >> 31) as i32; // 0 if MSB clear (positive), 1 if MSB set (negative)
        let mut k = self.code_buffer.rotate_left(n as u32);
        self.code_buffer = k & !BMASK[n];
        k &= BMASK[n];
        self.code_bits -= n as i32;
        (k as i32).wrapping_add(JBIAS[n] & (sgn - 1))
    }

    /// `stbi__jpeg_get_bits`
    fn get_bits(&mut self, ctx: &mut Ctx, n: usize) -> i32 {
        if self.code_bits < n as i32 {
            self.grow_buffer(ctx);
        }
        if self.code_bits < n as i32 {
            return 0;
        }
        let mut k = self.code_buffer.rotate_left(n as u32);
        self.code_buffer = k & !BMASK[n];
        k &= BMASK[n];
        self.code_bits -= n as i32;
        k as i32
    }

    /// `stbi__jpeg_get_bit`
    fn get_bit(&mut self, ctx: &mut Ctx) -> bool {
        if self.code_bits < 1 {
            self.grow_buffer(ctx);
        }
        if self.code_bits < 1 {
            return false;
        }
        let k = self.code_buffer;
        self.code_buffer <<= 1;
        self.code_bits -= 1;
        k & 0x8000_0000 != 0
    }

    /// `stbi__jpeg_decode_block`
    fn decode_block(&mut self, ctx: &mut Ctx, data: &mut [i16; 64], b: usize) -> Res<()> {
        let (ha, tq) = (self.img_comp[b].ha as usize, self.img_comp[b].tq as usize);
        let hd = self.img_comp[b].hd as usize;
        if self.code_bits < 16 {
            self.grow_buffer(ctx);
        }
        let t = self.huff_decode(ctx, false, hd);
        if !(0..=15).contains(&t) {
            return ctx.fail("bad huffman code");
        }
        // 0 all the ac values now
        *data = [0; 64];
        let diff = if t != 0 {
            self.extend_receive(ctx, t as usize)
        } else {
            0
        };
        if !addints_valid(self.img_comp[b].dc_pred, diff) {
            return ctx.fail("bad delta");
        }
        let dc = self.img_comp[b].dc_pred + diff;
        self.img_comp[b].dc_pred = dc;
        if !mul2shorts_valid(dc, self.dequant[tq][0] as i32) {
            return ctx.fail("can't merge dc and ac");
        }
        data[0] = dc.wrapping_mul(self.dequant[tq][0] as i32) as i16;
        // decode AC components, see JPEG spec
        let mut k = 1usize;
        loop {
            if self.code_bits < 16 {
                self.grow_buffer(ctx);
            }
            let c = ((self.code_buffer >> (32 - FAST_BITS)) & ((1 << FAST_BITS) - 1)) as usize;
            let r = self.fast_ac[ha][c] as i32;
            if r != 0 {
                // fast-AC path
                k += ((r >> 4) & 15) as usize; // run
                let s = r & 15; // combined length
                if s > self.code_bits {
                    return ctx.fail("bad huffman code");
                }
                self.code_buffer <<= s;
                self.code_bits -= s;
                // decode into unzigzag'd location
                let zig = DEZIGZAG[k] as usize;
                k += 1;
                data[zig] = ((r >> 8).wrapping_mul(self.dequant[tq][zig] as i32)) as i16;
            } else {
                let rs = self.huff_decode(ctx, true, ha);
                if rs < 0 {
                    return ctx.fail("bad huffman code");
                }
                let s = (rs & 15) as usize;
                let r = (rs >> 4) as usize;
                if s == 0 {
                    if rs != 0xf0 {
                        break; // end block
                    }
                    k += 16;
                } else {
                    k += r;
                    // decode into unzigzag'd location
                    let zig = DEZIGZAG[k] as usize;
                    k += 1;
                    let v = self.extend_receive(ctx, s);
                    data[zig] = v.wrapping_mul(self.dequant[tq][zig] as i32) as i16;
                }
            }
            if k >= 64 {
                break;
            }
        }
        Ok(())
    }

    /// `stbi__jpeg_decode_block_prog_dc`
    fn decode_block_prog_dc(&mut self, ctx: &mut Ctx, data: &mut [i16], b: usize) -> Res<()> {
        let hd = self.img_comp[b].hd as usize;
        if self.spec_end != 0 {
            return ctx.fail("can't merge dc and ac");
        }
        if self.code_bits < 16 {
            self.grow_buffer(ctx);
        }
        if self.succ_high == 0 {
            // first scan for DC coefficient, must be first
            data[..64].fill(0); // 0 all the ac values now
            let t = self.huff_decode(ctx, false, hd);
            if !(0..=15).contains(&t) {
                return ctx.fail("can't merge dc and ac");
            }
            let diff = if t != 0 {
                self.extend_receive(ctx, t as usize)
            } else {
                0
            };
            if !addints_valid(self.img_comp[b].dc_pred, diff) {
                return ctx.fail("bad delta");
            }
            let dc = self.img_comp[b].dc_pred + diff;
            self.img_comp[b].dc_pred = dc;
            let sc = 1i32 << self.succ_low;
            if !mul2shorts_valid(dc, sc) {
                return ctx.fail("can't merge dc and ac");
            }
            data[0] = dc.wrapping_mul(sc) as i16;
        } else {
            // refinement scan for DC coefficient
            if self.get_bit(ctx) {
                data[0] = data[0].wrapping_add((1i32 << self.succ_low) as i16);
            }
        }
        Ok(())
    }

    /// refinement of one already-nonzero coefficient (shared by the AC refinement paths)
    fn refine(&mut self, ctx: &mut Ctx, p: &mut i16, bit: i16) {
        if self.get_bit(ctx) && (*p & bit) == 0 {
            if *p > 0 {
                *p = p.wrapping_add(bit);
            } else {
                *p = p.wrapping_sub(bit);
            }
        }
    }

    /// `stbi__jpeg_decode_block_prog_ac`
    fn decode_block_prog_ac(&mut self, ctx: &mut Ctx, data: &mut [i16], b: usize) -> Res<()> {
        let ha = self.img_comp[b].ha as usize;
        if self.spec_start == 0 {
            return ctx.fail("can't merge dc and ac");
        }
        if self.succ_high == 0 {
            let shift = self.succ_low as u32;
            if self.eob_run != 0 {
                self.eob_run -= 1;
                return Ok(());
            }
            let mut k = self.spec_start as usize;
            loop {
                if self.code_bits < 16 {
                    self.grow_buffer(ctx);
                }
                let c = ((self.code_buffer >> (32 - FAST_BITS)) & ((1 << FAST_BITS) - 1)) as usize;
                let r = self.fast_ac[ha][c] as i32;
                if r != 0 {
                    // fast-AC path
                    k += ((r >> 4) & 15) as usize; // run
                    let s = r & 15; // combined length
                    if s > self.code_bits {
                        return ctx.fail("bad huffman code");
                    }
                    self.code_buffer <<= s;
                    self.code_bits -= s;
                    let zig = DEZIGZAG[k] as usize;
                    k += 1;
                    data[zig] = ((r >> 8).wrapping_mul(1i32 << shift)) as i16;
                } else {
                    let rs = self.huff_decode(ctx, true, ha);
                    if rs < 0 {
                        return ctx.fail("bad huffman code");
                    }
                    let s = (rs & 15) as usize;
                    let r = (rs >> 4) as usize;
                    if s == 0 {
                        if r < 15 {
                            self.eob_run = 1 << r;
                            if r != 0 {
                                self.eob_run += self.get_bits(ctx, r);
                            }
                            self.eob_run -= 1;
                            break;
                        }
                        k += 16;
                    } else {
                        k += r;
                        let zig = DEZIGZAG[k] as usize;
                        k += 1;
                        let v = self.extend_receive(ctx, s);
                        data[zig] = v.wrapping_mul(1i32 << shift) as i16;
                    }
                }
                if k as i32 > self.spec_end {
                    break;
                }
            }
        } else {
            // refinement scan for these AC coefficients
            let bit = (1i32 << self.succ_low) as i16;
            if self.eob_run != 0 {
                self.eob_run -= 1;
                for k in self.spec_start..=self.spec_end {
                    let zi = DEZIGZAG[k as usize] as usize;
                    let mut p = data[zi];
                    if p != 0 {
                        self.refine(ctx, &mut p, bit);
                        data[zi] = p;
                    }
                }
            } else {
                let mut k = self.spec_start;
                loop {
                    let rs = self.huff_decode(ctx, true, ha);
                    if rs < 0 {
                        return ctx.fail("bad huffman code");
                    }
                    let mut s = rs & 15;
                    let mut r = rs >> 4;
                    if s == 0 {
                        if r < 15 {
                            self.eob_run = (1 << r) - 1;
                            if r != 0 {
                                self.eob_run += self.get_bits(ctx, r as usize);
                            }
                            r = 64; // force end of block
                        }
                        // r=15 s=0 should write 16 0s, so we just do a run of 15 0s and then write s (which is 0)
                    } else {
                        if s != 1 {
                            return ctx.fail("bad huffman code");
                        }
                        // sign bit
                        s = if self.get_bit(ctx) {
                            bit as i32
                        } else {
                            -(bit as i32)
                        };
                    }
                    // advance by r
                    while k <= self.spec_end {
                        let zi = DEZIGZAG[k as usize] as usize;
                        k += 1;
                        let mut p = data[zi];
                        if p != 0 {
                            self.refine(ctx, &mut p, bit);
                            data[zi] = p;
                        } else {
                            if r == 0 {
                                data[zi] = s as i16;
                                break;
                            }
                            r -= 1;
                        }
                    }
                    if k > self.spec_end {
                        break;
                    }
                }
            }
        }
        Ok(())
    }

    /// `stbi__jpeg_reset`
    fn reset(&mut self) {
        self.code_bits = 0;
        self.code_buffer = 0;
        self.nomore = false;
        for c in self.img_comp.iter_mut() {
            c.dc_pred = 0;
        }
        self.marker = MARKER_NONE;
        self.todo = if self.restart_interval != 0 {
            self.restart_interval
        } else {
            0x7fff_ffff
        };
        self.eob_run = 0;
    }

    /// the restart-interval countdown shared by all scan loops; `true` = stop parsing this scan (not a restart)
    fn restart_stop(&mut self, ctx: &mut Ctx) -> bool {
        self.todo = self.todo.wrapping_sub(1);
        if self.todo <= 0 {
            if self.code_bits < 24 {
                self.grow_buffer(ctx);
            }
            // if it's NOT a restart, then just bail, so we get corrupt data rather than no data
            if !is_restart(self.marker) {
                return true;
            }
            self.reset();
        }
        false
    }

    /// decode one progressive block in place (the block is moved out while decoded: the decoder borrows `self`)
    fn prog_block(&mut self, ctx: &mut Ctx, n: usize, off: usize, dc_only: bool) -> Res<()> {
        let mut blk = [0i16; 64];
        blk.copy_from_slice(&self.img_comp[n].coeff[off..off + 64]);
        let r = if dc_only || self.spec_start == 0 {
            self.decode_block_prog_dc(ctx, &mut blk, n)
        } else {
            self.decode_block_prog_ac(ctx, &mut blk, n)
        };
        self.img_comp[n].coeff[off..off + 64].copy_from_slice(&blk);
        r
    }

    /// `stbi__parse_entropy_coded_data`
    fn parse_entropy_coded_data(&mut self, ctx: &mut Ctx) -> Res<()> {
        self.reset();
        if !self.progressive {
            let mut data = [0i16; 64];
            if self.scan_n == 1 {
                let n = self.order[0];
                // non-interleaved data: one block at a time, in trivial scanline order
                let w = (self.img_comp[n].x + 7) >> 3;
                let h = (self.img_comp[n].y + 7) >> 3;
                for j in 0..h {
                    for i in 0..w {
                        self.decode_block(ctx, &mut data, n)?;
                        let w2 = self.img_comp[n].w2;
                        idct_block(
                            &mut self.img_comp[n].data,
                            (w2 * j * 8 + i * 8) as usize,
                            w2 as usize,
                            &data,
                        );
                        // every data block is an MCU, so countdown the restart interval
                        if self.restart_stop(ctx) {
                            return Ok(());
                        }
                    }
                }
            } else {
                // interleaved
                for j in 0..self.img_mcu_y {
                    for i in 0..self.img_mcu_x {
                        // scan an interleaved mcu... process scan_n components in order
                        for k in 0..self.scan_n as usize {
                            let n = self.order[k];
                            for y in 0..self.img_comp[n].v {
                                for x in 0..self.img_comp[n].h {
                                    let x2 = (i * self.img_comp[n].h + x) * 8;
                                    let y2 = (j * self.img_comp[n].v + y) * 8;
                                    self.decode_block(ctx, &mut data, n)?;
                                    let w2 = self.img_comp[n].w2;
                                    idct_block(
                                        &mut self.img_comp[n].data,
                                        (w2 * y2 + x2) as usize,
                                        w2 as usize,
                                        &data,
                                    );
                                }
                            }
                        }
                        // after all interleaved components, that's an interleaved MCU
                        if self.restart_stop(ctx) {
                            return Ok(());
                        }
                    }
                }
            }
            Ok(())
        } else if self.scan_n == 1 {
            let n = self.order[0];
            let w = (self.img_comp[n].x + 7) >> 3;
            let h = (self.img_comp[n].y + 7) >> 3;
            for j in 0..h {
                for i in 0..w {
                    let off = 64 * (i + j * self.img_comp[n].coeff_w) as usize;
                    self.prog_block(ctx, n, off, false)?;
                    if self.restart_stop(ctx) {
                        return Ok(());
                    }
                }
            }
            Ok(())
        } else {
            // interleaved (DC scans only)
            for j in 0..self.img_mcu_y {
                for i in 0..self.img_mcu_x {
                    for k in 0..self.scan_n as usize {
                        let n = self.order[k];
                        for y in 0..self.img_comp[n].v {
                            for x in 0..self.img_comp[n].h {
                                let x2 = i * self.img_comp[n].h + x;
                                let y2 = j * self.img_comp[n].v + y;
                                let off = 64 * (x2 + y2 * self.img_comp[n].coeff_w) as usize;
                                self.prog_block(ctx, n, off, true)?;
                            }
                        }
                    }
                    if self.restart_stop(ctx) {
                        return Ok(());
                    }
                }
            }
            Ok(())
        }
    }

    /// `stbi__jpeg_finish`: dequantize and IDCT the progressive coefficients
    fn finish(&mut self, ctx: &Ctx) {
        if !self.progressive {
            return;
        }
        for n in 0..ctx.img_n as usize {
            let w = (self.img_comp[n].x + 7) >> 3;
            let h = (self.img_comp[n].y + 7) >> 3;
            let tq = self.img_comp[n].tq as usize;
            let w2 = self.img_comp[n].w2;
            for j in 0..h {
                for i in 0..w {
                    let off = 64 * (i + j * self.img_comp[n].coeff_w) as usize;
                    let mut blk = [0i16; 64];
                    for (t, d) in blk.iter_mut().enumerate() {
                        // data[i] *= dequant[i] (short *= unsigned short: computed in int, truncated to short)
                        *d = (self.img_comp[n].coeff[off + t] as i32)
                            .wrapping_mul(self.dequant[tq][t] as i32)
                            as i16;
                    }
                    self.img_comp[n].coeff[off..off + 64].copy_from_slice(&blk);
                    idct_block(
                        &mut self.img_comp[n].data,
                        (w2 * j * 8 + i * 8) as usize,
                        w2 as usize,
                        &blk,
                    );
                }
            }
        }
    }

    /// `stbi__process_scan_header`
    fn process_scan_header(&mut self, ctx: &mut Ctx) -> Res<()> {
        let ls = ctx.get16be();
        self.scan_n = ctx.get8() as i32;
        if self.scan_n < 1 || self.scan_n > 4 || self.scan_n > ctx.img_n {
            return ctx.fail("bad SOS component count");
        }
        if ls != 6 + 2 * self.scan_n {
            return ctx.fail("bad SOS len");
        }
        for i in 0..self.scan_n as usize {
            let id = ctx.get8() as i32;
            let q = ctx.get8() as i32;
            let mut which = 0usize;
            while which < ctx.img_n as usize {
                if self.img_comp[which].id == id {
                    break;
                }
                which += 1;
            }
            if which == ctx.img_n as usize {
                return Err(Failed); // no match
            }
            self.img_comp[which].hd = q >> 4;
            if self.img_comp[which].hd > 3 {
                return ctx.fail("bad DC huff");
            }
            self.img_comp[which].ha = q & 15;
            if self.img_comp[which].ha > 3 {
                return ctx.fail("bad AC huff");
            }
            self.order[i] = which;
        }
        self.spec_start = ctx.get8() as i32;
        self.spec_end = ctx.get8() as i32; // should be 63, but might be 0
        let aa = ctx.get8() as i32;
        self.succ_high = aa >> 4;
        self.succ_low = aa & 15;
        if self.progressive {
            if self.spec_start > 63
                || self.spec_end > 63
                || self.spec_start > self.spec_end
                || self.succ_high > 13
                || self.succ_low > 13
            {
                return ctx.fail("bad SOS");
            }
        } else {
            if self.spec_start != 0 {
                return ctx.fail("bad SOS");
            }
            if self.succ_high != 0 || self.succ_low != 0 {
                return ctx.fail("bad SOS");
            }
            self.spec_end = 63;
        }
        Ok(())
    }

    /// `stbi__skip_jpeg_junk_at_end`
    fn skip_junk_at_end(&mut self, ctx: &mut Ctx) -> u8 {
        // some JPEGs have junk at end, skip over it but if we find what looks like a valid marker, resume there
        while !ctx.at_eof() {
            let mut x = ctx.get8();
            while x == 0xff {
                // might be a marker
                if ctx.at_eof() {
                    return MARKER_NONE;
                }
                x = ctx.get8();
                if x != 0x00 && x != 0xff {
                    // not a stuffed zero or lead-in to another marker, looks like an actual marker
                    return x;
                }
            }
        }
        MARKER_NONE
    }

    /// `stbi__decode_jpeg_image` (decode to YCbCr planes)
    fn decode_image(&mut self, ctx: &mut Ctx) -> Res<()> {
        self.restart_interval = 0;
        self.decode_header(ctx, Scan::Load)?;
        let mut m = self.get_marker(ctx);
        while m != 0xd9 {
            if m == 0xda {
                self.process_scan_header(ctx)?;
                self.parse_entropy_coded_data(ctx)?;
                if self.marker == MARKER_NONE {
                    self.marker = self.skip_junk_at_end(ctx);
                    // if we reach eof without hitting a marker, get_marker() below fails and we eventually return
                }
                m = self.get_marker(ctx);
                if is_restart(m) {
                    m = self.get_marker(ctx);
                }
            } else if m == 0xdc {
                let ld = ctx.get16be();
                let nl = ctx.get16be() as u32;
                if ld != 4 {
                    return ctx.fail("bad DNL len");
                }
                if nl != ctx.img_y {
                    return ctx.fail("bad DNL height");
                }
                m = self.get_marker(ctx);
            } else {
                if self.process_marker(ctx, m).is_err() {
                    return Ok(());
                }
                m = self.get_marker(ctx);
            }
        }
        self.finish(ctx);
        Ok(())
    }
}

#[inline]
fn clamp(x: i32) -> u8 {
    x.clamp(0, 255) as u8
}

/// one pass of `STBI__IDCT_1D`: returns (x0, x1, x2, x3, t0, t1, t2, t3). The constants are `stbi__f2f(c)`.
#[inline(always)]
fn idct_1d(s: [i32; 8]) -> [i32; 8] {
    let w = i32::wrapping_mul;
    let a = i32::wrapping_add;
    let sb = i32::wrapping_sub;
    let (p2, p3) = (s[2], s[6]);
    let p1 = w(a(p2, p3), 2217);
    let t2 = a(p1, w(p3, -7567));
    let t3 = a(p1, w(p2, 3135));
    let (p2, p3) = (s[0], s[4]);
    let t0 = w(a(p2, p3), 4096);
    let t1 = w(sb(p2, p3), 4096);
    let x0 = a(t0, t3);
    let x3 = sb(t0, t3);
    let x1 = a(t1, t2);
    let x2 = sb(t1, t2);
    let (t0, t1, t2, t3) = (s[7], s[5], s[3], s[1]);
    let p3 = a(t0, t2);
    let p4 = a(t1, t3);
    let p1 = a(t0, t3);
    let p2 = a(t1, t2);
    let p5 = w(a(p3, p4), 4816);
    let t0 = w(t0, 1223);
    let t1 = w(t1, 8410);
    let t2 = w(t2, 12586);
    let t3 = w(t3, 6149);
    let p1 = a(p5, w(p1, -3685));
    let p2 = a(p5, w(p2, -10497));
    let p3 = w(p3, -8034);
    let p4 = w(p4, -1597);
    let t3 = a(t3, a(p1, p4));
    let t2 = a(t2, a(p2, p3));
    let t1 = a(t1, a(p2, p4));
    let t0 = a(t0, a(p1, p3));
    [x0, x1, x2, x3, t0, t1, t2, t3]
}

/// `stbi__idct_block`: writes an 8x8 block at `out[off..]` with row stride `stride`
fn idct_block(out: &mut [u8], off: usize, stride: usize, data: &[i16; 64]) {
    let mut val = [0i32; 64];
    // columns
    for i in 0..8 {
        let d = |r: usize| data[i + 8 * r] as i32;
        if (1..8).all(|r| d(r) == 0) {
            // if all zeroes, shortcut
            let dcterm = d(0).wrapping_mul(4);
            for r in 0..8 {
                val[i + 8 * r] = dcterm;
            }
        } else {
            let [x0, x1, x2, x3, t0, t1, t2, t3] =
                idct_1d([d(0), d(1), d(2), d(3), d(4), d(5), d(6), d(7)]);
            // constants scaled things up by 1<<12; bring them back down, but keep 2 extra bits of precision
            let (x0, x1, x2, x3) = (
                x0.wrapping_add(512),
                x1.wrapping_add(512),
                x2.wrapping_add(512),
                x3.wrapping_add(512),
            );
            val[i] = x0.wrapping_add(t3) >> 10;
            val[i + 56] = x0.wrapping_sub(t3) >> 10;
            val[i + 8] = x1.wrapping_add(t2) >> 10;
            val[i + 48] = x1.wrapping_sub(t2) >> 10;
            val[i + 16] = x2.wrapping_add(t1) >> 10;
            val[i + 40] = x2.wrapping_sub(t1) >> 10;
            val[i + 24] = x3.wrapping_add(t0) >> 10;
            val[i + 32] = x3.wrapping_sub(t0) >> 10;
        }
    }
    for i in 0..8 {
        let v = &val[i * 8..i * 8 + 8];
        // no fast case since the first 1D IDCT spread components out
        let [x0, x1, x2, x3, t0, t1, t2, t3] =
            idct_1d([v[0], v[1], v[2], v[3], v[4], v[5], v[6], v[7]]);
        // 1<<17 total scale to remove, plus rounding (0.5 * 1<<17) and the +128 level shift
        let bias = 65536i32.wrapping_add(128 << 17);
        let (x0, x1, x2, x3) = (
            x0.wrapping_add(bias),
            x1.wrapping_add(bias),
            x2.wrapping_add(bias),
            x3.wrapping_add(bias),
        );
        let o = &mut out[off + i * stride..off + i * stride + 8];
        o[0] = clamp(x0.wrapping_add(t3) >> 17);
        o[7] = clamp(x0.wrapping_sub(t3) >> 17);
        o[1] = clamp(x1.wrapping_add(t2) >> 17);
        o[6] = clamp(x1.wrapping_sub(t2) >> 17);
        o[2] = clamp(x2.wrapping_add(t1) >> 17);
        o[5] = clamp(x2.wrapping_sub(t1) >> 17);
        o[3] = clamp(x3.wrapping_add(t0) >> 17);
        o[4] = clamp(x3.wrapping_sub(t0) >> 17);
    }
}

#[inline]
fn div4(x: i32) -> u8 {
    (x >> 2) as u8
}
#[inline]
fn div16(x: i32) -> u8 {
    (x >> 4) as u8
}

/// `stbi__resample_row_v_2`
fn resample_row_v_2(out: &mut [u8], near: &[u8], far: &[u8], w: usize) {
    for i in 0..w {
        out[i] = div4(3 * near[i] as i32 + far[i] as i32 + 2);
    }
}

/// `stbi__resample_row_h_2`
fn resample_row_h_2(out: &mut [u8], input: &[u8], w: usize) {
    if w == 1 {
        // if only one sample, can't do any interpolation
        out[0] = input[0];
        out[1] = input[0];
        return;
    }
    out[0] = input[0];
    out[1] = div4(input[0] as i32 * 3 + input[1] as i32 + 2);
    for i in 1..w - 1 {
        let n = 3 * input[i] as i32 + 2;
        out[i * 2] = div4(n + input[i - 1] as i32);
        out[i * 2 + 1] = div4(n + input[i + 1] as i32);
    }
    let i = w - 1;
    out[i * 2] = div4(input[w - 2] as i32 * 3 + input[w - 1] as i32 + 2);
    out[i * 2 + 1] = input[w - 1];
}

/// `stbi__resample_row_hv_2`
fn resample_row_hv_2(out: &mut [u8], near: &[u8], far: &[u8], w: usize) {
    if w == 1 {
        let v = div4(3 * near[0] as i32 + far[0] as i32 + 2);
        out[0] = v;
        out[1] = v;
        return;
    }
    let mut t1 = 3 * near[0] as i32 + far[0] as i32;
    out[0] = div4(t1 + 2);
    for i in 1..w {
        let t0 = t1;
        t1 = 3 * near[i] as i32 + far[i] as i32;
        out[i * 2 - 1] = div16(3 * t0 + t1 + 8);
        out[i * 2] = div16(3 * t1 + t0 + 8);
    }
    out[w * 2 - 1] = div4(t1 + 2);
}

/// `stbi__resample_row_generic` (nearest neighbour)
fn resample_row_generic(out: &mut [u8], near: &[u8], w: usize, hs: usize) {
    for i in 0..w {
        for j in 0..hs {
            out[i * hs + j] = near[i];
        }
    }
}

/// `stbi__float2fixed(x)` for the already-rounded `x * 4096 + 0.5` value
const fn float2fixed(v: i32) -> i32 {
    v << 8
}

/// `stbi__YCbCr_to_RGB_row` (writes 3 bytes per pixel, plus the 255 alpha when `step == 4`)
fn ycbcr_to_rgb_row(out: &mut [u8], y: &[u8], pcb: &[u8], pcr: &[u8], count: usize, step: usize) {
    for i in 0..count {
        let y_fixed = ((y[i] as i32) << 20) + (1 << 19); // rounding
        let cr = pcr[i] as i32 - 128;
        let cb = pcb[i] as i32 - 128;
        let mut r = y_fixed.wrapping_add(cr.wrapping_mul(float2fixed(5743)));
        let mut g = y_fixed
            .wrapping_add(cr.wrapping_mul(-float2fixed(2925)))
            .wrapping_add(cb.wrapping_mul(-float2fixed(1410)) & (0xffff0000u32 as i32));
        let mut b = y_fixed.wrapping_add(cb.wrapping_mul(float2fixed(7258)));
        r >>= 20;
        g >>= 20;
        b >>= 20;
        let o = &mut out[i * step..];
        o[0] = clamp(r);
        o[1] = clamp(g);
        o[2] = clamp(b);
        if step >= 4 {
            o[3] = 255;
        }
    }
}

/// `stbi__blinn_8x8`: fast 0..255 * 0..255 => 0..255 rounded multiplication
#[inline]
fn blinn_8x8(x: u8, y: u8) -> u8 {
    let t = x as u32 * y as u32 + 128;
    ((t + (t >> 8)) >> 8) as u8
}

/// per-component resampler state (`stbi__resample`)
struct Resample {
    hs: usize,
    vs: usize,
    w_lores: usize,
    ystep: usize,
    ypos: i32,
    line0: usize,
    line1: usize,
}

/// `load_jpeg_image` / `stbi__jpeg_load`
pub(crate) fn jpeg_load(ctx: &mut Ctx, req_comp: i32) -> Res<Samples> {
    let mut z = Jpeg::new();
    ctx.img_n = 0; // make cleanup safe
                   // validate req_comp
    if !(0..=4).contains(&req_comp) {
        return ctx.fail("bad req_comp");
    }
    // load a jpeg image from whichever source, but leave in YCbCr format
    z.decode_image(ctx)?;
    let img_n = ctx.img_n;
    // determine actual number of components to generate
    let n = if req_comp != 0 {
        req_comp
    } else if img_n >= 3 {
        3
    } else {
        1
    } as usize;
    let is_rgb = img_n == 3 && (z.rgb == 3 || (z.app14_color_transform == 0 && !z.jfif));
    let decode_n = if img_n == 3 && n < 3 && !is_rgb {
        1
    } else {
        img_n as usize
    };
    if decode_n == 0 {
        return Err(Failed);
    }
    let (img_x, img_y) = (ctx.img_x as usize, ctx.img_y as usize);
    let mut res: Vec<Resample> = Vec::with_capacity(decode_n);
    for k in 0..decode_n {
        // allocate line buffer big enough for upsampling off the edges with upsample factor of 4
        if try_vec::<u8>(img_x + 3).is_none() {
            return ctx.fail("outofmem");
        }
        z.img_comp[k].linebuf = vec![0u8; img_x + 3];
        let hs = (z.img_h_max / z.img_comp[k].h) as usize;
        let vs = (z.img_v_max / z.img_comp[k].v) as usize;
        res.push(Resample {
            hs,
            vs,
            w_lores: img_x.div_ceil(hs),
            ystep: vs >> 1,
            ypos: 0,
            line0: 0,
            line1: 0,
        });
    }
    // can't error after this so, this is safe
    if !mad3sizes_valid(n as i32, img_x as i32, img_y as i32, 1)
        || try_vec::<u8>(n * img_x * img_y + 1).is_none()
    {
        return ctx.fail("outofmem");
    }
    let mut output = vec![0u8; n * img_x * img_y];
    // per-component output row: a copy of the resampled row (C returns a pointer into the line buffer or the plane)
    let mut rows: Vec<Vec<u8>> = vec![vec![0u8; img_x + 3]; decode_n];
    for j in 0..img_y {
        let out = &mut output[n * img_x * j..n * img_x * (j + 1)];
        for k in 0..decode_n {
            let r = &mut res[k];
            let c = &z.img_comp[k];
            let y_bot = r.ystep >= (r.vs >> 1);
            let (near, far) = if y_bot {
                (r.line1, r.line0)
            } else {
                (r.line0, r.line1)
            };
            let w2 = c.w2 as usize;
            let w = r.w_lores;
            let (nr, fr) = (&c.data[near..near + w2], &c.data[far..far + w2]);
            let dst = &mut rows[k][..];
            match (r.hs, r.vs) {
                (1, 1) => dst[..w].copy_from_slice(&nr[..w]),
                (1, 2) => resample_row_v_2(dst, nr, fr, w),
                (2, 1) => resample_row_h_2(dst, nr, w),
                (2, 2) => resample_row_hv_2(dst, nr, fr, w),
                _ => resample_row_generic(dst, nr, w, r.hs),
            }
            r.ystep += 1;
            if r.ystep >= r.vs {
                r.ystep = 0;
                r.line0 = r.line1;
                r.ypos += 1;
                if r.ypos < c.y {
                    r.line1 += w2;
                }
            }
        }
        let cout = |k: usize, i: usize| rows[k][i];
        if n >= 3 {
            if img_n == 3 {
                if is_rgb {
                    for i in 0..img_x {
                        let o = &mut out[i * n..];
                        o[0] = cout(0, i);
                        o[1] = cout(1, i);
                        o[2] = cout(2, i);
                        if n == 4 {
                            o[3] = 255;
                        }
                    }
                } else {
                    ycbcr_to_rgb_row(out, &rows[0], &rows[1], &rows[2], img_x, n);
                }
            } else if img_n == 4 {
                if z.app14_color_transform == 0 {
                    // CMYK
                    for i in 0..img_x {
                        let m = cout(3, i);
                        let o = &mut out[i * n..];
                        o[0] = blinn_8x8(cout(0, i), m);
                        o[1] = blinn_8x8(cout(1, i), m);
                        o[2] = blinn_8x8(cout(2, i), m);
                        if n == 4 {
                            o[3] = 255;
                        }
                    }
                } else if z.app14_color_transform == 2 {
                    // YCCK
                    ycbcr_to_rgb_row(out, &rows[0], &rows[1], &rows[2], img_x, n);
                    for i in 0..img_x {
                        let m = cout(3, i);
                        let o = &mut out[i * n..];
                        o[0] = blinn_8x8(255 - o[0], m);
                        o[1] = blinn_8x8(255 - o[1], m);
                        o[2] = blinn_8x8(255 - o[2], m);
                    }
                } else {
                    // YCbCr + alpha?  Ignore the fourth channel for now
                    ycbcr_to_rgb_row(out, &rows[0], &rows[1], &rows[2], img_x, n);
                }
            } else {
                for i in 0..img_x {
                    let y = cout(0, i);
                    let o = &mut out[i * n..];
                    o[0] = y;
                    o[1] = y;
                    o[2] = y;
                    if n == 4 {
                        o[3] = 255; // not used if n==3
                    }
                }
            }
        } else if is_rgb {
            if n == 1 {
                for i in 0..img_x {
                    out[i] = compute_y(cout(0, i) as i32, cout(1, i) as i32, cout(2, i) as i32);
                }
            } else {
                for i in 0..img_x {
                    out[i * 2] = compute_y(cout(0, i) as i32, cout(1, i) as i32, cout(2, i) as i32);
                    out[i * 2 + 1] = 255;
                }
            }
        } else if img_n == 4 && z.app14_color_transform == 0 {
            for i in 0..img_x {
                let m = cout(3, i);
                let r = blinn_8x8(cout(0, i), m);
                let g = blinn_8x8(cout(1, i), m);
                let b = blinn_8x8(cout(2, i), m);
                out[i * n] = compute_y(r as i32, g as i32, b as i32);
                if n == 2 {
                    out[i * n + 1] = 255; // (C writes it for n==1 too, but the next pixel overwrites it)
                }
            }
        } else if img_n == 4 && z.app14_color_transform == 2 {
            for i in 0..img_x {
                out[i * n] = blinn_8x8(255 - cout(0, i), cout(3, i));
                if n == 2 {
                    out[i * n + 1] = 255;
                }
            }
        } else if n == 1 {
            for i in 0..img_x {
                out[i] = cout(0, i);
            }
        } else {
            for i in 0..img_x {
                out[i * 2] = cout(0, i);
                out[i * 2 + 1] = 255;
            }
        }
    }
    ctx.out.x = Some(img_x as i32);
    ctx.out.y = Some(img_y as i32);
    ctx.out.comp = Some(if img_n >= 3 { 3 } else { 1 }); // report original components, not output
    Ok(Samples::U8(output))
}

/// `stbi__jpeg_test`
pub(crate) fn jpeg_test(ctx: &mut Ctx) -> bool {
    let mut j = Jpeg::new();
    let r = j.decode_header(ctx, Scan::Type).is_ok();
    ctx.rewind();
    r
}

/// `stbi__jpeg_info`
pub(crate) fn jpeg_info(ctx: &mut Ctx) -> bool {
    let mut j = Jpeg::new();
    if j.decode_header(ctx, Scan::Header).is_err() {
        ctx.rewind();
        return false;
    }
    ctx.out.x = Some(ctx.img_x as i32);
    ctx.out.y = Some(ctx.img_y as i32);
    ctx.out.comp = Some(if ctx.img_n >= 3 { 3 } else { 1 });
    true
}
