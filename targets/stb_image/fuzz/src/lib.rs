//! Differential fuzz driver: one input = 8 control bytes + payload. The same request goes to the upstream C
//! (in-process, ASan) and to the Rust core; any difference or Rust panic is a fuzz crash.
use sbh::compare::compare;
use sbh::protocol::*;
use sbh::subject::run_core;

extern "C" {
    fn sb_oracle_process(req: *const u8, len: u32, resp: *mut *const u8, rl: *mut usize) -> i32;
}

/// Run the C oracle in-process. `None` = the C library hit an assertion (reported as a C crash, not a diff).
pub fn c_run(req: &Request) -> Option<Outcome> {
    let msg = req.encode();
    let mut resp: *const u8 = std::ptr::null();
    let mut rl: usize = 0;
    // SAFETY: `msg[4..]` is the request payload of `msg.len() - 4` bytes; the C function only reads it. On success it
    // stores a pointer to its internal response buffer (valid until the next call) and its length, which we copy out
    // immediately below.
    let rc = unsafe { sb_oracle_process(msg[4..].as_ptr(), (msg.len() - 4) as u32, &mut resp, &mut rl) };
    if rc != 0 {
        return None;
    }
    // SAFETY: on success `resp` points to `rl` initialised bytes owned by the C side.
    let bytes = unsafe { std::slice::from_raw_parts(resp, rl) };
    Outcome::decode(bytes)
}

const SCHED: [u16; 8] = [1, 2, 3, 7, 31, 128, 129, 1000];

/// Families the target is about (C-detected family numbers, see harness::run::FAMILY_NAMES).
pub fn fuzz_one(data: &[u8], families: &[u8]) {
    if data.len() < 8 {
        return;
    }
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
        req.sched = (0..(data[4] % 4) as usize).map(|i| SCHED[(data[5 + i] % 8) as usize]).collect();
    }
    // cheap pre-filter with the (already differentially verified) format sniffing: do not run the C decoder of other families
    {
        let mut ctx = stb_image_core::Ctx::from_memory(&req.data, stb_image_core::Config::default());
        let fam = match stb_image_core::detect(&mut ctx) {
            stb_image_core::Family::Png => 0,
            stb_image_core::Family::Bmp => 1,
            stb_image_core::Family::Gif => 2,
            stb_image_core::Family::Psd => 3,
            stb_image_core::Family::Pic => 4,
            stb_image_core::Family::Jpeg => 5,
            stb_image_core::Family::Pnm => 6,
            stb_image_core::Family::Hdr => 7,
            stb_image_core::Family::Tga => 8,
            stb_image_core::Family::Unknown => 9,
        };
        if !families.contains(&fam) && !matches!(req.op, OP_INFO | OP_IS16 | OP_ISHDR) {
            return;
        }
    }
    let Some(c) = c_run(&req) else {
        // C assertion: the Rust side must still not panic
        if let Result3::Crash(ci) = run_core(&req) {
            panic!("Rust panicked where C asserted: {}", ci.detail);
        }
        return;
    };
    if !families.contains(&c.family) {
        return;
    }
    match run_core(&req) {
        Result3::Ok(r) => {
            let d = compare(&c, &r, true);
            if !d.is_empty() && !sbh::compare::is_cb_prefix_quirk(&req, &d, &c, &r) {
                panic!("DIVERGENCE {} | {}", req.describe(), d.join("; "));
            }
        }
        Result3::Crash(ci) => panic!("Rust panic: {} | {}", ci.detail, req.describe()),
        Result3::Timeout => panic!("timeout"),
    }
}
