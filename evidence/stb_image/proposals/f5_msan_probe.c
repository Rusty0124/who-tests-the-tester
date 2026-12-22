#define STB_IMAGE_IMPLEMENTATION
#include "stb_image.h"
#include <stdio.h>
#include <stdlib.h>
/* usage: msan_probe3 <file> <req_comp> <flip> <unprem> <iphone>
   After the load, force every pixel byte through a branch so MSan must report a use of an
   uninitialised value (a plain copy into the output buffer can stay silent). */
int main(int argc, char **argv) {
  FILE *f = fopen(argv[1], "rb"); if (!f) { perror("open"); return 2; }
  fseek(f, 0, SEEK_END); long n = ftell(f); fseek(f, 0, SEEK_SET);
  unsigned char *d = malloc(n); fread(d, 1, n, f); fclose(f);
  int rc = atoi(argv[2]), flip = atoi(argv[3]), un = atoi(argv[4]), ip = atoi(argv[5]);
  stbi_set_flip_vertically_on_load(flip);
  stbi_set_unpremultiply_on_load(un);
  stbi_convert_iphone_png_to_rgb(ip);
  int x=0,y=0,comp=0;
  unsigned char *p = stbi_load_from_memory(d, (int)n, &x,&y,&comp, rc);
  if (!p) { fprintf(stderr, "RESULT NULL x=%d y=%d comp=%d reason=%s\n", x,y,comp, stbi_failure_reason()); return 0; }
  long len = (long)x * y * (rc ? rc : comp);
  long nz = 0, sum = 0;
  for (long i = 0; i < len; i++) { if (p[i]) nz++; sum += p[i]; }
  fprintf(stderr, "RESULT ok x=%d y=%d comp=%d nonzero=%ld sum=%ld\n", x,y,comp,nz,sum);
  return 0;
}