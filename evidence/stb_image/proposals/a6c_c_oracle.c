/* A6c triage: C outcome of each vector from a6c_vectors.py, from the UPSTREAM stb_image.h only.
 * Build: cc -O2 -fwrapv -DSTBI_NO_SIMD -I<upstream dir> a6c_c_oracle.c -o a6c_c_oracle -lm
 * Run:   ./a6c_c_oracle FILE...   one line per file:
 *   name family info_ret x y comp reason cb_ret cb_consumed
 * family = the stbi__*_test order of stbi__load_main (0 png .. 8 tga, 9 none), as in oracle/worker_core.h.
 * cb_consumed = bytes pulled through the read callback by stbi_info_from_callbacks (no read-size limit). */
#define STB_IMAGE_IMPLEMENTATION
#include "stb_image.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int family_of(const stbi_uc *d, int len) {
  stbi__context s; stbi__start_mem(&s, d, len);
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

typedef struct { const stbi_uc *d; size_t len, pos; int eof; } Src;
static int rd(void *u, char *buf, int n) {
  Src *s = u; size_t a = s->len - s->pos, w = (size_t)n;
  if (w > a) { w = a; s->eof = 1; }
  memcpy(buf, s->d + s->pos, w); s->pos += w; return (int)w;
}
static void sk(void *u, int n) { Src *s = u; size_t a = s->len - s->pos; if ((size_t)n >= a) { s->pos = s->len; s->eof = 1; } else s->pos += (size_t)n; }
static int ef(void *u) { return ((Src *)u)->eof; }

int main(int argc, char **argv) {
  for (int i = 1; i < argc; i++) {
    FILE *f = fopen(argv[i], "rb"); if (!f) return 2;
    static stbi_uc buf[1 << 16]; int n = (int)fread(buf, 1, sizeof buf, f); fclose(f);
    const char *name = strrchr(argv[i], '/'); name = name ? name + 1 : argv[i];
    int x = -12345, y = -12345, c = -12345;
    stbi__g_failure_reason = "";
    int r = stbi_info_from_memory(buf, n, &x, &y, &c);
    const char *why = stbi_failure_reason();
    Src s = { buf, (size_t)n, 0, 0 }; stbi_io_callbacks cb = { rd, sk, ef };
    int x2, y2, c2; int r2 = stbi_info_from_callbacks(&cb, &s, &x2, &y2, &c2);
    printf("%-34s fam=%d ret=%d x=%d y=%d comp=%d reason=\"%s\" cb_ret=%d cb_consumed=%zu\n",
           name, family_of(buf, n), r, x, y, c, r ? "" : (why ? why : "NULL"), r2, s.pos);
  }
  return 0;
}
