/* Timing driver over the public API only: built with the C implementation (-DWITH_IMPL) or linked to a Rust-backed
 * static library (shim or c2rust baseline). Prints "name ns_per_call" per image (median of 9 batches). */
#ifdef WITH_IMPL
#define STB_IMAGE_IMPLEMENTATION
#endif
#include "stb_image.h"
#include <dirent.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

static double now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec * 1e9 + t.tv_nsec; }
static int cmpd(const void *a, const void *b) { double x = *(double *)a, y = *(double *)b; return x < y ? -1 : x > y; }
static volatile size_t sink;
static void once(const unsigned char *d, int len, int req) {
  int x, y, n; unsigned char *p = stbi_load_from_memory(d, len, &x, &y, &n, req);
  if (p) sink += (size_t)x * y; stbi_image_free(p);
}
int main(int argc, char **argv) {
  DIR *dir = opendir(argv[1]); struct dirent *e; char *names[256]; int nn = 0;
  while ((e = readdir(dir))) if (strstr(e->d_name, ".png")) names[nn++] = strdup(e->d_name);
  qsort(names, nn, sizeof(char *), (int (*)(const void *, const void *))strcmp);
  for (int i = 0; i < nn; ++i) {
    char path[1024]; snprintf(path, sizeof path, "%s/%s", argv[1], names[i]);
    FILE *f = fopen(path, "rb"); fseek(f, 0, SEEK_END); long len = ftell(f); fseek(f, 0, SEEK_SET);
    unsigned char *d = malloc(len); fread(d, 1, len, f); fclose(f);
    int req = strstr(names[i], "_to_rgba") ? 4 : 0;
    double t0 = now(); long it = 0; while (now() - t0 < 40e6) { once(d, (int)len, req); ++it; } if (!it) it = 1;
    double v[9];
    for (int b = 0; b < 9; ++b) { double s = now(); for (long k = 0; k < it; ++k) once(d, (int)len, req); v[b] = (now() - s) / it; }
    qsort(v, 9, sizeof(double), cmpd);
    printf("%s %.0f\n", names[i], v[4]);
    free(d);
  }
  return 0;
}
