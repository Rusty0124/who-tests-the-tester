/* Persistent differential-test worker. Speaks a binary request/response protocol on stdin/stdout.
 *
 * Built in two flavours:
 *   (default)   the upstream C implementation is compiled INTO this TU (so internal state can be reset per case)
 *   -DUSE_SHIM  only the public header declarations are used and the Rust shim is linked instead
 *
 * Request (little endian):  u32 len | payload
 *   payload: u8 op | i8 req_comp | u8 flags(1=flip,2=unpremultiply,4=iphone) | u8 mode(0 mem,1 callbacks,2 FILE)
 *            | f32 l2h_gamma, l2h_scale, h2l_gamma, h2l_scale | i32 aux | i32 aux2
 *            | u32 nsched | u16 sched[nsched] | u32 data_len | data
 * Response: u32 len | payload
 *   payload: u8 family | i32 x,y,comp | i32 ret | u8 null_result | u8 has_reason | u32 reason_len | reason
 *            | i64 src_pos | u32 out_len | out bytes
 */
#define _GNU_SOURCE
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <math.h>

#ifdef USE_SHIM
#include "stb_image.h"          /* public declarations only */
extern void stbi_shim_reset_state(void);
#else
#define STB_IMAGE_IMPLEMENTATION
#include "stb_image.h"
#endif

enum { OP_LOAD8, OP_LOAD16, OP_LOADF, OP_INFO, OP_IS16, OP_ISHDR, OP_ZLIB, OP_GIF, OP_ZLIB_BUF, OP_FAMILY,
       OP_HELPER, OP_CTX, OP_CONVFMT, OP_CONVFMT16, OP_H2L, OP_L2H };
#define SENT (-12345)

static void readn(void *p, size_t n) {
  uint8_t *b = p;
  while (n) { ssize_t r = read(0, b, n); if (r <= 0) _exit(0); b += r; n -= (size_t)r; }
}
static void writen(const void *p, size_t n) {
  const uint8_t *b = p;
  while (n) { ssize_t r = write(1, b, n); if (r <= 0) _exit(3); b += r; n -= (size_t)r; }
}

typedef struct { const uint8_t *data; size_t len, pos; uint16_t *sched; uint32_t nsched, k; int hit_end; } Src;
static int cb_read(void *u, char *buf, int size) {
  Src *s = u; size_t want = (size_t)size;
  if (s->nsched) {
    uint16_t lim = s->sched[s->k % s->nsched]; s->k++;
    if (lim == 0) { s->len = s->pos; s->hit_end = 1; return 0; }   /* the stream ends here */
    if (want > lim) want = lim;
  }
  size_t avail = s->len - s->pos;
  if ((size_t)size > avail) s->hit_end = 1;      /* stdio-like: eof only once a read ran past the end */
  if (want > avail) want = avail;
  memcpy(buf, s->data + s->pos, want); s->pos += want;
  return (int)want;
}
static void cb_skip(void *u, int n) {
  Src *s = u; size_t avail = s->len - s->pos;
  if ((size_t)n >= avail) { s->pos = s->len; s->hit_end = 1; } else s->pos += (size_t)n;
}
static int cb_eof(void *u) { Src *s = u; return s->hit_end; }

#ifndef USE_SHIM
static int family_of(const uint8_t *d, size_t len) {
  stbi__context s; stbi__start_mem(&s, d, (int)len);
  if (stbi__png_test(&s)) return 0;
  if (stbi__bmp_test(&s)) return 1;
  if (stbi__gif_test(&s)) return 2;
  if (stbi__psd_test(&s)) return 3;
  if (stbi__pic_test(&s)) return 4;
  if (stbi__jpeg_test(&s)) return 5;
  if (stbi__pnm_test(&s)) return 6;
  if (stbi__hdr_test(&s)) return 7;
  if (stbi__tga_test(&s)) return 8;
  return 9;
}
#endif

#ifndef USE_SHIM
/* A12: the loader stb would select for THIS request reader (same tests, same order, same schedule).
   Reported as a separate payload byte and never compared, so it cannot move the family field or
   the per-family attribution. stb_image.h itself cannot be instrumented: it is a read-only upstream
   copy checked byte-for-byte against vendor-src. */
static int family_of_reader(int mode, const uint8_t *d, size_t len, const uint16_t *sched, uint32_t nsched, FILE *f) {
  stbi__context s;
  Src src;
  stbi_io_callbacks cbs = { cb_read, cb_skip, cb_eof };
  if (mode == 0) {
    stbi__start_mem(&s, d, (int)len);
  } else if (mode == 1) {
    src = (Src){ d, len, 0, sched, nsched, 0, 0 };
    stbi__start_callbacks(&s, &cbs, &src);
  } else {
    rewind(f);
    stbi__start_file(&s, f);
  }
  int fam = 9;
  if (stbi__png_test(&s)) fam = 0;
  else if (stbi__bmp_test(&s)) fam = 1;
  else if (stbi__gif_test(&s)) fam = 2;
  else if (stbi__psd_test(&s)) fam = 3;
  else if (stbi__pic_test(&s)) fam = 4;
  else if (stbi__jpeg_test(&s)) fam = 5;
  else if (stbi__pnm_test(&s)) fam = 6;
  else if (stbi__hdr_test(&s)) fam = 7;
  else if (stbi__tga_test(&s)) fam = 8;
  /* A12 fix: the probe leaves the FILE mid-stream, so the real load would start at the wrong offset
     (latent for any file-mode run). Always rewind in file mode before returning. */
  if (mode == 2) rewind(f);
  return fam;
}
#endif
static uint8_t *obuf; static size_t ocap;
static void ensure(size_t n) { if (n > ocap) { ocap = n * 2 + 4096; obuf = realloc(obuf, ocap); if (!obuf) abort(); } }


static uint8_t *rbuf; static size_t rlen, rcap;
static void rbuf_reset(void) { rlen = 0; }
static void rbuf_add(const void *p, size_t n) {
  if (rlen + n > rcap) { rcap = (rlen + n) * 2 + 4096; rbuf = realloc(rbuf, rcap); if (!rbuf) abort(); }
  memcpy(rbuf + rlen, p, n); rlen += n;
}


#ifndef USE_SHIM
/* ---- internal-function ops (differential tests of static helpers; only meaningful with the real implementation) ---- */
static void emit_simple(int ret, int nullres, const char *reason, int64_t srcpos, const void *out, uint32_t olen) {
  uint32_t rl = reason ? (uint32_t)strlen(reason) : 0;
  uint8_t hdr[64]; size_t h = 0; int x = SENT, y = SENT, comp = SENT; uint8_t family = 255;
  hdr[h++] = family;
  hdr[h++] = 255; /* A8 INVALID fix: every reply carries the loader_family byte; internal ops have no loader (255). */
  memcpy(hdr + h, &x, 4); h += 4; memcpy(hdr + h, &y, 4); h += 4; memcpy(hdr + h, &comp, 4); h += 4;
  memcpy(hdr + h, &ret, 4); h += 4;
  hdr[h++] = (uint8_t)nullres; hdr[h++] = reason != NULL;
  memcpy(hdr + h, &rl, 4); h += 4;
  uint32_t total = (uint32_t)(h + rl + 8 + 4 + olen);
  rbuf_reset(); rbuf_add(&total, 4); rbuf_add(hdr, h); if (rl) rbuf_add(reason, rl);
  rbuf_add(&srcpos, 8); rbuf_add(&olen, 4); if (olen) rbuf_add(out, olen);
}
static const int ctx_skip_tbl[12] = { 0, 1, 2, 5, 100, 127, 128, 129, 200, 300, -1, -7 };
static const int ctx_getn_tbl[10] = { 0, 1, 2, 7, 64, 127, 128, 129, 200, 300 };
static uint8_t *tr; static size_t trlen, trcap;
static void tr_add(const void *p, size_t n) {
  if (trlen + n > trcap) { trcap = (trlen + n) * 2 + 256; tr = realloc(tr, trcap); if (!tr) abort(); }
  memcpy(tr + trlen, p, n); trlen += n;
}
static void tr_i64(int64_t v) { tr_add(&v, 8); }

/* aux = script length in bytes (2 bytes per step: opcode, argument); data = script ++ stream */
static void special_ctx(uint8_t mode, int32_t aux, const uint8_t *data, uint32_t dlen, uint16_t *sched, uint32_t nsched) {
  uint32_t slen = (uint32_t)aux; if (slen > dlen) slen = dlen;
  const uint8_t *script = data, *stream = data + slen; size_t n = dlen - slen;
  Src src = { stream, n, 0, sched, nsched, 0, 0 };
  stbi_io_callbacks cbs = { cb_read, cb_skip, cb_eof };
  stbi__context s;
  if (mode == 1) stbi__start_callbacks(&s, &cbs, &src); else stbi__start_mem(&s, stream, (int)n);
  trlen = 0;
  for (uint32_t i = 0; i + 1 < slen; i += 2) {
    uint8_t op = script[i], a = script[i + 1];
    switch (op % 11) {
    case 0: tr_i64(stbi__get8(&s)); break;
    case 1: tr_i64(stbi__get16be(&s)); break;
    case 2: tr_i64(stbi__get32be(&s)); break;
    case 3: tr_i64(stbi__get16le(&s)); break;
    case 4: tr_i64(stbi__get32le(&s)); break;
    case 5: stbi__skip(&s, ctx_skip_tbl[a % 12]); tr_i64(-777); break;
    case 6: case 10: {
      int len = ctx_getn_tbl[a % 10]; uint8_t b[300]; memset(b, 0xA5, sizeof b);
      int r = stbi__getn(&s, b, len); tr_i64(r);
      if (r || op % 11 == 6) tr_add(b, (size_t)len);
      break; }
    case 7: tr_i64(stbi__at_eof(&s)); break;
    case 8: tr_i64((int64_t)(s.callback_already_read + (int)(s.img_buffer - s.img_buffer_original))); break;
    case 9: tr_i64((int64_t)(s.img_buffer_end - s.img_buffer)); break;
    }
  }
  emit_simple(0, 0, NULL, mode == 1 ? (int64_t)src.pos : -1, tr, (uint32_t)trlen);
}

static void special_op(uint8_t op, int8_t req_comp, uint8_t mode, int32_t aux, int32_t aux2, const uint8_t *data, uint32_t dlen,
                       uint16_t *sched, uint32_t nsched) {
  int32_t v[5] = {0, 0, 0, 0, 0}; memcpy(v, data, dlen < 20 ? dlen : 20);
  switch (op) {
  case OP_HELPER: {
    int r = 0;
    switch (aux) {
    case 0: r = stbi__addsizes_valid(v[0], v[1]); break;
    case 1: r = stbi__mul2sizes_valid(v[0], v[1]); break;
    case 2: r = stbi__mad2sizes_valid(v[0], v[1], v[2]); break;
    case 3: r = stbi__mad3sizes_valid(v[0], v[1], v[2], v[3]); break;
    case 4: r = stbi__mad4sizes_valid(v[0], v[1], v[2], v[3], v[4]); break;
    case 5: r = stbi__addints_valid(v[0], v[1]); break;
    case 6: r = stbi__mul2shorts_valid(v[0], v[1]); break;
    }
    emit_simple(r != 0, 0, NULL, -1, NULL, 0); return; }
  case OP_CTX: special_ctx(mode, aux, data, dlen, sched, nsched); return;
  case OP_CONVFMT: case OP_CONVFMT16: {
    /* data = x u32 | y u32 | pixels; aux = img_n; aux2 = req_comp */
    uint32_t x, y; memcpy(&x, data, 4); memcpy(&y, data + 4, 4);
    size_t esz = op == OP_CONVFMT ? 1 : 2; size_t plen = dlen - 8;
    void *copy = malloc(plen ? plen : 1); memcpy(copy, data + 8, plen);
    stbi__g_failure_reason = NULL;
    void *res = op == OP_CONVFMT ? (void*)stbi__convert_format(copy, aux, aux2, x, y)
                                 : (void*)stbi__convert_format16(copy, aux, aux2, x, y);
    size_t ob = res ? (size_t)aux2 * x * y * esz : 0;
    emit_simple(0, res == NULL, stbi_failure_reason(), -1, res, (uint32_t)ob);
    if (res) free(res);
    return; }
  case OP_H2L: case OP_L2H: {
    /* aux = x, aux2 = y, req_comp = comp; data = f32[] (H2L) or u8[] (L2H) */
    int x = aux, y = aux2, comp = req_comp;
    stbi__g_failure_reason = NULL;
    if (op == OP_H2L) {
      float *copy = malloc(dlen + 4); memcpy(copy, data, dlen);
      stbi_uc *res = stbi__hdr_to_ldr(copy, x, y, comp);
      size_t ob = res ? (size_t)x * y * comp : 0;
      emit_simple(0, res == NULL, stbi_failure_reason(), -1, res, (uint32_t)ob); free(res);
    } else {
      stbi_uc *copy = malloc(dlen + 4); memcpy(copy, data, dlen);
      float *res = stbi__ldr_to_hdr(copy, x, y, comp);
      size_t ob = res ? (size_t)x * y * comp * 4 : 0;
      emit_simple(0, res == NULL, stbi_failure_reason(), -1, res, (uint32_t)ob); free(res);
    }
    return; }
  }
}
#endif

/* Processes one request payload; the framed response is left in rbuf/rlen. */
static void process_request(const uint8_t *req, uint32_t len) {
  (void)len;
    const uint8_t *p = req;
    uint8_t op = *p++; int8_t req_comp = (int8_t)*p++; uint8_t flags = *p++; uint8_t mode = *p++;
    float g[4]; memcpy(g, p, 16); p += 16;
    int32_t aux, aux2; memcpy(&aux, p, 4); p += 4; memcpy(&aux2, p, 4); p += 4;
    uint32_t nsched; memcpy(&nsched, p, 4); p += 4;
    uint16_t *sched = malloc(nsched * 2 + 2); memcpy(sched, p, nsched * 2); p += nsched * 2;
    uint32_t dlen; memcpy(&dlen, p, 4); p += 4;
    const uint8_t *data = p;

    int family = 255;
#ifdef USE_SHIM
    stbi_shim_reset_state();
#else
    stbi__g_failure_reason = NULL;
    stbi__vertically_flip_on_load_set = 0; stbi__unpremultiply_on_load_set = 0; stbi__de_iphone_flag_set = 0;
    family = family_of(data, dlen);
    stbi__g_failure_reason = NULL;
#endif
    stbi_set_flip_vertically_on_load(flags & 1);
    stbi_set_unpremultiply_on_load((flags >> 1) & 1);
    stbi_convert_iphone_png_to_rgb((flags >> 2) & 1);
    stbi_ldr_to_hdr_gamma(g[0]); stbi_ldr_to_hdr_scale(g[1]); stbi_hdr_to_ldr_gamma(g[2]); stbi_hdr_to_ldr_scale(g[3]);
#ifndef USE_SHIM
    if (op >= OP_HELPER) { special_op(op, req_comp, mode, aux, aux2, data, dlen, sched, nsched); free(sched); return; }
#endif

    int x = SENT, y = SENT, comp = SENT, z = SENT, ret = 0; void *res = NULL; size_t outbytes = 0; int64_t srcpos = -1;
    int loader_family = 255;
    int *delays = NULL;
    Src src = { data, dlen, 0, sched, nsched, 0, 0 };
    stbi_io_callbacks cbs = { cb_read, cb_skip, cb_eof };
    FILE *f = NULL;
    if (mode == 2) { f = tmpfile(); if (!f) abort(); if (dlen && fwrite(data, 1, dlen, f) != dlen) abort(); rewind(f); }
#ifndef USE_SHIM
    /* A12: the loader this request would take, from the same reader; 255 elsewhere. */
    if (op == OP_LOAD8 || op == OP_LOAD16 || op == OP_LOADF)
      loader_family = family_of_reader(mode, data, dlen, sched, nsched, f);
#endif
    int is_zlib = (op == OP_ZLIB || op == OP_ZLIB_BUF);
    if (is_zlib) goto zl;

    switch (op) {
    case OP_LOAD8:
      res = mode == 0 ? (void*)stbi_load_from_memory(data, (int)dlen, &x, &y, &comp, req_comp)
          : mode == 1 ? (void*)stbi_load_from_callbacks(&cbs, &src, &x, &y, &comp, req_comp)
                      : (void*)stbi_load_from_file(f, &x, &y, &comp, req_comp);
      if (res) outbytes = (size_t)x * y * (req_comp ? req_comp : comp);
      break;
    case OP_LOAD16:
      res = mode == 0 ? (void*)stbi_load_16_from_memory(data, (int)dlen, &x, &y, &comp, req_comp)
          : mode == 1 ? (void*)stbi_load_16_from_callbacks(&cbs, &src, &x, &y, &comp, req_comp)
                      : (void*)stbi_load_from_file_16(f, &x, &y, &comp, req_comp);
      if (res) outbytes = (size_t)x * y * (req_comp ? req_comp : comp) * 2;
      break;
    case OP_LOADF:
      res = mode == 0 ? (void*)stbi_loadf_from_memory(data, (int)dlen, &x, &y, &comp, req_comp)
          : mode == 1 ? (void*)stbi_loadf_from_callbacks(&cbs, &src, &x, &y, &comp, req_comp)
                      : (void*)stbi_loadf_from_file(f, &x, &y, &comp, req_comp);
      if (res) outbytes = (size_t)x * y * (req_comp ? req_comp : comp) * 4;
      break;
    case OP_INFO:
      ret = mode == 0 ? stbi_info_from_memory(data, (int)dlen, &x, &y, &comp)
          : mode == 1 ? stbi_info_from_callbacks(&cbs, &src, &x, &y, &comp)
                      : stbi_info_from_file(f, &x, &y, &comp);
      break;
    case OP_IS16:
      ret = mode == 0 ? stbi_is_16_bit_from_memory(data, (int)dlen)
          : mode == 1 ? stbi_is_16_bit_from_callbacks(&cbs, &src)
                      : stbi_is_16_bit_from_file(f);
      break;
    case OP_ISHDR:
      ret = mode == 0 ? stbi_is_hdr_from_memory(data, (int)dlen)
          : mode == 1 ? stbi_is_hdr_from_callbacks(&cbs, &src)
                      : stbi_is_hdr_from_file(f);
      break;
    case OP_GIF:
      res = stbi_load_gif_from_memory(data, (int)dlen, &delays, &x, &y, &z, &comp, req_comp);
      if (res) outbytes = (size_t)x * y * z * (req_comp ? req_comp : comp);
      break;
    case OP_FAMILY: break;
    }
    goto done;
zl:
    if (op == OP_ZLIB) {
      int outlen = SENT;
      char *r = stbi_zlib_decode_malloc_guesssize_headerflag((const char*)data, (int)dlen, aux, &outlen, aux2);
      res = r; x = outlen; if (r && outlen > 0) outbytes = (size_t)outlen;
    } else {
      char *ob = malloc((size_t)aux + 1); memset(ob, 0xA5, (size_t)aux + 1);
      int r = aux2 ? stbi_zlib_decode_buffer(ob, aux, (const char*)data, (int)dlen)
                   : stbi_zlib_decode_noheader_buffer(ob, aux, (const char*)data, (int)dlen);
      ret = r; res = NULL; x = r;
      /* report the whole buffer content (C writes it sequentially, partial output is observable) */
      ensure((size_t)aux + 1); memcpy(obuf, ob, (size_t)aux); outbytes = (size_t)aux; free(ob);
      goto emit_buf;
    }
done:
    if (outbytes) { ensure(outbytes); if (res) memcpy(obuf, res, outbytes); }
emit_buf:;
    if (f) { srcpos = ftell(f); }
    else if (mode == 1) srcpos = (int64_t)src.pos;
    {
      const char *reason = stbi_failure_reason();
      uint32_t rl = reason ? (uint32_t)strlen(reason) : 0;
      uint32_t olen = (uint32_t)outbytes;
      uint8_t hdr[64]; size_t h = 0;
      hdr[h++] = (uint8_t)family;
      hdr[h++] = (uint8_t)loader_family;
      memcpy(hdr + h, &x, 4); h += 4; memcpy(hdr + h, &y, 4); h += 4; memcpy(hdr + h, &comp, 4); h += 4;
      memcpy(hdr + h, &ret, 4); h += 4;
      hdr[h++] = (op == OP_LOAD8 || op == OP_LOAD16 || op == OP_LOADF || op == OP_GIF || op == OP_ZLIB) && res == NULL; hdr[h++] = reason != NULL;
      memcpy(hdr + h, &rl, 4); h += 4;
      uint32_t total = (uint32_t)(h + rl + 8 + 4 + olen);
      rbuf_reset(); rbuf_add(&total, 4); rbuf_add(hdr, h); if (rl) rbuf_add(reason, rl);
      rbuf_add(&srcpos, 8); rbuf_add(&olen, 4); if (olen) rbuf_add(obuf, olen);
    }
    if (res && op != OP_GIF) stbi_image_free(res);
    if (op == OP_GIF) { if (res) stbi_image_free(res); if (delays) stbi_image_free(delays); }
    if (f) fclose(f);
    free(sched);
}
