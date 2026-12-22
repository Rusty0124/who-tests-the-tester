//! Target-independent comparison rules. The field-by-field comparison itself belongs to the target (it knows what an
//! outcome contains); what is generic is the fail-closed treatment of C results that depend on uninitialised memory.

/// An outcome with an output byte buffer (pixels, decoded stream, ...) that may depend on uninitialised C memory.
pub trait Observed: Clone {
    fn bytes(&self) -> &[u8];
    fn bytes_mut(&mut self) -> &mut [u8];
}

/// Fail-closed handling of C results that depend on uninitialised memory.
///
/// `zero` is the C result with zero-initialised memory (the primary oracle), `pattern` the same C build with
/// pattern-initialised memory. Where the two disagree, the C value is unspecified, so those output bytes (and only
/// those) are excluded from the comparison with `rust`. Every other byte and every scalar field must still equal the
/// zero-initialised C result under `compare`. Returns the remaining differences (empty = the divergence is entirely
/// explained by uninitialised C memory) and the number of excluded bytes. If the buffers differ in length there is no
/// positional evidence, nothing is excluded.
pub fn compare_outside_uninit<O: Observed>(
    zero: &O,
    pattern: &O,
    rust: &O,
    compare: impl Fn(&O, &O) -> Vec<String>,
) -> (Vec<String>, u64) {
    if zero.bytes().len() != pattern.bytes().len() || zero.bytes().len() != rust.bytes().len() {
        return (compare(zero, rust), 0);
    }
    let (mut z, mut r) = (zero.clone(), rust.clone());
    let mut masked = 0u64;
    for i in 0..z.bytes().len() {
        if zero.bytes()[i] != pattern.bytes()[i] {
            z.bytes_mut()[i] = 0;
            r.bytes_mut()[i] = 0;
            masked += 1;
        }
    }
    (compare(&z, &r), masked)
}
