/* A6d triage: C outcome of each JPEG vector, from the UPSTREAM stb_image.h only.
 * Build: cc -O2 -fwrapv -DSTBI_NO_SIMD -I<upstream dir> a6d_c_oracle.c -o /tmp/a6d_c_oracle -lm
 * Run:   /tmp/a6d_c_oracle FILE...   one line per file:
 *   name family info_ret x y comp info_reason load_ret lw lh lcomp pixels hash load_reason
 * family = the stbi__*_test order of stbi__load_main (0 png .. 8 tga, 9 none), as in oracle/worker_core.h.
 * load = stbi_load_from_memory(data, len, &w, &h, &comp, 0); hash = FNV-1a 64 of the pixel bytes. */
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

static unsigned long long fnv(const unsigned char *p, size_t n) {
  unsigned long long h = 1469598103934665603ULL;
  for (size_t i = 0; i < n; i++) { h ^= p[i]; h *= 1099511628211ULL; }
  return h;
}

int main(int argc, char **argv) {
  for (int i = 1; i < argc; i++) {
    FILE *f = fopen(argv[i], "rb"); if (!f) return 2;
    static stbi_uc buf[1 << 20]; int n = (int)fread(buf, 1, sizeof buf, f); fclose(f);
    const char *name = strrchr(argv[i], '/'); name = name ? name + 1 : argv[i];
    int x = -12345, y = -12345, c = -12345;
    stbi__g_failure_reason = "";
    int r = stbi_info_from_memory(buf, n, &x, &y, &c);
    const char *why = stbi_failure_reason();
    char info_reason[128]; snprintf(info_reason, sizeof info_reason, "%s", r ? "" : (why ? why : "NULL"));
    int lw = -1, lh = -1, lc = -1;
    stbi__g_failure_reason = "";
    unsigned char *px = stbi_load_from_memory(buf, n, &lw, &lh, &lc, 0);
    const char *lwhy = stbi_failure_reason();
    char load_reason[128]; snprintf(load_reason, sizeof load_reason, "%s", px ? "" : (lwhy ? lwhy : "NULL"));
    unsigned long long h = 0;
    if (px) h = fnv(px, (size_t)lw * (size_t)lh * (size_t)(lc ? lc : 1));
    printf("%-28s fam=%d info_ret=%d x=%d y=%d comp=%d info_reason=\"%s\" load_ret=%d lw=%d lh=%d lcomp=%d hash=%016llx load_reason=\"%s\"\n",
           name, family_of(buf, n), r, x, y, c, info_reason,
           px ? 1 : 0, px ? lw : -1, px ? lh : -1, px ? lc : -1, h, load_reason);
    if (px) stbi_image_free(px);
  }
  return 0;
}
