//! JSON input generators: random documents (every value kind, escapes, tricky numbers, deep nesting around
//! `CJSON_NESTING_LIMIT`) and byte-level mutation of corpus or generated documents.

use crate::rng::Rng;

const NUMBERS: [&str; 24] = [
    "0",
    "-0",
    "1",
    "-1",
    "0.0",
    "1e0",
    "1E+2",
    "1e-2",
    "0.1",
    "123456789",
    "2147483647",
    "2147483648",
    "-2147483648",
    "-2147483649",
    "9007199254740993",
    "1.7976931348623157e308",
    "1e309",
    "-1e309",
    "4.9e-324",
    "1e-400",
    "00",
    "01",
    "1.",
    ".5",
];

fn ws(rng: &mut Rng, out: &mut Vec<u8>) {
    while rng.chance(1, 4) {
        out.push(*rng.pick(b" \t\r\n"));
    }
}

fn number(rng: &mut Rng, out: &mut Vec<u8>) {
    if rng.chance(1, 3) {
        out.extend_from_slice(rng.pick(&NUMBERS).as_bytes());
        return;
    }
    if rng.chance(1, 3) {
        out.push(b'-');
    }
    for _ in 0..rng.range(1, 20) {
        out.push(b'0' + rng.below(10) as u8);
    }
    if rng.chance(1, 2) {
        out.push(b'.');
        for _ in 0..rng.range(0, 20) {
            out.push(b'0' + rng.below(10) as u8);
        }
    }
    if rng.chance(1, 3) {
        out.push(*rng.pick(b"eE"));
        if rng.chance(1, 2) {
            out.push(*rng.pick(b"+-"));
        }
        for _ in 0..rng.range(0, 4) {
            out.push(b'0' + rng.below(10) as u8);
        }
    }
}

fn hex4(rng: &mut Rng, v: u16, out: &mut Vec<u8>) {
    let s = if rng.chance(1, 2) {
        format!("{v:04x}")
    } else {
        format!("{v:04X}")
    };
    out.extend_from_slice(s.as_bytes());
}

fn string(rng: &mut Rng, out: &mut Vec<u8>) {
    out.push(b'"');
    for _ in 0..rng.range(0, 24) {
        match rng.below(10) {
            0 => {
                out.push(b'\\');
                out.push(*rng.pick(b"\"\\/bfnrt"));
            }
            1 => {
                // \uXXXX: BMP, surrogate pairs (valid or not), lone surrogates
                out.extend_from_slice(b"\\u");
                let v = match rng.below(4) {
                    0 => rng.below(0x80) as u16,
                    1 => rng.below(0x10000) as u16,
                    _ => 0xD800 + rng.below(0x800) as u16,
                };
                hex4(rng, v, out);
                if (0xD800..0xDC00).contains(&v) && rng.chance(3, 4) {
                    out.extend_from_slice(b"\\u");
                    let lo = 0xDC00 + rng.below(0x400) as u16;
                    let v2 = if rng.chance(7, 8) { lo } else { v };
                    hex4(rng, v2, out);
                }
            }
            2 => out.extend_from_slice(rng.pick(&["é", "€", "𝄞", "\u{7f}", "\u{ffff}"]).as_bytes()),
            3 if rng.chance(1, 4) => out.push(rng.below(0x20) as u8),
            3 => out.push(*rng.pick(b"\\")),
            _ => out.push(b' ' + rng.below(95) as u8),
        }
    }
    if rng.chance(15, 16) {
        out.push(b'"');
    }
}

/// One random JSON value (not always valid) appended to `out`.
pub fn value(rng: &mut Rng, depth: u32, out: &mut Vec<u8>) {
    ws(rng, out);
    let k = if depth >= 6 {
        rng.below(5)
    } else {
        rng.below(7)
    };
    match k {
        0 => out.extend_from_slice(
            rng.pick(&["null", "true", "false", "nul", "True"])
                .as_bytes(),
        ),
        1 | 2 => number(rng, out),
        3 | 4 => string(rng, out),
        5 => {
            out.push(b'[');
            let n = rng.range(0, 5);
            for i in 0..n {
                if i > 0 {
                    out.push(b',');
                }
                value(rng, depth + 1, out);
            }
            if rng.chance(1, 20) {
                out.push(b',');
            }
            ws(rng, out);
            out.push(b']');
        }
        _ => {
            out.push(b'{');
            let n = rng.range(0, 5);
            for i in 0..n {
                if i > 0 {
                    out.push(b',');
                }
                ws(rng, out);
                string(rng, out);
                ws(rng, out);
                if rng.chance(31, 32) {
                    out.push(b':');
                }
                value(rng, depth + 1, out);
            }
            ws(rng, out);
            out.push(b'}');
        }
    }
    ws(rng, out);
}

/// Nesting `n` levels deep (arrays or objects), around `CJSON_NESTING_LIMIT` = 1000.
pub fn deep(rng: &mut Rng) -> Vec<u8> {
    let n = 990 + rng.below(20) as usize;
    let obj = rng.chance(1, 2);
    let mut v = vec![];
    for _ in 0..n {
        v.extend_from_slice(if obj { b"{\"a\":" } else { b"[" });
    }
    v.push(b'1');
    for _ in 0..n {
        v.push(if obj { b'}' } else { b']' });
    }
    v
}

/// A random document: usually one value, sometimes trailing data, a NUL terminator, or deep nesting.
pub fn document(rng: &mut Rng) -> Vec<u8> {
    if rng.chance(1, 200) {
        return deep(rng);
    }
    let mut v = vec![];
    value(rng, 0, &mut v);
    if rng.chance(1, 10) {
        v.extend_from_slice(rng.pick(&[&b"x"[..], b"\0", b"\0x", b"]", b" 1"]));
    }
    v
}

/// 1-4 byte-level mutations of `src`.
pub fn mutate(rng: &mut Rng, src: &[u8]) -> Vec<u8> {
    let mut v = src.to_vec();
    for _ in 0..rng.range(1, 4) {
        let len = v.len() as u64;
        let at = rng.below(len + 1) as usize;
        match rng.below(6) {
            0 if at < v.len() => v[at] ^= 1 << rng.below(8),
            1 if at < v.len() => {
                let end = (at + rng.range(1, 8) as usize).min(v.len());
                v.drain(at..end);
            }
            2 => v.insert(at, *rng.pick(b"{}[]:,\"\\0-.eE \0")),
            3 if at < v.len() => {
                let end = (at + rng.range(1, 16) as usize).min(v.len());
                let dup = v[at..end].to_vec();
                v.splice(at..at, dup);
            }
            4 => v.truncate(at),
            _ => v.insert(at, rng.byte()),
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_and_varied() {
        let a: Vec<_> = (0..50).map(|i| document(&mut Rng::new(i))).collect();
        let b: Vec<_> = (0..50).map(|i| document(&mut Rng::new(i))).collect();
        assert_eq!(a, b);
        let distinct: std::collections::BTreeSet<_> = a.iter().collect();
        assert!(distinct.len() > 40);
    }
}
