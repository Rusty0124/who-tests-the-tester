//! stb_image wire protocol with the C workers (opcodes, request fields) + the `Outcome` model shared by every subject.
//! Framing and the three-way result model are generic (`verimun_diff::protocol`).

pub use verimun_diff::protocol::{fnv, CrashInfo};

/// What a subject (Rust side or C side) produced for a request.
pub type Result3 = verimun_diff::protocol::Result3<Outcome>;

pub const SENT: i32 = -12345;

pub const OP_LOAD8: u8 = 0;
pub const OP_LOAD16: u8 = 1;
pub const OP_LOADF: u8 = 2;
pub const OP_INFO: u8 = 3;
pub const OP_IS16: u8 = 4;
pub const OP_ISHDR: u8 = 5;
pub const OP_ZLIB: u8 = 6;
pub const OP_GIF: u8 = 7;
pub const OP_ZLIB_BUF: u8 = 8;
/// Internal-function ops (family 255): size helpers (`aux` = which), `Ctx` primitive scripts, `convert_format`,
/// `hdr_to_ldr` / `ldr_to_hdr`. See `oracle/worker_core.h` (`special_op`).
pub const OP_HELPER: u8 = 10;
pub const OP_CTX: u8 = 11;
pub const OP_CONVFMT: u8 = 12;
pub const OP_CONVFMT16: u8 = 13;
pub const OP_H2L: u8 = 14;
pub const OP_L2H: u8 = 15;

pub const MODE_MEM: u8 = 0;
pub const MODE_CB: u8 = 1;
pub const MODE_FILE: u8 = 2;

pub const FLAG_FLIP: u8 = 1;
pub const FLAG_UNPREMUL: u8 = 2;
pub const FLAG_IPHONE: u8 = 4;

#[derive(Clone, Debug)]
pub struct Request {
    pub op: u8,
    pub req_comp: i8,
    pub flags: u8,
    pub mode: u8,
    /// l2h_gamma, l2h_scale, h2l_gamma (not inverted), h2l_scale (not inverted)
    pub gamma: [f32; 4],
    pub aux: i32,
    pub aux2: i32,
    /// callback read-size schedule (cycled); 0 = the stream ends here
    pub sched: Vec<u16>,
    pub data: Vec<u8>,
}

impl Request {
    pub fn new(op: u8, data: Vec<u8>) -> Request {
        Request {
            op,
            req_comp: 0,
            flags: 0,
            mode: MODE_MEM,
            gamma: [2.2, 1.0, 2.2, 1.0],
            aux: 0,
            aux2: 0,
            sched: vec![],
            data,
        }
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut p = Vec::with_capacity(self.data.len() + 64 + self.sched.len() * 2);
        p.extend_from_slice(&[self.op, self.req_comp as u8, self.flags, self.mode]);
        for g in self.gamma {
            p.extend_from_slice(&g.to_le_bytes());
        }
        p.extend_from_slice(&self.aux.to_le_bytes());
        p.extend_from_slice(&self.aux2.to_le_bytes());
        p.extend_from_slice(&(self.sched.len() as u32).to_le_bytes());
        for s in &self.sched {
            p.extend_from_slice(&s.to_le_bytes());
        }
        p.extend_from_slice(&(self.data.len() as u32).to_le_bytes());
        p.extend_from_slice(&self.data);
        verimun_diff::protocol::frame(p)
    }

    pub fn describe(&self) -> String {
        let op = match self.op {
            OP_LOAD8 => "load8",
            OP_LOAD16 => "load16",
            OP_LOADF => "loadf",
            OP_INFO => "info",
            OP_IS16 => "is16",
            OP_ISHDR => "ishdr",
            OP_ZLIB => "zlib",
            OP_GIF => "gif",
            OP_ZLIB_BUF => "zlibbuf",
            OP_HELPER => "helper",
            OP_CTX => "ctx",
            OP_CONVFMT => "convfmt",
            OP_CONVFMT16 => "convfmt16",
            OP_H2L => "h2l",
            OP_L2H => "l2h",
            _ => "?",
        };
        let mode = ["mem", "cb", "file"][self.mode as usize % 3];
        format!(
            "op={op} req_comp={} flip={} unprem={} iphone={} mode={mode} sched={:?} aux={} aux2={} len={}",
            self.req_comp,
            self.flags & FLAG_FLIP != 0,
            self.flags & FLAG_UNPREMUL != 0,
            self.flags & FLAG_IPHONE != 0,
            &self.sched[..self.sched.len().min(8)],
            self.aux,
            self.aux2,
            self.data.len()
        )
    }
}

/// Everything observable about one call.
#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    pub family: u8,
    /// A12: loader the C would select for this request (255 = not recorded); never compared.
    pub loader_family: u8,
    pub x: i32,
    pub y: i32,
    pub comp: i32,
    pub ret: i32,
    pub null_result: bool,
    pub reason: Option<Vec<u8>>,
    /// callbacks: bytes consumed from the source; FILE: ftell after the call; memory: -1
    pub src_pos: i64,
    pub data: Vec<u8>,
}

impl Outcome {
    pub fn decode(b: &[u8]) -> Option<Outcome> {
        let mut o = 0usize;
        let family = *b.first()?;
        o += 1;
        let loader_family = *b.get(o)?;
        o += 1;
        let i32at = |o: usize| -> Option<i32> {
            Some(i32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?))
        };
        let (x, y, comp, ret) = (i32at(o)?, i32at(o + 4)?, i32at(o + 8)?, i32at(o + 12)?);
        o += 16;
        let null_result = *b.get(o)? != 0;
        let has_reason = *b.get(o + 1)? != 0;
        o += 2;
        let rl = i32at(o)? as u32 as usize;
        o += 4;
        let reason = if has_reason {
            Some(b.get(o..o + rl)?.to_vec())
        } else {
            None
        };
        o += rl;
        let src_pos = i64::from_le_bytes(b.get(o..o + 8)?.try_into().ok()?);
        o += 8;
        let ol = i32at(o)? as u32 as usize;
        o += 4;
        let data = b.get(o..o + ol)?.to_vec();
        Some(Outcome {
            family,
            loader_family,
            x,
            y,
            comp,
            ret,
            null_result,
            reason,
            src_pos,
            data,
        })
    }

    pub fn summary(&self) -> String {
        format!(
            "fam={} x={} y={} comp={} ret={} null={} reason={:?} src_pos={} data_len={} data_hash={:016x}",
            self.family,
            self.x,
            self.y,
            self.comp,
            self.ret,
            self.null_result,
            self.reason.as_ref().map(|r| String::from_utf8_lossy(r).to_string()),
            self.src_pos,
            self.data.len(),
            fnv(&self.data)
        )
    }
}

impl verimun_diff::compare::Observed for Outcome {
    fn bytes(&self) -> &[u8] {
        &self.data
    }
    fn bytes_mut(&mut self) -> &mut [u8] {
        &mut self.data
    }
}
