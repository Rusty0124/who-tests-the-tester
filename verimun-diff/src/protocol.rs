//! Target-independent parts of the oracle wire protocol: message framing and the three-way result model.
//!
//! Every message between the driver and an oracle worker is a frame: a little-endian `u32` payload length followed by
//! the payload. What the payload contains (opcodes, request fields, the observable outcome) belongs to the target; see
//! [`crate::oracle::Wire`].

use std::io::Read;

/// Wraps `payload` in a frame (little-endian `u32` length prefix).
pub fn frame(payload: Vec<u8>) -> Vec<u8> {
    let mut m = (payload.len() as u32).to_le_bytes().to_vec();
    m.extend_from_slice(&payload);
    m
}

/// Reads one frame's payload; `None` at end of stream or on a short read.
pub fn read_frame(r: &mut impl Read) -> Option<Vec<u8>> {
    let mut len = [0u8; 4];
    r.read_exact(&mut len).ok()?;
    let mut buf = vec![0u8; u32::from_le_bytes(len) as usize];
    r.read_exact(&mut buf).ok()?;
    Some(buf)
}

/// 64-bit FNV-1a, used for repro file names and short digests in reports.
pub fn fnv(d: &[u8]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for &b in d {
        h = (h ^ b as u64).wrapping_mul(0x100000001b3);
    }
    h
}

/// What a subject (Rust side or C side) produced for a request.
#[derive(Clone, Debug)]
pub enum Result3<O> {
    Ok(O),
    /// sanitizer report / assert / signal in the C worker (or panic in the Rust subject)
    Crash(CrashInfo),
    Timeout,
}

#[derive(Clone, Debug)]
pub struct CrashInfo {
    pub kind: String,
    pub detail: String,
}
