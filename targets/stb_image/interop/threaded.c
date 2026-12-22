/* Threaded differential test: N threads, each with its own thread-local stb_image settings, decode the same files
 * concurrently. Per-thread result digests are written to a file; build once against the C implementation and once
 * against the Rust shim and compare the files. Also checks that one thread's failure reason never leaks into
 * another's (two threads failing on different unknown PNG chunk types). */
#ifdef WITH_IMPL
#define STB_IMAGE_IMPLEMENTATION
#endif
#include "stb_image.h"
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stdint.h>

typedef struct { unsigned char *d; long len; } Blob;
static Blob *blobs; static int nblobs; static int iters;

static uint64_t fnv(uint64_t h, const void *p, size_t n) { const unsigned char *b = p; while (n--) { h ^= *b++; h *= 0x100000001b3ULL; } return h; }

typedef struct { int id; uint64_t *res; long selfmismatch; } T;

static uint64_t digest(const Blob *b, int op, int req) {
  int x = -1, y = -1, n = -1; uint64_t h = 0xcbf29ce484222325ULL; void *p;
  if (op == 0) p = stbi_load_from_memory(b->d, (int)b->len, &x, &y, &n, req);
  else if (op == 1) p = stbi_load_16_from_memory(b->d, (int)b->len, &x, &y, &n, req);
  else { p = (void *)(intptr_t)stbi_info_from_memory(b->d, (int)b->len, &x, &y, &n); }
  const char *r = stbi_failure_reason();
  h = fnv(h, &x, 4); h = fnv(h, &y, 4); h = fnv(h, &n, 4);
  if (op < 2) { int ch = req ? req : n; size_t bytes = p ? (size_t)x * y * ch * (op == 1 ? 2 : 1) : 0; h = fnv(h, &bytes, sizeof bytes); if (p) h = fnv(h, p, bytes); stbi_image_free(p); }
  else h = fnv(h, &p, sizeof p);
  /* reason only matters when the call failed (it is stale-by-design otherwise, and thread-local) */
  if (r && (op == 2 || !p)) h = fnv(h, r, strlen(r));
  return h;
}

static void *worker(void *arg) {
  T *t = arg;
  /* half of the threads override via the _thread setters, the others use the (opposite) process-global value */
  if (t->id % 2 == 0) { stbi_set_flip_vertically_on_load_thread(t->id % 4 == 0); stbi_set_unpremultiply_on_load_thread((t->id / 2) % 2); stbi_convert_iphone_png_to_rgb_thread((t->id / 4) % 2); }
  int it, i;
  for (it = 0; it < iters; ++it)
    for (i = 0; i < nblobs; ++i) {
      int k = 0, op, req;
      for (op = 0; op < 3; ++op) for (req = 0; req <= (op == 2 ? 0 : 4); req += (op == 1 ? 3 : 4)) {
        uint64_t h = digest(&blobs[i], op, req);
        uint64_t *slot = &t->res[(size_t)i * 8 + k++];
        if (it == 0) *slot = h; else if (*slot != h) t->selfmismatch++;
      }
    }
  return NULL;
}

static unsigned char *mk_png_bad_chunk(const char *type, int *len) {
  /* PNG signature + IHDR(1x1 8-bit gray) + a critical unknown chunk -> "XXXX PNG chunk not known" */
  static const unsigned char sig[8] = {137, 80, 78, 71, 13, 10, 26, 10};
  unsigned char ihdr[25] = {0,0,0,13,'I','H','D','R',0,0,0,1,0,0,0,1,8,0,0,0,0,0,0,0,0};
  unsigned char *b = malloc(64); memcpy(b, sig, 8); memcpy(b + 8, ihdr, 25);
  unsigned char ch[12] = {0,0,0,0,0,0,0,0,0,0,0,0}; memcpy(ch + 4, type, 4);
  memcpy(b + 33, ch, 12); *len = 45; return b;
}
typedef struct { const char *type; long leaks; int n; } L;
static void *leaker(void *arg) {
  L *l = arg; int len; unsigned char *b = mk_png_bad_chunk(l->type, &len); int i, x, y, c;
  for (i = 0; i < l->n; ++i) {
    unsigned char *p = stbi_load_from_memory(b, len, &x, &y, &c, 0);
    const char *r = stbi_failure_reason();
    if (p || !r || memcmp(r, l->type, 4) != 0) l->leaks++;
    stbi_image_free(p);
  }
  free(b); return NULL;
}

int main(int argc, char **argv) {
  int nthreads = atoi(argv[1]); iters = atoi(argv[2]); FILE *out = fopen(argv[3], "w"); int i, k;
  nblobs = argc - 4; blobs = calloc(nblobs, sizeof(Blob));
  for (i = 0; i < nblobs; ++i) {
    FILE *f = fopen(argv[4 + i], "rb"); fseek(f, 0, SEEK_END); blobs[i].len = ftell(f); fseek(f, 0, SEEK_SET);
    blobs[i].d = malloc(blobs[i].len); fread(blobs[i].d, 1, blobs[i].len, f); fclose(f);
  }
  stbi_set_flip_vertically_on_load(1); stbi_set_unpremultiply_on_load(1); stbi_convert_iphone_png_to_rgb(0); /* globals differ from the _thread values */
  pthread_t *th = malloc(sizeof(pthread_t) * nthreads); T *ts = calloc(nthreads, sizeof(T));
  for (i = 0; i < nthreads; ++i) { ts[i].id = i; ts[i].res = calloc((size_t)nblobs * 8, 8); pthread_create(&th[i], NULL, worker, &ts[i]); }
  long selfbad = 0;
  for (i = 0; i < nthreads; ++i) { pthread_join(th[i], NULL); selfbad += ts[i].selfmismatch; }
  for (i = 0; i < nthreads; ++i) { fprintf(out, "thread %d\n", i); for (k = 0; k < nblobs * 8; ++k) fprintf(out, "%016llx\n", (unsigned long long)ts[i].res[k]); }
  /* failure-reason leak test between two threads */
  L a = { "AAAA", 0, 20000 }, b = { "bbbB", 0, 20000 }; pthread_t ta, tb;
  /* "bbbB": first byte lower-case = ancillary-bit set? bit 29 is in the first byte (0x20): make both critical */
  b.type = "BBBB";
  pthread_create(&ta, NULL, leaker, &a); pthread_create(&tb, NULL, leaker, &b); pthread_join(ta, NULL); pthread_join(tb, NULL);
  fprintf(out, "reason_leaks_thread_a=%ld thread_b=%ld\n", a.leaks, b.leaks);
  fprintf(stderr, "threads=%d iterations=%d files=%d self-inconsistent results=%ld reason leaks=%ld+%ld\n", nthreads, iters, nblobs, selfbad, a.leaks, b.leaks);
  fclose(out); return (selfbad || a.leaks || b.leaks) ? 1 : 0;
}
