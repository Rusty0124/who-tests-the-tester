//! Input context: a faithful model of `stbi__context` (memory buffer or 128-byte-buffered callbacks),
//! the failure-reason side channel and the `int *x, *y, *comp` out-parameters.
//!
//! Faithfulness matters here: how many bytes a callback source has been asked for, and what is left
//! unread in the internal buffer (the C `stbi_load_from_file` seeks back by that amount), are observable.

/// User input callbacks (`stbi_io_callbacks`). Implementations must obey the C contract
/// (`read` returns 0..=buf.len()).
pub trait ByteSource {
    /// Read up to `buf.len()` bytes; return how many were stored (0 = end of data).
    fn read(&mut self, buf: &mut [u8]) -> usize;
    /// Skip `n` bytes (n > 0).
    fn skip(&mut self, n: i32);
    /// True once the end of the stream was reached.
    fn eof(&mut self) -> bool;
}

/// Why a load failed. `stbi_failure_reason()` is the C string of the *last* recorded reason, which is
/// NOT cleared by a successful call (global/thread-local state in C), so the core only records it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Msg(&'static str),
    /// `"XXXX PNG chunk not known"`; the C code patches the four chunk-type bytes into a static string.
    PngChunk([u8; 4]),
}

impl Reason {
    /// The bytes of the C string (up to, excluding, the first NUL).
    pub fn to_c_bytes(&self) -> Vec<u8> {
        match self {
            Reason::Msg(s) => s.as_bytes().to_vec(),
            Reason::PngChunk(c) => {
                let mut v = c.to_vec();
                v.extend_from_slice(b" PNG chunk not known");
                if let Some(p) = v.iter().position(|&b| b == 0) {
                    v.truncate(p);
                }
                v
            }
        }
    }
}

/// Marker for "this operation failed"; the reason (if any was set) lives in [`Ctx::reason`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Failed;

pub type Res<T> = Result<T, Failed>;

/// Process/thread configuration that the C code keeps in globals; passed explicitly here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Config {
    pub flip_vertically: bool,
    pub unpremultiply: bool,
    pub convert_iphone_png: bool,
    pub l2h_gamma: f32,
    pub l2h_scale: f32,
    pub h2l_gamma_i: f32,
    pub h2l_scale_i: f32,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            flip_vertically: false,
            unpremultiply: false,
            convert_iphone_png: false,
            l2h_gamma: 2.2,
            l2h_scale: 1.0,
            h2l_gamma_i: 1.0 / 2.2,
            h2l_scale_i: 1.0,
        }
    }
}

/// The `int *x, *y, *comp` out-parameters; `None` = the C code did not write them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OutParams {
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub comp: Option<i32>,
}

const BUFLEN: usize = 128;

pub struct Ctx<'a> {
    pub img_x: u32,
    pub img_y: u32,
    pub img_n: i32,
    pub img_out_n: i32,
    pub cfg: Config,
    /// Last failure reason set (C: `stbi__g_failure_reason`); `None` if nothing was set during this call.
    pub reason: Option<Reason>,
    pub out: OutParams,
    mem: &'a [u8],
    src: Option<&'a mut dyn ByteSource>,
    buf: [u8; BUFLEN],
    read_from_callbacks: bool,
    callback_already_read: i32,
    // positions are indices into `mem` (memory mode) or `buf` (callback mode); `img_buffer_original` is always 0.
    pos: usize,
    end: usize,
    orig_end: usize,
}

impl<'a> Ctx<'a> {
    /// `stbi__start_mem`
    pub fn from_memory(data: &'a [u8], cfg: Config) -> Ctx<'a> {
        Ctx {
            img_x: 0,
            img_y: 0,
            img_n: 0,
            img_out_n: 0,
            cfg,
            reason: None,
            out: OutParams::default(),
            mem: data,
            src: None,
            buf: [0; BUFLEN],
            read_from_callbacks: false,
            callback_already_read: 0,
            pos: 0,
            end: data.len(),
            orig_end: data.len(),
        }
    }

    /// `stbi__start_callbacks` (performs the first buffer refill, like C).
    pub fn from_callbacks(src: &'a mut dyn ByteSource, cfg: Config) -> Ctx<'a> {
        let mut c = Ctx {
            img_x: 0,
            img_y: 0,
            img_n: 0,
            img_out_n: 0,
            cfg,
            reason: None,
            out: OutParams::default(),
            mem: &[],
            src: Some(src),
            buf: [0; BUFLEN],
            read_from_callbacks: true,
            callback_already_read: 0,
            pos: 0,
            end: 0,
            orig_end: 0,
        };
        c.refill_buffer();
        c.orig_end = c.end;
        c
    }

    /// Record a failure reason (`stbi__err`).
    #[inline]
    pub fn err(&mut self, msg: &'static str) {
        self.reason = Some(Reason::Msg(msg));
    }

    /// `stbi__err` + failure.
    #[inline]
    pub fn fail<T>(&mut self, msg: &'static str) -> Res<T> {
        self.reason = Some(Reason::Msg(msg));
        Err(Failed)
    }

    /// Bytes fetched from the buffer but not yet consumed (C: `img_buffer_end - img_buffer`);
    /// `stbi_load_from_file` seeks the FILE back by this amount on success.
    pub fn unread(&self) -> i64 {
        self.end as i64 - self.pos as i64
    }

    #[inline]
    fn byte(&self, i: usize) -> u8 {
        if self.src.is_some() {
            self.buf[i]
        } else {
            self.mem[i]
        }
    }

    /// `stbi__refill_buffer`
    fn refill_buffer(&mut self) {
        let n = match self.src.as_mut() {
            Some(s) => s.read(&mut self.buf[..BUFLEN]).min(BUFLEN),
            None => 0,
        };
        self.callback_already_read = self.callback_already_read.wrapping_add(self.pos as i32);
        if n == 0 {
            // at end of file, behave like a memory buffer holding a single 0 byte
            self.read_from_callbacks = false;
            self.pos = 0;
            self.end = 1;
            self.buf[0] = 0;
        } else {
            self.pos = 0;
            self.end = n;
        }
    }

    /// `stbi__rewind`
    pub fn rewind(&mut self) {
        self.pos = 0;
        self.end = self.orig_end;
    }

    /// `stbi__get8`
    #[inline]
    pub fn get8(&mut self) -> u8 {
        if self.pos < self.end {
            let b = self.byte(self.pos);
            self.pos += 1;
            return b;
        }
        if self.read_from_callbacks {
            self.refill_buffer();
            let b = self.byte(self.pos);
            self.pos += 1;
            return b;
        }
        0
    }

    /// `stbi__at_eof`
    pub fn at_eof(&mut self) -> bool {
        if let Some(s) = self.src.as_mut() {
            if !s.eof() {
                return false;
            }
            // if feof() is true, check if buffer = end; special case: only the sentinel 0 byte is left
            if !self.read_from_callbacks {
                return true;
            }
        }
        self.pos >= self.end
    }

    /// `stbi__skip`
    pub fn skip(&mut self, n: i32) {
        if n == 0 {
            return;
        }
        if n < 0 {
            self.pos = self.end;
            return;
        }
        let n = n as usize;
        if let Some(s) = self.src.as_mut() {
            let blen = self.end - self.pos;
            if blen < n {
                self.pos = self.end;
                s.skip((n - blen) as i32);
                return;
            }
        }
        self.pos += n;
    }

    /// `stbi__getn`, appending the `n` bytes to `dst`. On failure `dst` may hold partial data.
    pub fn getn_extend(&mut self, dst: &mut Vec<u8>, n: usize) -> bool {
        if let Some(s) = self.src.as_mut() {
            let blen = self.end - self.pos;
            if blen < n {
                let start = dst.len();
                dst.extend_from_slice(&self.buf[self.pos..self.end]);
                if dst.try_reserve(n - blen).is_err() {
                    return false;
                }
                dst.resize(start + n, 0);
                let count = s.read(&mut dst[start + blen..start + n]);
                self.pos = self.end;
                return count == n - blen;
            }
            dst.extend_from_slice(&self.buf[self.pos..self.pos + n]);
            self.pos += n;
            return true;
        }
        if self.pos + n <= self.end {
            dst.extend_from_slice(&self.mem[self.pos..self.pos + n]);
            self.pos += n;
            true
        } else {
            false
        }
    }

    /// `stbi__getn` into a fixed slice.
    pub fn getn(&mut self, dst: &mut [u8]) -> bool {
        let n = dst.len();
        if let Some(s) = self.src.as_mut() {
            let blen = self.end - self.pos;
            if blen < n {
                dst[..blen].copy_from_slice(&self.buf[self.pos..self.end]);
                let count = s.read(&mut dst[blen..]);
                self.pos = self.end;
                return count == n - blen;
            }
            dst.copy_from_slice(&self.buf[self.pos..self.pos + n]);
            self.pos += n;
            return true;
        }
        if self.pos + n <= self.end {
            dst.copy_from_slice(&self.mem[self.pos..self.pos + n]);
            self.pos += n;
            true
        } else {
            false
        }
    }

    /// `stbi__get16be`
    pub fn get16be(&mut self) -> i32 {
        let z = self.get8() as i32;
        (z << 8) + self.get8() as i32
    }

    /// `stbi__get32be`
    pub fn get32be(&mut self) -> u32 {
        let z = self.get16be() as u32;
        (z << 16).wrapping_add(self.get16be() as u32)
    }

    /// `stbi__get16le`
    pub fn get16le(&mut self) -> i32 {
        let z = self.get8() as i32;
        z + ((self.get8() as i32) << 8)
    }

    /// `stbi__get32le`
    pub fn get32le(&mut self) -> u32 {
        let z = self.get16le() as u32;
        z.wrapping_add((self.get16le() as u32) << 16)
    }

    /// Bytes consumed so far including refilled buffers (`callback_already_read + img_buffer - original`).
    pub fn bytes_read_so_far(&self) -> i32 {
        self.callback_already_read.wrapping_add(self.pos as i32)
    }
}
