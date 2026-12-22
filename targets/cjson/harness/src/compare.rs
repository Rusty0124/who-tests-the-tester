//! Field-by-field comparison of two outcomes.

use crate::protocol::*;

/// Returns the list of differing fields (empty = identical).
pub fn compare(c: &Outcome, r: &Outcome) -> Vec<String> {
    let mut d = vec![];
    if c.ret != r.ret {
        d.push(format!("ret c={} rust={}", c.ret, r.ret));
    }
    if c.null_result != r.null_result {
        d.push(format!(
            "null_result c={} rust={}",
            c.null_result, r.null_result
        ));
    }
    if c.end_off != r.end_off {
        d.push(format!("end_off c={} rust={}", c.end_off, r.end_off));
    }
    if c.reason != r.reason {
        let f = |o: &Option<Vec<u8>>| o.as_ref().map(|v| String::from_utf8_lossy(v).to_string());
        d.push(format!(
            "reason c={:?} rust={:?}",
            f(&c.reason),
            f(&r.reason)
        ));
    }
    if c.out != r.out {
        let first = c.out.iter().zip(r.out.iter()).position(|(a, b)| a != b);
        d.push(format!(
            "out len c={} rust={} first_diff={:?} hash c={:016x} rust={:016x}",
            c.out.len(),
            r.out.len(),
            first,
            fnv(&c.out),
            fnv(&r.out)
        ));
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    fn o() -> Outcome {
        Outcome {
            ret: 1,
            null_result: false,
            end_off: 2,
            reason: None,
            out: b"{}".to_vec(),
        }
    }

    #[test]
    fn every_field_is_compared() {
        assert!(compare(&o(), &o()).is_empty());
        let muts: [fn(&mut Outcome); 5] = [
            |x| x.ret = 0,
            |x| x.null_result = true,
            |x| x.end_off = 3,
            |x| x.reason = Some(b"not translated".to_vec()),
            |x| x.out.push(b' '),
        ];
        for m in muts {
            let mut r = o();
            m(&mut r);
            assert_eq!(compare(&o(), &r).len(), 1, "{r:?}");
        }
    }
}
