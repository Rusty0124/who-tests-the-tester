//! Phase 3 T2 triage helper: replay one libFuzzer artifact (8 control bytes + payload, decoded exactly as
//! `fuzz/src/lib.rs::fuzz_one` does) through ONE side, in this process, so the caller can measure its peak RSS.
//!   p3_replay rust <file>   the Rust core in-process
//!   p3_replay c <file>      the plain (unsanitised, -O2 -fwrapv -DSTBI_NO_SIMD, calloc) C worker as a child process
use sbh::oracle::{Kind, Worker};
use sbh::protocol::*;
use sbh::subject::run_core;

const SCHED: [u16; 8] = [1, 2, 3, 7, 31, 128, 129, 1000];

fn request(data: &[u8]) -> Request {
    let op = match data[0] % 8 {
        0..=2 => OP_LOAD8,
        3 => OP_LOAD16,
        4 => OP_LOADF,
        5 => OP_INFO,
        6 => OP_IS16,
        _ => OP_ISHDR,
    };
    let mut req = Request::new(op, data[8..].to_vec());
    req.req_comp = (data[1] % 6) as i8;
    req.flags = data[2] & 7;
    req.mode = if data[3] & 1 == 0 { MODE_MEM } else { MODE_CB };
    if req.mode == MODE_CB {
        req.sched = (0..(data[4] % 4) as usize)
            .map(|i| SCHED[(data[5 + i] % 8) as usize])
            .collect();
    }
    req
}

fn show(o: &Outcome) -> String {
    format!(
        "family={} x={} y={} comp={} ret={} null={} reason={:?} pixel_bytes={} fnv={:016x}",
        o.family,
        o.x,
        o.y,
        o.comp,
        o.ret,
        o.null_result,
        o.reason.as_ref().map(|r| String::from_utf8_lossy(r).to_string()),
        o.data.len(),
        fnv(&o.data)
    )
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[2]).expect("read artifact");
    assert!(data.len() >= 8);
    let req = request(&data);
    println!("{}", req.describe());
    let res = match a[1].as_str() {
        "rust" => run_core(&req),
        "c" => Worker::new(Kind::ReleaseNoSimd, "p3replay")
            .expect("spawn C worker")
            .run(&req),
        _ => panic!("mode"),
    };
    match res {
        Result3::Ok(o) => println!("OK {}", show(&o)),
        Result3::Crash(c) => println!("CRASH {}: {}", c.kind, c.detail),
        Result3::Timeout => println!("TIMEOUT"),
    }
}
