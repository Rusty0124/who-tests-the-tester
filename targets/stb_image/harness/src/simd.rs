//! SIMD analysis: the same request through the SSE2 (default) and the scalar (`STBI_NO_SIMD`) sanitized C builds.
//! A difference means the C's own SSE2 path is not bit-identical to its scalar path ("implementation-defined in C").

use crate::cases::{corpus_requests, random_request};
use crate::compare::compare;
use crate::corpus::{repo_root, Item};
use crate::driver::Opts;
use crate::jpeggen;
use crate::oracle::{Kind, Worker};
use crate::pnggen;
use crate::protocol::*;
use crate::rng::Rng;
use std::sync::{Arc, Mutex};

#[derive(Default, Clone, Debug)]
pub struct SimdStats {
    pub compared: u64,
    pub identical: u64,
    pub different: u64,
    pub crash_mismatch: u64,
    pub samples: Vec<String>,
}

pub fn run_simd(a: &Opts, corpus: Arc<Vec<Item>>, generated: bool) -> SimdStats {
    let total = Arc::new(Mutex::new(SimdStats::default()));
    let repro = repo_root()
        .join("evidence/stb_image/divergences")
        .join(format!("{}_simd", a.label));
    let mut hs = vec![];
    for t in 0..a.threads {
        let (total, corpus, repro) = (total.clone(), corpus.clone(), repro.clone());
        let (seed, cases, nthreads) = (a.seed, a.cases, a.threads as u64);
        let label = format!("{}_simd{}", a.label, t);
        hs.push(std::thread::spawn(move || {
            let mut simd = Worker::new(Kind::AsanZero, &format!("{label}a")).expect("spawn");
            let mut scalar = Worker::new(Kind::NoSimdAsan, &format!("{label}b")).expect("spawn");
            let mut st = SimdStats::default();
            let mut rng = Rng::new(seed.wrapping_add(9000 + t as u64));
            let mut saved = 0;
            let mut check =
                |req: &Request, st: &mut SimdStats, simd: &mut Worker, scalar: &mut Worker| {
                    let (x, y) = (simd.run(req), scalar.run(req));
                    st.compared += 1;
                    match (&x, &y) {
                        (Result3::Ok(p), Result3::Ok(q)) => {
                            // only JPEG inputs can differ; compare everything
                            let d = compare(p, q, true);
                            if d.is_empty() {
                                st.identical += 1;
                            } else {
                                st.different += 1;
                                if saved < 40 {
                                    saved += 1;
                                    let _ = std::fs::create_dir_all(&repro);
                                    let name = format!("simd_{:016x}.bin", fnv(&req.data));
                                    let _ = std::fs::write(repro.join(&name), &req.data);
                                    if st.samples.len() < 40 {
                                        st.samples.push(format!(
                                            "{} | file={} | {}",
                                            req.describe(),
                                            name,
                                            d.join("; ")
                                        ));
                                    }
                                }
                            }
                        }
                        (Result3::Crash(_), Result3::Crash(_))
                        | (Result3::Timeout, Result3::Timeout) => st.identical += 1,
                        _ => {
                            st.crash_mismatch += 1;
                            if st.samples.len() < 40 {
                                let f = |r: &Result3| match r {
                                    Result3::Ok(o) => o.summary(),
                                    other => format!("{other:?}"),
                                };
                                let _ = std::fs::create_dir_all(&repro);
                                let name = format!("simdcrash_{:016x}.bin", fnv(&req.data));
                                let _ = std::fs::write(repro.join(&name), &req.data);
                                st.samples.push(format!(
                                    "CRASHMISMATCH {} | file={} | sse2: {} | scalar: {}",
                                    req.describe(),
                                    name,
                                    f(&x),
                                    f(&y)
                                ));
                            }
                        }
                    }
                };
            if !generated {
                for (i, it) in corpus.iter().enumerate() {
                    if i as u64 % nthreads != t as u64 || !it.data.starts_with(&jpeggen::SOI) {
                        continue;
                    }
                    for rq in corpus_requests(&it.data, &mut rng) {
                        check(&rq, &mut st, &mut simd, &mut scalar);
                    }
                }
            } else {
                let quota = cases / nthreads;
                let mut done = 0;
                while done < quota {
                    let max_dim = if rng.chance(1, 20) { 160 } else { 40 };
                    let spec = jpeggen::random_spec(&mut rng, max_dim);
                    let mut input = jpeggen::build(&mut rng, &spec);
                    if rng.chance(1, 3) {
                        input = jpeggen::mutate_jpeg(&mut rng, &input);
                    } else if rng.chance(1, 20) {
                        input = pnggen::mutate_bytes(&mut rng, &input);
                    }
                    for _ in 0..3 {
                        let rq = random_request(&input, &mut rng, false);
                        check(&rq, &mut st, &mut simd, &mut scalar);
                        done += 1;
                    }
                }
            }
            let mut g = total.lock().unwrap();
            g.compared += st.compared;
            g.identical += st.identical;
            g.different += st.different;
            g.crash_mismatch += st.crash_mismatch;
            for s in st.samples {
                if g.samples.len() < 40 {
                    g.samples.push(s);
                }
            }
        }));
    }
    for h in hs {
        h.join().ok();
    }
    let g = total.lock().unwrap().clone();
    g
}
