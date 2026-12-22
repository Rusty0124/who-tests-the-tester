/* Persistent differential-test worker for cJSON. Speaks a binary request/response protocol on stdin/stdout.
 *
 * Built in two flavours:
 *   (default)   the upstream cJSON.c is compiled INTO this TU (verbatim, so internals stay reachable for later ops)
 *   -DUSE_SHIM  only the public header cJSON.h is used and the Rust shim is linked instead
 *
 * Request (little endian):  u32 len | payload
 *   payload: u8 op | u8 flags(1=require_null_terminated, 2=formatted) | i32 aux | u32 data_len | data
 * Response: u32 len | payload
 *   payload: i32 ret | u8 null_result | i64 end_off | u8 has_reason | u32 reason_len | reason | u32 out_len | out
 *
 * Every op first parses `data` (copied into a malloc of exactly data_len bytes, so ASan sees any read past the end)
 * with cJSON_ParseWithLengthOpts. end_off = *return_parse_end - data (the error position on failure).
 *   OP_PARSE          out = DOM dump (pre-order: i32 type | name | valuestring | i32 valueint | f64 valuedouble
 *                           | u32 nchildren; strings as u8 present | u32 len | bytes)
 *   OP_PRINT          out = cJSON_PrintUnformatted
 *   OP_PRINT_FMT      out = cJSON_Print
 *   OP_PRINT_BUFFERED out = cJSON_PrintBuffered(item, aux, flags & 2)
 * ret = 1 if the parse succeeded; null_result = the op's final result is NULL. The C never sets a reason; the Rust
 * subjects use it for "not translated".
 */
#define _GNU_SOURCE
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#ifdef USE_SHIM
#include "cJSON.h"              /* public declarations only */
#else
#include "cJSON.c"
#endif

enum { OP_PARSE, OP_PRINT, OP_PRINT_FMT, OP_PRINT_BUFFERED };

static void readn(void *p, size_t n) {
  uint8_t *b = p;
  while (n) { ssize_t r = read(0, b, n); if (r <= 0) _exit(0); b += r; n -= (size_t)r; }
}
static void writen(const void *p, size_t n) {
  const uint8_t *b = p;
  while (n) { ssize_t r = write(1, b, n); if (r <= 0) _exit(3); b += r; n -= (size_t)r; }
}

static uint8_t *rbuf; static size_t rlen, rcap;
static void rbuf_add(const void *p, size_t n) {
  if (rlen + n > rcap) { rcap = (rlen + n) * 2 + 4096; rbuf = realloc(rbuf, rcap); if (!rbuf) abort(); }
  memcpy(rbuf + rlen, p, n); rlen += n;
}

static uint8_t *obuf; static size_t olen, ocap;
static void out_add(const void *p, size_t n) {
  if (olen + n > ocap) { ocap = (olen + n) * 2 + 4096; obuf = realloc(obuf, ocap); if (!obuf) abort(); }
  memcpy(obuf + olen, p, n); olen += n;
}
static void out_str(const char *s) {
  uint8_t present = s != NULL; uint32_t n = s ? (uint32_t)strlen(s) : 0;
  out_add(&present, 1); out_add(&n, 4); if (n) out_add(s, n);
}
static void dump(const cJSON *it) {
  int32_t type = it->type, vi = it->valueint; double vd = it->valuedouble; uint32_t nc = 0;
  for (const cJSON *c = it->child; c; c = c->next) nc++;
  out_add(&type, 4); out_str(it->string); out_str(it->valuestring); out_add(&vi, 4); out_add(&vd, 8); out_add(&nc, 4);
  for (const cJSON *c = it->child; c; c = c->next) dump(c);
}

/* Processes one request payload; the framed response is left in rbuf/rlen. */
static void process_request(const uint8_t *req, uint32_t len) {
  (void)len;
  const uint8_t *p = req;
  uint8_t op = *p++; uint8_t flags = *p++;
  int32_t aux; memcpy(&aux, p, 4); p += 4;
  uint32_t dlen; memcpy(&dlen, p, 4); p += 4;
  char *copy = malloc(dlen ? dlen : 1); if (!copy) abort(); memcpy(copy, p, dlen);

  const char *end = NULL; olen = 0;
  cJSON *item = cJSON_ParseWithLengthOpts(copy, dlen, &end, flags & 1);
  int32_t ret = item != NULL; uint8_t null_result = item == NULL;
  int64_t end_off = end ? (int64_t)(end - copy) : -1;
  if (item) {
    char *s = NULL;
    switch (op) {
    case OP_PARSE: dump(item); break;
    case OP_PRINT: s = cJSON_PrintUnformatted(item); null_result = s == NULL; break;
    case OP_PRINT_FMT: s = cJSON_Print(item); null_result = s == NULL; break;
    case OP_PRINT_BUFFERED: s = cJSON_PrintBuffered(item, aux, (flags >> 1) & 1); null_result = s == NULL; break;
    }
    if (s) { out_add(s, strlen(s)); cJSON_free(s); }
    cJSON_Delete(item);
  }
  free(copy);

  uint8_t has_reason = 0; uint32_t rl = 0, ol = (uint32_t)olen;
  uint32_t total = 4 + 1 + 8 + 1 + 4 + 4 + ol;
  rlen = 0;
  rbuf_add(&total, 4); rbuf_add(&ret, 4); rbuf_add(&null_result, 1); rbuf_add(&end_off, 8);
  rbuf_add(&has_reason, 1); rbuf_add(&rl, 4); rbuf_add(&ol, 4); if (ol) rbuf_add(obuf, ol);
}
