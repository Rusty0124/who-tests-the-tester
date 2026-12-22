#define STB_IMAGE_IMPLEMENTATION
#include "stb_image.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
/* A11 check: the family as the WORKER now reports it - a fresh reader of the same kind as the request
   (callbacks with the same schedule), running stb's own test order. Expect 8 (TGA) for the run-3 file. */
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
  CB c = { d, n, 0, 0, 0 };
  stbi_io_callbacks cb = { rd, sk, eof };
  stbi__context s; stbi__start_callbacks(&s, &cb, &c);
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
  printf("callback-mode family = %d (0 png,1 bmp,2 gif,3 psd,4 pic,5 jpeg,6 pnm,7 hdr,8 tga,9 unknown)\n", fam);
  return 0;
}