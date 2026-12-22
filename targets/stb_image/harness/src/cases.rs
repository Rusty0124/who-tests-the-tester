//! Request construction: full matrices for corpus files, random subsets for generated inputs.

use crate::pnggen;
use crate::protocol::*;
use crate::rng::Rng;
use crate::subject::SchedSource;

pub fn random_sched(rng: &mut Rng) -> Vec<u16> {
    let sizes = [
        1u16, 1, 2, 3, 5, 7, 16, 31, 64, 100, 127, 128, 129, 200, 513, 1000, 4096,
    ];
    let n = 1 + rng.below(6) as usize;
    let mut s: Vec<u16> = (0..n).map(|_| *rng.pick(&sizes)).collect();
    if rng.chance(1, 10) {
        let k = rng.below(n as u64) as usize;
        s[k] = 0; // the stream ends when this entry is reached
    }
    s
}

pub fn base_request(op: u8, data: &[u8]) -> Request {
    Request::new(op, data.to_vec())
}

/// Every combination for a corpus file.
pub fn corpus_requests(data: &[u8], rng: &mut Rng) -> Vec<Request> {
    let mut v = vec![];
    for mode in [MODE_MEM, MODE_CB] {
        let sched = if mode == MODE_CB {
            random_sched(rng)
        } else {
            vec![]
        };
        for op in [OP_LOAD8, OP_LOAD16, OP_LOADF] {
            for rc in 0..=4i8 {
                for flip in [0u8, FLAG_FLIP] {
                    let mut r = base_request(op, data);
                    r.req_comp = rc;
                    r.flags = flip;
                    r.mode = mode;
                    r.sched = sched.clone();
                    v.push(r);
                }
            }
        }
        for op in [OP_INFO, OP_IS16, OP_ISHDR] {
            let mut r = base_request(op, data);
            r.mode = mode;
            r.sched = sched.clone();
            v.push(r);
        }
    }
    // iPhone / unpremultiply variants
    for flags in [FLAG_IPHONE, FLAG_IPHONE | FLAG_UNPREMUL, FLAG_UNPREMUL] {
        for rc in [0i8, 3, 4] {
            for op in [OP_LOAD8, OP_LOAD16] {
                let mut r = base_request(op, data);
                r.req_comp = rc;
                r.flags = flags;
                v.push(r);
            }
        }
    }
    // one file-mode request set (only meaningful for subjects that support FILE*)
    v
}

pub fn file_mode_requests(data: &[u8]) -> Vec<Request> {
    let mut v = vec![];
    for op in [OP_LOAD8, OP_LOAD16, OP_LOADF, OP_INFO, OP_IS16, OP_ISHDR] {
        for rc in [0i8, 4] {
            let mut r = base_request(op, data);
            r.req_comp = rc;
            r.mode = MODE_FILE;
            v.push(r);
            if op >= OP_INFO {
                break;
            }
        }
    }
    v
}

/// A random request on the given input.
pub fn random_request(data: &[u8], rng: &mut Rng, allow_file: bool) -> Request {
    let op = match rng.below(100) {
        0..=39 => OP_LOAD8,
        40..=59 => OP_LOAD16,
        60..=69 => OP_LOADF,
        70..=84 => OP_INFO,
        85..=94 => OP_IS16,
        _ => OP_ISHDR,
    };
    let mut r = base_request(op, data);
    r.req_comp = match rng.below(100) {
        0..=2 => *rng.pick(&[-1i8, 5, 9]),
        _ => rng.below(5) as i8,
    };
    r.flags = (if rng.chance(1, 3) { FLAG_FLIP } else { 0 })
        | (if rng.chance(1, 8) { FLAG_UNPREMUL } else { 0 })
        | (if rng.chance(1, 4) { FLAG_IPHONE } else { 0 });
    r.mode = match rng.below(10) {
        0..=5 => MODE_MEM,
        6..=8 => MODE_CB,
        _ => {
            if allow_file {
                MODE_FILE
            } else {
                MODE_CB
            }
        }
    };
    if r.mode == MODE_CB {
        r.sched = random_sched(rng);
    }
    if op == OP_LOADF && rng.chance(1, 3) {
        r.gamma = [
            *rng.pick(&[2.2f32, 1.0, 0.5, 3.0]),
            *rng.pick(&[1.0f32, 2.0, 0.25]),
            *rng.pick(&[2.2f32, 1.0, 1.7]),
            *rng.pick(&[1.0f32, 3.0, 0.5]),
        ];
    }
    r
}

/// zlib-level requests: random compressible data, compressed with random levels, optionally damaged.
pub fn zlib_request(rng: &mut Rng) -> Request {
    let n = rng.below(3000) as usize;
    let mut raw = Vec::with_capacity(n);
    let alpha = 1 + rng.below(40) as u8;
    while raw.len() < n {
        match rng.below(4) {
            0 => raw.push(rng.byte() % alpha),
            1 => {
                let b = rng.byte() % alpha;
                raw.extend(std::iter::repeat_n(b, 1 + rng.below(300) as usize));
            }
            2 if raw.len() > 4 => {
                let d = 1 + rng.below(raw.len().min(2000) as u64) as usize;
                let l = 3 + rng.below(100) as usize;
                for _ in 0..l {
                    let b = raw[raw.len() - d];
                    raw.push(b);
                }
            }
            _ => raw.push(rng.byte()),
        }
    }
    let header = rng.chance(4, 5);
    let mut z = pnggen::compress(&raw, *rng.pick(&[0u8, 1, 2, 4, 6, 9, 10]), header);
    for _ in 0..rng.below(4) {
        if z.is_empty() {
            break;
        }
        match rng.below(4) {
            0 => {
                let k = rng.below(z.len() as u64) as usize;
                z[k] ^= 1 << rng.below(8);
            }
            1 => z.truncate(rng.below(z.len() as u64 + 1) as usize),
            2 => {
                let k = rng.below(z.len() as u64) as usize;
                z[k] = rng.byte();
            }
            _ => z.extend((0..rng.below(8)).map(|_| rng.byte())),
        }
    }
    let op = if rng.chance(1, 2) {
        OP_ZLIB
    } else {
        OP_ZLIB_BUF
    };
    let mut r = base_request(op, &z);
    r.aux = if op == OP_ZLIB {
        1 + rng.below(70000) as i32
    } else {
        rng.below(4000) as i32
    };
    r.aux2 = rng.chance(4, 5) as i32 * header as i32 + (!header && rng.chance(1, 5)) as i32;
    r
}

/// Truncation sweep requests: every prefix of `data`.
pub fn truncation_requests(data: &[u8], step: usize, rng: &mut Rng) -> Vec<Request> {
    let mut v = vec![];
    let mut n = 0;
    while n <= data.len() {
        let d = &data[..n];
        for (op, rc, flip, mode) in [
            (OP_LOAD8, 0i8, 0u8, MODE_MEM),
            (OP_LOAD8, 4, FLAG_FLIP, MODE_MEM),
            (OP_INFO, 0, 0, MODE_MEM),
            (OP_LOAD16, 3, 0, MODE_CB),
            (OP_IS16, 0, 0, MODE_MEM),
        ] {
            let mut r = base_request(op, d);
            r.req_comp = rc;
            r.flags = flip;
            r.mode = mode;
            if mode == MODE_CB {
                r.sched = random_sched(rng);
            }
            v.push(r);
        }
        n += step;
    }
    v
}

#[allow(dead_code)]
fn _use(_: &SchedSource) {}
