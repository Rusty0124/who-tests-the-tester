//! C-ABI shim exporting the public `stb_image.h` API (default configuration) on top of the safe Rust core.
//!
//! Everything process-global in the C library lives HERE (flip/unpremultiply/iPhone flags with their `_thread`
//! variants, HDR gamma/scale, the thread-local failure reason); the core is stateless and receives a
//! [`Config`] per call. Returned pixel buffers are `malloc`ed, so callers may `free()` them directly.
//!
//! Every `unsafe` block carries a `// SAFETY:` comment.

use stb_image_core as core;
use stb_image_core::{ByteSource, Config, Ctx, Reason};
use std::cell::Cell;
use std::collections::HashMap;
use std::ffi::{c_char, c_float, c_int, c_void, CString};
use std::sync::atomic::{AtomicI32, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};

/// Opaque C `FILE`.
#[repr(C)]
pub struct File {
    _private: [u8; 0],
}

const SEEK_SET: c_int = 0;
const SEEK_CUR: c_int = 1;
const EOF: c_int = -1;

extern "C" {
    fn malloc(n: usize) -> *mut c_void;
    fn free(p: *mut c_void);
    fn fopen(name: *const c_char, mode: *const c_char) -> *mut File;
    fn fclose(f: *mut File) -> c_int;
    fn fread(buf: *mut c_void, size: usize, n: usize, f: *mut File) -> usize;
    fn fseek(f: *mut File, off: i64, whence: c_int) -> c_int;
    fn ftell(f: *mut File) -> i64;
    fn fgetc(f: *mut File) -> c_int;
    fn ungetc(c: c_int, f: *mut File) -> c_int;
    fn feof(f: *mut File) -> c_int;
    fn ferror(f: *mut File) -> c_int;
}

/// `stbi_io_callbacks`
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IoCallbacks {
    pub read:
        Option<unsafe extern "C" fn(user: *mut c_void, data: *mut c_char, size: c_int) -> c_int>,
    pub skip: Option<unsafe extern "C" fn(user: *mut c_void, n: c_int)>,
    pub eof: Option<unsafe extern "C" fn(user: *mut c_void) -> c_int>,
}

// ---------------------------------------------------------------------------------------------
// process-global / thread-local configuration (the state the C library keeps in statics)

static FLIP_GLOBAL: AtomicI32 = AtomicI32::new(0);
static UNPREMUL_GLOBAL: AtomicI32 = AtomicI32::new(0);
static IPHONE_GLOBAL: AtomicI32 = AtomicI32::new(0);
static L2H_GAMMA: AtomicU32 = AtomicU32::new(0x400c_cccd); // 2.2f
static L2H_SCALE: AtomicU32 = AtomicU32::new(0x3f80_0000); // 1.0f
static H2L_GAMMA_I: AtomicU32 = AtomicU32::new(0x3ee8_ba2e); // 1/2.2f
static H2L_SCALE_I: AtomicU32 = AtomicU32::new(0x3f80_0000); // 1/1.0f

thread_local! {
    static FLIP_LOCAL: Cell<(i32, bool)> = const { Cell::new((0, false)) };
    static UNPREMUL_LOCAL: Cell<(i32, bool)> = const { Cell::new((0, false)) };
    static IPHONE_LOCAL: Cell<(i32, bool)> = const { Cell::new((0, false)) };
    static REASON: Cell<*const c_char> = const { Cell::new(std::ptr::null()) };
    static CHUNK_REASON: Cell<[u8; 32]> = const { Cell::new([0; 32]) };
}

fn effective(global: &AtomicI32, local: &'static std::thread::LocalKey<Cell<(i32, bool)>>) -> bool {
    let (v, set) = local.with(|c| c.get());
    (if set {
        v
    } else {
        global.load(Ordering::Relaxed)
    }) != 0
}

fn current_config() -> Config {
    let f = |a: &AtomicU32| f32::from_bits(a.load(Ordering::Relaxed));
    Config {
        flip_vertically: effective(&FLIP_GLOBAL, &FLIP_LOCAL),
        unpremultiply: effective(&UNPREMUL_GLOBAL, &UNPREMUL_LOCAL),
        convert_iphone_png: effective(&IPHONE_GLOBAL, &IPHONE_LOCAL),
        l2h_gamma: f(&L2H_GAMMA),
        l2h_scale: f(&L2H_SCALE),
        h2l_gamma_i: f(&H2L_GAMMA_I),
        h2l_scale_i: f(&H2L_SCALE_I),
    }
}

/// Interned, NUL-terminated copies of the (finite) set of static reason strings: the returned pointers stay valid
/// forever, like the string literals of the C library.
fn intern(s: &'static str) -> *const c_char {
    static TABLE: OnceLock<Mutex<HashMap<&'static str, usize>>> = OnceLock::new();
    let t = TABLE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut g = t.lock().unwrap_or_else(|e| e.into_inner());
    let p = *g.entry(s).or_insert_with(|| {
        Box::leak(CString::new(s).unwrap_or_default().into_boxed_c_str()).as_ptr() as usize
    });
    p as *const c_char
}

fn set_reason(r: Reason) {
    let p = match r {
        Reason::Msg(s) => intern(s),
        Reason::PngChunk(c) => {
            // C patches the chunk type into one static buffer shared by all threads (a data race);
            // here the buffer is per-thread (deliberate fix, see divergences.md D-3)
            let mut b = [0u8; 32];
            b[..4].copy_from_slice(&c);
            b[4..4 + 20].copy_from_slice(b" PNG chunk not known");
            CHUNK_REASON.with(|cell| {
                cell.set(b);
                cell.as_ptr() as *const c_char
            })
        }
    };
    REASON.with(|c| c.set(p));
}

/// Shim-only test hook (not part of the stb_image API): clears the thread's failure reason and `_thread` overrides.
#[no_mangle]
pub extern "C" fn stbi_shim_reset_state() {
    REASON.with(|c| c.set(std::ptr::null()));
    FLIP_LOCAL.with(|c| c.set((0, false)));
    UNPREMUL_LOCAL.with(|c| c.set((0, false)));
    IPHONE_LOCAL.with(|c| c.set((0, false)));
}

#[no_mangle]
pub extern "C" fn stbi_failure_reason() -> *const c_char {
    REASON.with(|c| c.get())
}

#[no_mangle]
pub extern "C" fn stbi_set_flip_vertically_on_load(flag: c_int) {
    FLIP_GLOBAL.store(flag, Ordering::Relaxed);
}
#[no_mangle]
pub extern "C" fn stbi_set_flip_vertically_on_load_thread(flag: c_int) {
    FLIP_LOCAL.with(|c| c.set((flag, true)));
}
#[no_mangle]
pub extern "C" fn stbi_set_unpremultiply_on_load(flag: c_int) {
    UNPREMUL_GLOBAL.store(flag, Ordering::Relaxed);
}
#[no_mangle]
pub extern "C" fn stbi_set_unpremultiply_on_load_thread(flag: c_int) {
    UNPREMUL_LOCAL.with(|c| c.set((flag, true)));
}
#[no_mangle]
pub extern "C" fn stbi_convert_iphone_png_to_rgb(flag: c_int) {
    IPHONE_GLOBAL.store(flag, Ordering::Relaxed);
}
#[no_mangle]
pub extern "C" fn stbi_convert_iphone_png_to_rgb_thread(flag: c_int) {
    IPHONE_LOCAL.with(|c| c.set((flag, true)));
}
#[no_mangle]
pub extern "C" fn stbi_ldr_to_hdr_gamma(gamma: c_float) {
    L2H_GAMMA.store(gamma.to_bits(), Ordering::Relaxed);
}
#[no_mangle]
pub extern "C" fn stbi_ldr_to_hdr_scale(scale: c_float) {
    L2H_SCALE.store(scale.to_bits(), Ordering::Relaxed);
}
#[no_mangle]
pub extern "C" fn stbi_hdr_to_ldr_gamma(gamma: c_float) {
    H2L_GAMMA_I.store((1.0 / gamma).to_bits(), Ordering::Relaxed);
}
#[no_mangle]
pub extern "C" fn stbi_hdr_to_ldr_scale(scale: c_float) {
    H2L_SCALE_I.store((1.0 / scale).to_bits(), Ordering::Relaxed);
}

/// # Safety
/// `p` must be NULL or a pointer returned by one of this library's allocating functions.
#[no_mangle]
pub unsafe extern "C" fn stbi_image_free(p: *mut c_void) {
    // SAFETY: `p` is NULL or a pointer obtained from this library's `malloc`-backed allocators (the documented
    // contract of stbi_image_free); free(NULL) is a no-op.
    unsafe { free(p) }
}

// ---------------------------------------------------------------------------------------------
// input adapters

struct CbSource {
    cb: IoCallbacks,
    user: *mut c_void,
}

impl ByteSource for CbSource {
    fn read(&mut self, buf: &mut [u8]) -> usize {
        let Some(read) = self.cb.read else { return 0 };
        let want = buf.len().min(c_int::MAX as usize);
        // SAFETY: the user supplied `read` callback is called with a writable buffer of `want` bytes, per the
        // stbi_io_callbacks contract; its return value is clamped to [0, want] before use.
        let n = unsafe { read(self.user, buf.as_mut_ptr() as *mut c_char, want as c_int) };
        n.clamp(0, want as c_int) as usize
    }
    fn skip(&mut self, n: i32) {
        if let Some(skip) = self.cb.skip {
            // SAFETY: user callback per the stbi_io_callbacks contract.
            unsafe { skip(self.user, n) }
        }
    }
    fn eof(&mut self) -> bool {
        match self.cb.eof {
            // SAFETY: user callback per the stbi_io_callbacks contract.
            Some(eof) => unsafe { eof(self.user) != 0 },
            None => true,
        }
    }
}

/// `stbi__stdio_callbacks` over a `FILE*`
struct FileSource(*mut File);

impl ByteSource for FileSource {
    fn read(&mut self, buf: &mut [u8]) -> usize {
        // SAFETY: `self.0` is a valid FILE* supplied by the caller of stbi_*_from_file; `buf` is writable for buf.len() bytes.
        unsafe { fread(buf.as_mut_ptr() as *mut c_void, 1, buf.len(), self.0) }
    }
    fn skip(&mut self, n: i32) {
        // SAFETY: valid FILE* (see read). The fgetc/ungetc pair resets feof() exactly like stbi__stdio_skip.
        unsafe {
            fseek(self.0, n as i64, SEEK_CUR);
            let ch = fgetc(self.0);
            if ch != EOF {
                ungetc(ch, self.0);
            }
        }
    }
    fn eof(&mut self) -> bool {
        // SAFETY: valid FILE* (see read).
        unsafe { feof(self.0) != 0 || ferror(self.0) != 0 }
    }
}

enum Input<'a> {
    Mem(*const u8, c_int),
    Cb(&'a IoCallbacks, *mut c_void),
    File(*mut File),
}

/// Out-parameter pointers (any may be NULL; the C code would crash on NULL x/y in the load functions).
#[derive(Clone, Copy)]
struct Outs {
    x: *mut c_int,
    y: *mut c_int,
    comp: *mut c_int,
}

fn no_outs() -> Outs {
    Outs {
        x: std::ptr::null_mut(),
        y: std::ptr::null_mut(),
        comp: std::ptr::null_mut(),
    }
}

/// Run `f` on a context over `input`; then publish the failure reason and the out-parameters. Returns the result
/// and the number of bytes still buffered (for the FILE* rewind).
fn run<R>(input: Input, outs: Outs, f: impl FnOnce(&mut Ctx) -> R) -> (R, i64) {
    let cfg = current_config();
    let finish = |ctx: &Ctx| {
        if let Some(r) = ctx.reason {
            set_reason(r);
        }
        // SAFETY: the out pointers are either NULL or valid `int*` supplied by the caller, as the stb_image API requires.
        unsafe {
            if let (Some(v), false) = (ctx.out.x, outs.x.is_null()) {
                *outs.x = v;
            }
            if let (Some(v), false) = (ctx.out.y, outs.y.is_null()) {
                *outs.y = v;
            }
            if let (Some(v), false) = (ctx.out.comp, outs.comp.is_null()) {
                *outs.comp = v;
            }
        }
    };
    match input {
        Input::Mem(p, len) => {
            let slice: &[u8] = if p.is_null() || len <= 0 {
                &[]
            } else {
                // SAFETY: the caller guarantees `p` points to `len` readable bytes (stbi_*_from_memory contract).
                unsafe { std::slice::from_raw_parts(p, len as usize) }
            };
            let mut ctx = Ctx::from_memory(slice, cfg);
            let r = f(&mut ctx);
            finish(&ctx);
            (r, 0)
        }
        Input::Cb(cb, user) => {
            let mut src = CbSource { cb: *cb, user };
            let mut ctx = Ctx::from_callbacks(&mut src, cfg);
            let r = f(&mut ctx);
            finish(&ctx);
            (r, 0)
        }
        Input::File(fp) => {
            let mut src = FileSource(fp);
            let mut ctx = Ctx::from_callbacks(&mut src, cfg);
            let r = f(&mut ctx);
            finish(&ctx);
            let unread = ctx.unread();
            (r, unread)
        }
    }
}

/// Copy decoded samples into a `malloc`ed block (so `free()` works). NULL on allocation failure.
fn to_malloc<T: Copy>(v: &[T]) -> *mut c_void {
    let bytes = std::mem::size_of_val(v);
    // SAFETY: malloc has no preconditions; size is at least 1 so that an empty image still yields a unique pointer.
    let p = unsafe { malloc(bytes.max(1)) };
    if !p.is_null() && bytes > 0 {
        // SAFETY: `p` is a fresh allocation of `bytes` bytes, `v` is `bytes` readable bytes, and they cannot overlap.
        unsafe { std::ptr::copy_nonoverlapping(v.as_ptr() as *const u8, p as *mut u8, bytes) };
    }
    p
}

fn alloc_fail() -> *mut c_void {
    set_reason(Reason::Msg("outofmem"));
    std::ptr::null_mut()
}

fn publish<T: Copy>(r: Option<Vec<T>>) -> *mut c_void {
    match r {
        None => std::ptr::null_mut(),
        Some(v) => {
            let p = to_malloc(&v);
            if p.is_null() {
                alloc_fail()
            } else {
                p
            }
        }
    }
}

/// After a FILE* load: "unget" the characters left in the IO buffer.
fn file_rewind_unread(fp: *mut File, unread: i64) {
    // SAFETY: `fp` is the valid FILE* the load just read from.
    unsafe {
        fseek(fp, -unread, SEEK_CUR);
    }
}

// ---------------------------------------------------------------------------------------------
// loading

type LoadFn<T> = fn(&mut Ctx, i32) -> Option<Vec<T>>;

fn load_generic<T: Copy>(
    input: Input,
    x: *mut c_int,
    y: *mut c_int,
    comp: *mut c_int,
    req: c_int,
    f: LoadFn<T>,
) -> *mut c_void {
    let is_file = if let Input::File(fp) = &input {
        Some(*fp)
    } else {
        None
    };
    let (r, unread) = run(input, Outs { x, y, comp }, |ctx| f(ctx, req));
    let ok = r.is_some();
    let p = publish(r);
    if let (Some(fp), true) = (is_file, ok) {
        file_rewind_unread(fp, unread);
    }
    p
}

// Mem/Cb/File variants for 8-bit, 16-bit and float

/// # Safety
/// `buffer` must point to `len` readable bytes; `x`, `y`, `comp` must be NULL or valid.
#[no_mangle]
pub unsafe extern "C" fn stbi_load_from_memory(
    buffer: *const u8,
    len: c_int,
    x: *mut c_int,
    y: *mut c_int,
    comp: *mut c_int,
    req: c_int,
) -> *mut u8 {
    load_generic::<u8>(Input::Mem(buffer, len), x, y, comp, req, core::load_u8) as *mut u8
}
/// # Safety
/// `clbk` must be a valid pointer to callbacks; see stb_image docs.
#[no_mangle]
pub unsafe extern "C" fn stbi_load_from_callbacks(
    clbk: *const IoCallbacks,
    user: *mut c_void,
    x: *mut c_int,
    y: *mut c_int,
    comp: *mut c_int,
    req: c_int,
) -> *mut u8 {
    if clbk.is_null() {
        return std::ptr::null_mut();
    }
    // SAFETY: non-NULL by the check above; the caller guarantees it points to a valid stbi_io_callbacks.
    let cb = unsafe { &*clbk };
    load_generic::<u8>(Input::Cb(cb, user), x, y, comp, req, core::load_u8) as *mut u8
}
/// # Safety
/// `f` must be a valid readable FILE*.
#[no_mangle]
pub unsafe extern "C" fn stbi_load_from_file(
    f: *mut File,
    x: *mut c_int,
    y: *mut c_int,
    comp: *mut c_int,
    req: c_int,
) -> *mut u8 {
    load_generic::<u8>(Input::File(f), x, y, comp, req, core::load_u8) as *mut u8
}
/// # Safety
/// `filename` must be NULL or a valid C string.
#[no_mangle]
pub unsafe extern "C" fn stbi_load(
    filename: *const c_char,
    x: *mut c_int,
    y: *mut c_int,
    comp: *mut c_int,
    req: c_int,
) -> *mut u8 {
    // SAFETY: filename validity is the caller's obligation (documented); "rb" is a valid NUL-terminated literal.
    let f = unsafe { fopen(filename, c"rb".as_ptr()) };
    if f.is_null() {
        set_reason(Reason::Msg("can't fopen"));
        return std::ptr::null_mut();
    }
    let r = load_generic::<u8>(Input::File(f), x, y, comp, req, core::load_u8) as *mut u8;
    // SAFETY: `f` was returned by fopen and is closed exactly once.
    unsafe { fclose(f) };
    r
}

/// # Safety
/// see [`stbi_load_from_memory`].
#[no_mangle]
pub unsafe extern "C" fn stbi_load_16_from_memory(
    buffer: *const u8,
    len: c_int,
    x: *mut c_int,
    y: *mut c_int,
    comp: *mut c_int,
    req: c_int,
) -> *mut u16 {
    load_generic::<u16>(Input::Mem(buffer, len), x, y, comp, req, core::load_u16) as *mut u16
}
/// # Safety
/// see [`stbi_load_from_callbacks`].
#[no_mangle]
pub unsafe extern "C" fn stbi_load_16_from_callbacks(
    clbk: *const IoCallbacks,
    user: *mut c_void,
    x: *mut c_int,
    y: *mut c_int,
    comp: *mut c_int,
    req: c_int,
) -> *mut u16 {
    if clbk.is_null() {
        return std::ptr::null_mut();
    }
    // SAFETY: non-NULL by the check above; the caller guarantees validity.
    let cb = unsafe { &*clbk };
    load_generic::<u16>(Input::Cb(cb, user), x, y, comp, req, core::load_u16) as *mut u16
}
/// # Safety
/// see [`stbi_load_from_file`].
#[no_mangle]
pub unsafe extern "C" fn stbi_load_from_file_16(
    f: *mut File,
    x: *mut c_int,
    y: *mut c_int,
    comp: *mut c_int,
    req: c_int,
) -> *mut u16 {
    load_generic::<u16>(Input::File(f), x, y, comp, req, core::load_u16) as *mut u16
}
/// # Safety
/// see [`stbi_load`].
#[no_mangle]
pub unsafe extern "C" fn stbi_load_16(
    filename: *const c_char,
    x: *mut c_int,
    y: *mut c_int,
    comp: *mut c_int,
    req: c_int,
) -> *mut u16 {
    // SAFETY: see stbi_load.
    let f = unsafe { fopen(filename, c"rb".as_ptr()) };
    if f.is_null() {
        set_reason(Reason::Msg("can't fopen"));
        return std::ptr::null_mut();
    }
    let r = load_generic::<u16>(Input::File(f), x, y, comp, req, core::load_u16) as *mut u16;
    // SAFETY: `f` came from fopen and is closed once.
    unsafe { fclose(f) };
    r
}

/// # Safety
/// see [`stbi_load_from_memory`].
#[no_mangle]
pub unsafe extern "C" fn stbi_loadf_from_memory(
    buffer: *const u8,
    len: c_int,
    x: *mut c_int,
    y: *mut c_int,
    comp: *mut c_int,
    req: c_int,
) -> *mut c_float {
    load_generic::<f32>(Input::Mem(buffer, len), x, y, comp, req, core::load_f32) as *mut c_float
}
/// # Safety
/// see [`stbi_load_from_callbacks`].
#[no_mangle]
pub unsafe extern "C" fn stbi_loadf_from_callbacks(
    clbk: *const IoCallbacks,
    user: *mut c_void,
    x: *mut c_int,
    y: *mut c_int,
    comp: *mut c_int,
    req: c_int,
) -> *mut c_float {
    if clbk.is_null() {
        return std::ptr::null_mut();
    }
    // SAFETY: non-NULL by the check above; the caller guarantees validity.
    let cb = unsafe { &*clbk };
    load_generic::<f32>(Input::Cb(cb, user), x, y, comp, req, core::load_f32) as *mut c_float
}
/// # Safety
/// see [`stbi_load_from_file`]. Note: like C, this does not rewind the FILE* after a float load.
#[no_mangle]
pub unsafe extern "C" fn stbi_loadf_from_file(
    f: *mut File,
    x: *mut c_int,
    y: *mut c_int,
    comp: *mut c_int,
    req: c_int,
) -> *mut c_float {
    let (r, _unread) = run(Input::File(f), Outs { x, y, comp }, |ctx| {
        core::load_f32(ctx, req)
    });
    publish(r) as *mut c_float
}
/// # Safety
/// see [`stbi_load`].
#[no_mangle]
pub unsafe extern "C" fn stbi_loadf(
    filename: *const c_char,
    x: *mut c_int,
    y: *mut c_int,
    comp: *mut c_int,
    req: c_int,
) -> *mut c_float {
    // SAFETY: see stbi_load.
    let f = unsafe { fopen(filename, c"rb".as_ptr()) };
    if f.is_null() {
        set_reason(Reason::Msg("can't fopen"));
        return std::ptr::null_mut();
    }
    // SAFETY: `f` is a valid FILE* just opened.
    let r = unsafe { stbi_loadf_from_file(f, x, y, comp, req) };
    // SAFETY: `f` came from fopen and is closed once.
    unsafe { fclose(f) };
    r
}

/// # Safety
/// see [`stbi_load_from_memory`]; `delays`, `x`, `y`, `z`, `comp` must be NULL or valid.
#[no_mangle]
pub unsafe extern "C" fn stbi_load_gif_from_memory(
    _buffer: *const u8,
    _len: c_int,
    _delays: *mut *mut c_int,
    _x: *mut c_int,
    _y: *mut c_int,
    _z: *mut c_int,
    _comp: *mut c_int,
    _req: c_int,
) -> *mut u8 {
    set_reason(Reason::Msg("not translated"));
    std::ptr::null_mut()
}

// ---------------------------------------------------------------------------------------------
// info / is_hdr / is_16_bit

fn info_generic(input: Input, x: *mut c_int, y: *mut c_int, comp: *mut c_int) -> c_int {
    let file = if let Input::File(fp) = &input {
        Some(*fp)
    } else {
        None
    };
    let pos = match file {
        // SAFETY: valid FILE* supplied by the caller.
        Some(fp) => unsafe { ftell(fp) },
        None => 0,
    };
    let (r, _) = run(input, Outs { x, y, comp }, core::info);
    if let Some(fp) = file {
        // SAFETY: valid FILE* supplied by the caller.
        unsafe { fseek(fp, pos, SEEK_SET) };
    }
    r as c_int
}

fn flag_generic(input: Input, f: fn(&mut Ctx) -> bool) -> c_int {
    let file = if let Input::File(fp) = &input {
        Some(*fp)
    } else {
        None
    };
    let pos = match file {
        // SAFETY: valid FILE* supplied by the caller.
        Some(fp) => unsafe { ftell(fp) },
        None => 0,
    };
    let (r, _) = run(input, no_outs(), f);
    if let Some(fp) = file {
        // SAFETY: valid FILE* supplied by the caller.
        unsafe { fseek(fp, pos, SEEK_SET) };
    }
    r as c_int
}

/// # Safety
/// see [`stbi_load_from_memory`].
#[no_mangle]
pub unsafe extern "C" fn stbi_info_from_memory(
    buffer: *const u8,
    len: c_int,
    x: *mut c_int,
    y: *mut c_int,
    comp: *mut c_int,
) -> c_int {
    info_generic(Input::Mem(buffer, len), x, y, comp)
}
/// # Safety
/// see [`stbi_load_from_callbacks`].
#[no_mangle]
pub unsafe extern "C" fn stbi_info_from_callbacks(
    clbk: *const IoCallbacks,
    user: *mut c_void,
    x: *mut c_int,
    y: *mut c_int,
    comp: *mut c_int,
) -> c_int {
    if clbk.is_null() {
        return 0;
    }
    // SAFETY: non-NULL by the check above; the caller guarantees validity.
    let cb = unsafe { &*clbk };
    info_generic(Input::Cb(cb, user), x, y, comp)
}
/// # Safety
/// see [`stbi_load_from_file`].
#[no_mangle]
pub unsafe extern "C" fn stbi_info_from_file(
    f: *mut File,
    x: *mut c_int,
    y: *mut c_int,
    comp: *mut c_int,
) -> c_int {
    info_generic(Input::File(f), x, y, comp)
}
/// # Safety
/// see [`stbi_load`].
#[no_mangle]
pub unsafe extern "C" fn stbi_info(
    filename: *const c_char,
    x: *mut c_int,
    y: *mut c_int,
    comp: *mut c_int,
) -> c_int {
    // SAFETY: see stbi_load.
    let f = unsafe { fopen(filename, c"rb".as_ptr()) };
    if f.is_null() {
        set_reason(Reason::Msg("can't fopen"));
        return 0;
    }
    let r = info_generic(Input::File(f), x, y, comp);
    // SAFETY: `f` came from fopen and is closed once.
    unsafe { fclose(f) };
    r
}

/// # Safety
/// see [`stbi_load_from_memory`].
#[no_mangle]
pub unsafe extern "C" fn stbi_is_16_bit_from_memory(buffer: *const u8, len: c_int) -> c_int {
    flag_generic(Input::Mem(buffer, len), core::is_16bit)
}
/// # Safety
/// see [`stbi_load_from_callbacks`].
#[no_mangle]
pub unsafe extern "C" fn stbi_is_16_bit_from_callbacks(
    clbk: *const IoCallbacks,
    user: *mut c_void,
) -> c_int {
    if clbk.is_null() {
        return 0;
    }
    // SAFETY: non-NULL by the check above; the caller guarantees validity.
    let cb = unsafe { &*clbk };
    flag_generic(Input::Cb(cb, user), core::is_16bit)
}
/// # Safety
/// see [`stbi_load_from_file`].
#[no_mangle]
pub unsafe extern "C" fn stbi_is_16_bit_from_file(f: *mut File) -> c_int {
    flag_generic(Input::File(f), core::is_16bit)
}
/// # Safety
/// see [`stbi_load`].
#[no_mangle]
pub unsafe extern "C" fn stbi_is_16_bit(filename: *const c_char) -> c_int {
    // SAFETY: see stbi_load.
    let f = unsafe { fopen(filename, c"rb".as_ptr()) };
    if f.is_null() {
        set_reason(Reason::Msg("can't fopen"));
        return 0;
    }
    let r = flag_generic(Input::File(f), core::is_16bit);
    // SAFETY: `f` came from fopen and is closed once.
    unsafe { fclose(f) };
    r
}

/// # Safety
/// see [`stbi_load_from_memory`].
#[no_mangle]
pub unsafe extern "C" fn stbi_is_hdr_from_memory(buffer: *const u8, len: c_int) -> c_int {
    flag_generic(Input::Mem(buffer, len), core::is_hdr)
}
/// # Safety
/// see [`stbi_load_from_callbacks`].
#[no_mangle]
pub unsafe extern "C" fn stbi_is_hdr_from_callbacks(
    clbk: *const IoCallbacks,
    user: *mut c_void,
) -> c_int {
    if clbk.is_null() {
        return 0;
    }
    // SAFETY: non-NULL by the check above; the caller guarantees validity.
    let cb = unsafe { &*clbk };
    flag_generic(Input::Cb(cb, user), core::is_hdr)
}
/// # Safety
/// see [`stbi_load_from_file`].
#[no_mangle]
pub unsafe extern "C" fn stbi_is_hdr_from_file(f: *mut File) -> c_int {
    flag_generic(Input::File(f), core::is_hdr)
}
/// # Safety
/// see [`stbi_load`].
#[no_mangle]
pub unsafe extern "C" fn stbi_is_hdr(filename: *const c_char) -> c_int {
    // SAFETY: see stbi_load.
    let f = unsafe { fopen(filename, c"rb".as_ptr()) };
    if f.is_null() {
        return 0; // like C: no failure reason is set
    }
    let r = flag_generic(Input::File(f), core::is_hdr);
    // SAFETY: `f` came from fopen and is closed once.
    unsafe { fclose(f) };
    r
}

// ---------------------------------------------------------------------------------------------
// zlib

fn zlib_publish(out: Option<Vec<u8>>, outlen: *mut c_int) -> *mut c_char {
    match out {
        None => std::ptr::null_mut(),
        Some(v) => {
            let p = to_malloc(&v);
            if p.is_null() {
                return std::ptr::null_mut();
            }
            if !outlen.is_null() {
                // SAFETY: `outlen` is NULL or a valid int* (API contract); checked non-NULL above.
                unsafe { *outlen = v.len() as c_int };
            }
            p as *mut c_char
        }
    }
}

fn zlib_slice<'a>(buffer: *const c_char, len: c_int) -> &'a [u8] {
    if buffer.is_null() || len <= 0 {
        &[]
    } else {
        // SAFETY: caller guarantees `buffer` points to `len` readable bytes (stbi_zlib_decode_* contract).
        unsafe { std::slice::from_raw_parts(buffer as *const u8, len as usize) }
    }
}

fn zlib_malloc(
    buffer: *const c_char,
    len: c_int,
    initial: c_int,
    outlen: *mut c_int,
    header: bool,
) -> *mut c_char {
    let mut reason = None;
    let r = core::zlib_decode_malloc_guesssize_headerflag(
        zlib_slice(buffer, len),
        initial,
        header,
        &mut reason,
    );
    if let Some(r) = reason {
        set_reason(r);
    }
    zlib_publish(r, outlen)
}

fn zlib_into(
    obuffer: *mut c_char,
    olen: c_int,
    ibuffer: *const c_char,
    ilen: c_int,
    header: bool,
) -> c_int {
    let mut reason = None;
    let (out, ok) = core::zlib_decode_buffer(
        zlib_slice(ibuffer, ilen),
        olen.max(0) as usize,
        header,
        &mut reason,
    );
    if let Some(r) = reason {
        set_reason(r);
    }
    if !obuffer.is_null() && !out.is_empty() {
        // SAFETY: the decoder never produces more than `olen` bytes (non-expandable output) and the caller guarantees
        // `obuffer` has room for `olen` bytes.
        unsafe { std::ptr::copy_nonoverlapping(out.as_ptr(), obuffer as *mut u8, out.len()) };
    }
    if ok {
        out.len() as c_int
    } else {
        -1
    }
}

/// # Safety
/// `buffer`/`len` as in stbi_zlib_decode_malloc; `outlen` NULL or valid.
#[no_mangle]
pub unsafe extern "C" fn stbi_zlib_decode_malloc_guesssize(
    buffer: *const c_char,
    len: c_int,
    initial_size: c_int,
    outlen: *mut c_int,
) -> *mut c_char {
    zlib_malloc(buffer, len, initial_size, outlen, true)
}
/// # Safety
/// see [`stbi_zlib_decode_malloc_guesssize`].
#[no_mangle]
pub unsafe extern "C" fn stbi_zlib_decode_malloc_guesssize_headerflag(
    buffer: *const c_char,
    len: c_int,
    initial_size: c_int,
    outlen: *mut c_int,
    parse_header: c_int,
) -> *mut c_char {
    zlib_malloc(buffer, len, initial_size, outlen, parse_header != 0)
}
/// # Safety
/// see [`stbi_zlib_decode_malloc_guesssize`].
#[no_mangle]
pub unsafe extern "C" fn stbi_zlib_decode_malloc(
    buffer: *const c_char,
    len: c_int,
    outlen: *mut c_int,
) -> *mut c_char {
    zlib_malloc(buffer, len, 16384, outlen, true)
}
/// # Safety
/// `obuffer` must have room for `olen` bytes; `ibuffer` must hold `ilen` readable bytes.
#[no_mangle]
pub unsafe extern "C" fn stbi_zlib_decode_buffer(
    obuffer: *mut c_char,
    olen: c_int,
    ibuffer: *const c_char,
    ilen: c_int,
) -> c_int {
    zlib_into(obuffer, olen, ibuffer, ilen, true)
}
/// # Safety
/// see [`stbi_zlib_decode_malloc_guesssize`].
#[no_mangle]
pub unsafe extern "C" fn stbi_zlib_decode_noheader_malloc(
    buffer: *const c_char,
    len: c_int,
    outlen: *mut c_int,
) -> *mut c_char {
    zlib_malloc(buffer, len, 16384, outlen, false)
}
/// # Safety
/// see [`stbi_zlib_decode_buffer`].
#[no_mangle]
pub unsafe extern "C" fn stbi_zlib_decode_noheader_buffer(
    obuffer: *mut c_char,
    olen: c_int,
    ibuffer: *const c_char,
    ilen: c_int,
) -> c_int {
    zlib_into(obuffer, olen, ibuffer, ilen, false)
}
