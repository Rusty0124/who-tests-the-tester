/* Harness-independent interop check: loads one image through the public stb_image API and dumps everything
 * observable (return values, dimensions, channels, failure reason, raw pixels, FILE* position) to a file.
 * Built twice from the SAME source: -DWITH_IMPL (original C implementation) or linked against the Rust shim
 * (public declarations only). Uses nothing but the upstream header. */
#ifdef WITH_IMPL
#define STB_IMAGE_IMPLEMENTATION
#endif
#include "stb_image.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static FILE *out;

static void rec(const char *what, int ret, int x, int y, int n, void *pix, size_t bytes, long pos) {
  const char *r = stbi_failure_reason();
  fprintf(out, "%s ret=%d x=%d y=%d n=%d pos=%ld reason=%s bytes=%zu\n", what, ret, x, y, n, pos, r ? r : "(null)", pix ? bytes : (size_t)0);
  if (pix && bytes) fwrite(pix, 1, bytes, out);
  fputc('\n', out);
}

typedef struct { const unsigned char *d; size_t len, pos; } Mem;
static int m_read(void *u, char *buf, int size) {
  Mem *m = u; size_t n = m->len - m->pos; if (n > (size_t)size) n = (size_t)size;
  if (n > 37) n = 37; /* short reads on purpose */
  memcpy(buf, m->d + m->pos, n); m->pos += n; return (int)n;
}
static void m_skip(void *u, int n) { Mem *m = u; size_t a = m->len - m->pos; m->pos += (size_t)n > a ? a : (size_t)n; }
static int m_eof(void *u) { Mem *m = u; return m->pos >= m->len; }

int main(int argc, char **argv) {
  if (argc < 3) return 2;
  FILE *f = fopen(argv[1], "rb"); if (!f) return 3;
  fseek(f, 0, SEEK_END); long len = ftell(f); fseek(f, 0, SEEK_SET);
  unsigned char *buf = malloc(len ? len : 1); if (fread(buf, 1, len, f) != (size_t)len) return 3; fclose(f);
  out = fopen(argv[2], "wb"); if (!out) return 3;
  int x, y, n, rc, flip;
  for (flip = 0; flip < 2; ++flip) {
    stbi_set_flip_vertically_on_load(flip);
    fprintf(out, "## flip=%d\n", flip);
    for (rc = 0; rc <= 4; ++rc) {
      unsigned char *p; unsigned short *p16; float *pf;
      x = y = n = -7; p = stbi_load_from_memory(buf, (int)len, &x, &y, &n, rc);
      rec("load8_mem", p != NULL, x, y, n, p, p ? (size_t)x * y * (rc ? rc : n) : 0, -1); stbi_image_free(p);
      x = y = n = -7; p16 = stbi_load_16_from_memory(buf, (int)len, &x, &y, &n, rc);
      rec("load16_mem", p16 != NULL, x, y, n, p16, p16 ? (size_t)x * y * (rc ? rc : n) * 2 : 0, -1); stbi_image_free(p16);
      x = y = n = -7; pf = stbi_loadf_from_memory(buf, (int)len, &x, &y, &n, rc);
      rec("loadf_mem", pf != NULL, x, y, n, pf, pf ? (size_t)x * y * (rc ? rc : n) * 4 : 0, -1); stbi_image_free(pf);
      { Mem m = { buf, (size_t)len, 0 }; stbi_io_callbacks cb = { m_read, m_skip, m_eof };
        x = y = n = -7; p = stbi_load_from_callbacks(&cb, &m, &x, &y, &n, rc);
        rec("load8_cb", p != NULL, x, y, n, p, p ? (size_t)x * y * (rc ? rc : n) : 0, (long)m.pos); stbi_image_free(p); }
      { FILE *g = fopen(argv[1], "rb");
        x = y = n = -7; p = stbi_load_from_file(g, &x, &y, &n, rc);
        rec("load8_file", p != NULL, x, y, n, p, p ? (size_t)x * y * (rc ? rc : n) : 0, ftell(g)); stbi_image_free(p); fclose(g); }
      x = y = n = -7; p = stbi_load(argv[1], &x, &y, &n, rc);
      rec("load8_path", p != NULL, x, y, n, p, p ? (size_t)x * y * (rc ? rc : n) : 0, -1); stbi_image_free(p);
    }
  }
  stbi_set_flip_vertically_on_load(0);
  x = y = n = -7; rc = stbi_info_from_memory(buf, (int)len, &x, &y, &n); rec("info_mem", rc, x, y, n, NULL, 0, -1);
  { Mem m = { buf, (size_t)len, 0 }; stbi_io_callbacks cb = { m_read, m_skip, m_eof };
    x = y = n = -7; rc = stbi_info_from_callbacks(&cb, &m, &x, &y, &n); rec("info_cb", rc, x, y, n, NULL, 0, (long)m.pos); }
  { FILE *g = fopen(argv[1], "rb"); x = y = n = -7; rc = stbi_info_from_file(g, &x, &y, &n); rec("info_file", rc, x, y, n, NULL, 0, ftell(g)); fclose(g); }
  x = y = n = -7; rc = stbi_info(argv[1], &x, &y, &n); rec("info_path", rc, x, y, n, NULL, 0, -1);
  rec("is16_mem", stbi_is_16_bit_from_memory(buf, (int)len), 0, 0, 0, NULL, 0, -1);
  rec("is16_path", stbi_is_16_bit(argv[1]), 0, 0, 0, NULL, 0, -1);
  rec("ishdr_mem", stbi_is_hdr_from_memory(buf, (int)len), 0, 0, 0, NULL, 0, -1);
  rec("ishdr_path", stbi_is_hdr(argv[1]), 0, 0, 0, NULL, 0, -1);
  /* callers that free() the result directly instead of stbi_image_free() */
  { unsigned char *p = stbi_load_from_memory(buf, (int)len, &x, &y, &n, 4); if (p) free(p); }
  fclose(out); free(buf); return 0;
}
