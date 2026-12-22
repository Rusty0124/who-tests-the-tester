#define STB_IMAGE_IMPLEMENTATION
#include "stb_image.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
typedef struct { unsigned char *d; long len, pos; int k; int eof; } CB;
static int sched[2] = {1, 64};
static int rd(void *u, char *buf, int n) {
  CB *c = (CB*)u; int want = n; int lim = sched[c->k % 2]; c->k++;
  if (lim < want) want = lim;
  long avail = c->len - c->pos;
  if (avail <= 0) { c->eof = 1; return 0; }
  if (want > avail) want = (int)avail;
  memcpy(buf, c->d + c->pos, want); c->pos += want; return want;
}
static void sk(void *u, int n) { CB *c = (CB*)u; if (n < 0) { c->eof = 1; c->pos = c->len; return; } c->pos += n; if (c->pos > c->len) { c->pos = c->len; c->eof = 1; } }
static int eof(void *u) { CB *c = (CB*)u; return c->eof || c->pos >= c->len; }
int main(int argc, char **argv) {
  FILE *f = fopen(argv[1], "rb"); if (!f) { perror("open"); return 2; }
  fseek(f, 0, SEEK_END); long n = ftell(f); fseek(f, 0, SEEK_SET);
  unsigned char *d = malloc(n); fread(d, 1, n, f); fclose(f);
  stbi_io_callbacks cb = { rd, sk, eof };
  CB c = { d, n, 0, 0, 0 };
  stbi__context s; stbi__start_callbacks(&s, &cb, &c);
  printf("tests png=%d bmp=%d gif=%d psd=%d pic=%d jpeg=%d pnm=%d hdr=%d tga=%d\n",
    stbi__png_test(&s), stbi__bmp_test(&s), stbi__gif_test(&s), stbi__psd_test(&s),
    stbi__pic_test(&s), stbi__jpeg_test(&s), stbi__pnm_test(&s), stbi__hdr_test(&s), stbi__tga_test(&s));
  CB c2 = { d, n, 0, 0, 0 };
  int x=0,y=0,comp=0;
  float *p = stbi_loadf_from_callbacks(&cb, &c2, &x,&y,&comp, 3);
  printf("loadf %s x=%d y=%d comp=%d reason=%s pos=%ld\n", p?"ok":"NULL", x, y, comp, stbi_failure_reason(), c2.pos);
  return 0;
}