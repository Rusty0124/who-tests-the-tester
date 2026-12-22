//! cJSON wire protocol with the C workers (opcodes, request fields) + the `Outcome` model shared by every subject.
//! Framing and the three-way result model are generic (`verimun_diff::protocol`). See `oracle/worker_core.h`.

pub use verimun_diff::protocol::{fnv, CrashInfo};

/// What a subject (Rust side or C side) produced for a request.
pub type Result3 = verimun_diff::protocol::Result3<Outcome>;

/// parse; the output is a dump of the DOM
pub const OP_PARSE: u8 = 0;
/// parse, then `cJSON_PrintUnformatted`
pub const OP_PRINT: u8 = 1;
/// parse, then `cJSON_Print`
pub const OP_PRINT_FMT: u8 = 2;
/// parse, then `cJSON_PrintBuffered(item, aux, flags & FLAG_FMT)`
pub const OP_PRINT_BUFFERED: u8 = 3;

pub const FLAG_REQUIRE_NULL: u8 = 1;
pub const FLAG_FMT: u8 = 2;

#[derive(Clone, Debug)]
pub struct Request {
    pub op: u8,
    pub flags: u8,
    pub aux: i32,
    pub data: Vec<u8>,
}

impl Request {
    pub fn new(op: u8, data: Vec<u8>) -> Request {
        Request {
            op,
            flags: 0,
            aux: 0,
            data,
        }
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut p = Vec::with_capacity(self.data.len() + 16);
        p.extend_from_slice(&[self.op, self.flags]);
        p.extend_from_slice(&self.aux.to_le_bytes());
        p.extend_from_slice(&(self.data.len() as u32).to_le_bytes());
        p.extend_from_slice(&self.data);
        verimun_diff::protocol::frame(p)
    }

    pub fn describe(&self) -> String {
        let op = match self.op {
            OP_PARSE => "parse",
            OP_PRINT => "print",
            OP_PRINT_FMT => "print_fmt",
            OP_PRINT_BUFFERED => "print_buffered",
            _ => "?",
        };
        format!(
            "op={op} require_null={} fmt={} aux={} len={}",
            self.flags & FLAG_REQUIRE_NULL != 0,
            self.flags & FLAG_FMT != 0,
            self.aux,
            self.data.len()
        )
    }
}

/// Everything observable about one call.
#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    /// 1 if the parse succeeded
    pub ret: i32,
    /// the op's final result is NULL
    pub null_result: bool,
    /// `*return_parse_end - value` (the error position on failure), -1 if unset
    pub end_off: i64,
    /// never set by the C; the Rust subjects report "not translated" here
    pub reason: Option<Vec<u8>>,
    /// DOM dump (parse) or printed text (print ops)
    pub out: Vec<u8>,
}

impl Outcome {
    pub fn decode(b: &[u8]) -> Option<Outcome> {
        let i32at = |o: usize| -> Option<i32> {
            Some(i32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?))
        };
        let ret = i32at(0)?;
        let null_result = *b.get(4)? != 0;
        let end_off = i64::from_le_bytes(b.get(5..13)?.try_into().ok()?);
        let has_reason = *b.get(13)? != 0;
        let rl = i32at(14)? as u32 as usize;
        let mut o = 18;
        let reason = has_reason.then(|| b.get(o..o + rl).map(|r| r.to_vec()));
        let reason = match reason {
            Some(None) => return None,
            Some(r) => r,
            None => None,
        };
        o += rl;
        let ol = i32at(o)? as u32 as usize;
        o += 4;
        let out = b.get(o..o + ol)?.to_vec();
        Some(Outcome {
            ret,
            null_result,
            end_off,
            reason,
            out,
        })
    }

    pub fn summary(&self) -> String {
        format!(
            "ret={} null={} end_off={} reason={:?} out_len={} out_hash={:016x}",
            self.ret,
            self.null_result,
            self.end_off,
            self.reason
                .as_ref()
                .map(|r| String::from_utf8_lossy(r).to_string()),
            self.out.len(),
            fnv(&self.out)
        )
    }
}

impl verimun_diff::compare::Observed for Outcome {
    fn bytes(&self) -> &[u8] {
        &self.out
    }
    fn bytes_mut(&mut self) -> &mut [u8] {
        &mut self.out
    }
}
