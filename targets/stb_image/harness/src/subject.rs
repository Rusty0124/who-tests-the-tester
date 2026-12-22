//! The Rust subject: runs a [`Request`] through the translated core and reports an [`Outcome`].

use crate::protocol::*;
use verimun_diff::subject::{catch_panic, with_time_limit};
use stb_image_core as core;
use stb_image_core::{ByteSource, Config, Ctx};

/// Callback source with the same behaviour as the C worker's (`oracle/worker.c`).
pub struct SchedSource<'a> {
    pub data: &'a [u8],
    pub len: usize,
    pub pos: usize,
    pub sched: &'a [u16],
    pub k: usize,
    pub hit_end: bool,
}

impl<'a> SchedSource<'a> {
    pub fn new(data: &'a [u8], sched: &'a [u16]) -> Self {
        SchedSource {
            data,
            len: data.len(),
            pos: 0,
            sched,
            k: 0,
            hit_end: false,
        }
    }
}

impl ByteSource for SchedSource<'_> {
    fn read(&mut self, buf: &mut [u8]) -> usize {
        let size = buf.len();
        let mut want = size;
        if !self.sched.is_empty() {
            let lim = self.sched[self.k % self.sched.len()] as usize;
            self.k += 1;
            if lim == 0 {
                self.len = self.pos;
                self.hit_end = true;
                return 0;
            }
            want = want.min(lim);
        }
        let avail = self.len - self.pos;
        if size > avail {
            self.hit_end = true;
        }
        want = want.min(avail);
        buf[..want].copy_from_slice(&self.data[self.pos..self.pos + want]);
        self.pos += want;
        want
    }
    fn skip(&mut self, n: i32) {
        let avail = self.len - self.pos;
        if n as usize >= avail {
            self.pos = self.len;
            self.hit_end = true;
        } else {
            self.pos += n as usize;
        }
    }
    fn eof(&mut self) -> bool {
        self.hit_end
    }
}

pub fn config_of(req: &Request) -> Config {
    Config {
        flip_vertically: req.flags & FLAG_FLIP != 0,
        unpremultiply: req.flags & FLAG_UNPREMUL != 0,
        convert_iphone_png: req.flags & FLAG_IPHONE != 0,
        l2h_gamma: req.gamma[0],
        l2h_scale: req.gamma[1],
        h2l_gamma_i: 1.0 / req.gamma[2],
        h2l_scale_i: 1.0 / req.gamma[3],
    }
}

fn u16_bytes(v: &[u16]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}
fn f32_bytes(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

/// Run one request on the Rust core. Panics are caught and reported as a crash (= translation bug).
pub fn run_core(req: &Request) -> Result3 {
    // JPEG inputs run under a hard per-case time limit: an earlier decoder hung on truncated input and took the whole
    // test run (and a mutation campaign) down with it. A timed-out case is reported as `Result3::Timeout`, which the
    // runner counts as a Rust failure; per BENCHMARK H1 the runner then ends the whole run rather than leaving the
    // stuck thread (which cannot be killed safely) running.
    if req.data.starts_with(&[0xFF, 0xD8]) && req.op < OP_ZLIB {
        let r2 = req.clone();
        return with_time_limit(CASE_TIME_LIMIT_SECS, 16 << 20, move || {
            case_sleep_hook();
            run_core_unbounded(&r2)
        });
    }
    run_core_unbounded(req)
}

/// Test-only slow-case hook (BENCHMARK H1): `SB_CASE_SLEEP_SECS=<n>` makes every time-limited case sleep `n` seconds
/// before running, so the per-case timeout can be exercised on demand. Unset by default; a measurement run must never
/// set it (the harness cannot otherwise be made slow from outside - probe v2, section 6).
fn case_sleep_hook() {
    if let Ok(v) = std::env::var("SB_CASE_SLEEP_SECS") {
        if let Ok(n) = v.parse::<u64>() {
            if n > 0 {
                std::thread::sleep(std::time::Duration::from_secs(n));
            }
        }
    }
}

/// Hard per-case limit for the in-process Rust subject (JPEG inputs).
pub const CASE_TIME_LIMIT_SECS: u64 = 20;

fn run_core_unbounded(req: &Request) -> Result3 {
    catch_panic(|| run_core_inner(req))
}

fn run_core_inner(req: &Request) -> Outcome {
    let cfg = config_of(req);
    let data = &req.data[..];
    if req.op >= OP_HELPER {
        return run_internal(req, cfg);
    }
    let family = {
        let mut c = Ctx::from_memory(data, cfg);
        match core::detect(&mut c) {
            core::Family::Png => 0,
            core::Family::Bmp => 1,
            core::Family::Gif => 2,
            core::Family::Psd => 3,
            core::Family::Pic => 4,
            core::Family::Jpeg => 5,
            core::Family::Pnm => 6,
            core::Family::Hdr => 7,
            core::Family::Tga => 8,
            core::Family::Unknown => 9,
        }
    };
    let mut o = Outcome {
        loader_family: 255,
        family,
        x: SENT,
        y: SENT,
        comp: SENT,
        ret: 0,
        null_result: false,
        reason: None,
        src_pos: -1,
        data: vec![],
    };
    if req.op == OP_ZLIB || req.op == OP_ZLIB_BUF {
        let mut reason = None;
        if req.op == OP_ZLIB {
            let r = core::zlib_decode_malloc_guesssize_headerflag(
                data,
                req.aux,
                req.aux2 != 0,
                &mut reason,
            );
            o.null_result = r.is_none();
            if let Some(v) = r {
                o.x = v.len() as i32;
                o.data = v;
            } else {
                o.x = SENT;
            }
        } else {
            let (mut out, ok) =
                core::zlib_decode_buffer(data, req.aux as usize, req.aux2 != 0, &mut reason);
            o.ret = if ok { out.len() as i32 } else { -1 };
            o.x = o.ret;
            out.resize(req.aux as usize, 0xA5);
            o.data = out;
        }
        o.reason = reason.map(|r| r.to_c_bytes());
        return o;
    }
    let mut src = SchedSource::new(data, &req.sched);
    let mut ctx = if req.mode == MODE_CB {
        Ctx::from_callbacks(&mut src, cfg)
    } else {
        Ctx::from_memory(data, cfg)
    };
    let rc = req.req_comp as i32;
    match req.op {
        OP_LOAD8 => {
            let r = core::load_u8(&mut ctx, rc);
            o.null_result = r.is_none();
            o.data = r.unwrap_or_default();
        }
        OP_LOAD16 => {
            let r = core::load_u16(&mut ctx, rc);
            o.null_result = r.is_none();
            o.data = r.map(|v| u16_bytes(&v)).unwrap_or_default();
        }
        OP_LOADF => {
            let r = core::load_f32(&mut ctx, rc);
            o.null_result = r.is_none();
            o.data = r.map(|v| f32_bytes(&v)).unwrap_or_default();
        }
        OP_INFO => o.ret = core::info(&mut ctx) as i32,
        OP_IS16 => o.ret = core::is_16bit(&mut ctx) as i32,
        OP_ISHDR => o.ret = core::is_hdr(&mut ctx) as i32,
        _ => {}
    }
    o.x = ctx.out.x.unwrap_or(SENT);
    o.y = ctx.out.y.unwrap_or(SENT);
    o.comp = ctx.out.comp.unwrap_or(SENT);
    o.reason = ctx.reason.map(|r| r.to_c_bytes());
    let consumed_cb = req.mode == MODE_CB;
    if consumed_cb {
        o.src_pos = src.pos as i64;
    }
    o
}

const CTX_SKIP: [i32; 12] = [0, 1, 2, 5, 100, 127, 128, 129, 200, 300, -1, -7];
const CTX_GETN: [usize; 10] = [0, 1, 2, 7, 64, 127, 128, 129, 200, 300];

/// Internal-function ops (family 255); the C side is `special_op` in `oracle/worker_core.h`.
fn run_internal(req: &Request, cfg: Config) -> Outcome {
    use stb_image_core::testhooks as th;
    let data = &req.data[..];
    let mut o = Outcome {
        loader_family: 255,
        family: 255,
        x: SENT,
        y: SENT,
        comp: SENT,
        ret: 0,
        null_result: false,
        reason: None,
        src_pos: -1,
        data: vec![],
    };
    let mut v = [0i32; 5];
    for (i, w) in data.chunks(4).take(5).enumerate() {
        let mut b = [0u8; 4];
        b[..w.len()].copy_from_slice(w);
        v[i] = i32::from_le_bytes(b);
    }
    let mut ctx = Ctx::from_memory(&[], cfg);
    match req.op {
        OP_HELPER => {
            o.ret = match req.aux {
                0 => th::addsizes_valid(v[0], v[1]),
                1 => th::mul2sizes_valid(v[0], v[1]),
                2 => th::mad2sizes_valid(v[0], v[1], v[2]),
                3 => th::mad3sizes_valid(v[0], v[1], v[2], v[3]),
                4 => th::mad4sizes_valid(v[0], v[1], v[2], v[3], v[4]),
                5 => th::addints_valid(v[0], v[1]),
                6 => th::mul2shorts_valid(v[0], v[1]),
                _ => false,
            } as i32;
        }
        OP_CTX => {
            let slen = (req.aux.max(0) as usize).min(data.len());
            let (script, stream) = data.split_at(slen);
            let mut src = SchedSource::new(stream, &req.sched);
            let mut c = if req.mode == MODE_CB {
                Ctx::from_callbacks(&mut src, cfg)
            } else {
                Ctx::from_memory(stream, cfg)
            };
            let mut tr: Vec<u8> = vec![];
            let push = |t: &mut Vec<u8>, x: i64| t.extend_from_slice(&x.to_le_bytes());
            for st in script.chunks_exact(2) {
                let (op, a) = (st[0], st[1] as usize);
                match op % 11 {
                    0 => push(&mut tr, c.get8() as i64),
                    1 => push(&mut tr, c.get16be() as i64),
                    2 => push(&mut tr, c.get32be() as i64),
                    3 => push(&mut tr, c.get16le() as i64),
                    4 => push(&mut tr, c.get32le() as i64),
                    5 => {
                        c.skip(CTX_SKIP[a % 12]);
                        push(&mut tr, -777)
                    }
                    6 => {
                        let n = CTX_GETN[a % 10];
                        let mut b = vec![0xA5u8; n];
                        let r = c.getn(&mut b);
                        push(&mut tr, r as i64);
                        tr.extend_from_slice(&b);
                    }
                    10 => {
                        let n = CTX_GETN[a % 10];
                        let mut b = vec![];
                        let r = c.getn_extend(&mut b, n);
                        push(&mut tr, r as i64);
                        if r {
                            tr.extend_from_slice(&b);
                        }
                    }
                    7 => push(&mut tr, c.at_eof() as i64),
                    8 => push(&mut tr, c.bytes_read_so_far() as i64),
                    _ => push(&mut tr, c.unread()),
                }
            }
            o.data = tr;
            if req.mode == MODE_CB {
                o.src_pos = src.pos as i64;
            }
        }
        OP_CONVFMT | OP_CONVFMT16 => {
            let (x, y) = (v[0] as u32, v[1] as u32);
            let px = data.get(8..).unwrap_or(&[]);
            if req.op == OP_CONVFMT {
                match th::convert_format_u8(&mut ctx, px.to_vec(), req.aux, req.aux2, x, y) {
                    Some(r) => o.data = r,
                    None => o.null_result = true,
                }
            } else {
                let p16: Vec<u16> = px
                    .chunks_exact(2)
                    .map(|b| u16::from_le_bytes([b[0], b[1]]))
                    .collect();
                match th::convert_format_u16(&mut ctx, p16, req.aux, req.aux2, x, y) {
                    Some(r) => o.data = u16_bytes(&r),
                    None => o.null_result = true,
                }
            }
        }
        OP_H2L => {
            let f: Vec<f32> = data
                .chunks_exact(4)
                .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                .collect();
            match th::hdr_to_ldr(&mut ctx, &f, req.aux, req.aux2, req.req_comp as i32) {
                Some(r) => o.data = r,
                None => o.null_result = true,
            }
        }
        _ => match th::ldr_to_hdr(
            &mut ctx,
            data.to_vec(),
            req.aux,
            req.aux2,
            req.req_comp as i32,
        ) {
            Some(r) => o.data = f32_bytes(&r),
            None => o.null_result = true,
        },
    }
    o.reason = ctx.reason.map(|r| r.to_c_bytes());
    o
}
