/* JPEG timing over the public C API. argv[1] is a list file, one path per line.
 * Prints path<TAB>ns, median of 9 batches, calibrated to ~40 ms.
 * Build with -DWITH_IMPL for the original C; link the Rust shim for a shim run. */
#ifdef WITH_IMPL
#define STB_IMAGE_IMPLEMENTATION
#endif
#include "stb_image.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

static double now(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return t.tv_sec * 1e9 + t.tv_nsec;
}
static int cmpd(const void *a, const void *b) {
    double x = *(const double *)a, y = *(const double *)b;
    return x < y ? -1 : x > y;
}
static volatile size_t sink;
static int once(const unsigned char *d, int len) {
    int x, y, n;
    unsigned char *p = stbi_load_from_memory(d, len, &x, &y, &n, 0);
    int ok = p != NULL;
    if (p) sink += (size_t)x * (size_t)y;
    stbi_image_free(p);
    return ok;
}
int main(int argc, char **argv) {
    if (argc != 2) { fprintf(stderr, "usage: %s <list-file>\n", argv[0]); return 2; }
    FILE *lf = fopen(argv[1], "r");
    if (!lf) { perror("list"); return 2; }
    char line[4096];
    while (fgets(line, sizeof line, lf)) {
        line[strcspn(line, "\r\n")] = 0;
        if (!line[0]) continue;
        FILE *f = fopen(line, "rb");
        if (!f) { perror(line); return 2; }
        if (fseek(f, 0, SEEK_END) != 0) return 2;
        long len = ftell(f);
        if (len < 0) return 2;
        rewind(f);
        unsigned char *d = malloc((size_t)len);
        if (!d) return 2;
        if (fread(d, 1, (size_t)len, f) != (size_t)len) return 2;
        fclose(f);
        if (!once(d, (int)len)) {
            printf("%s\t-1\t0\n", line);
            free(d);
            continue;
        }
        double t0 = now();
        long it = 0;
        while (now() - t0 < 40e6) { once(d, (int)len); ++it; }
        if (it < 1) it = 1;
        double v[9];
        for (int b = 0; b < 9; ++b) {
            double s = now();
            for (long k = 0; k < it; ++k) once(d, (int)len);
            v[b] = (now() - s) / (double)it;
        }
        qsort(v, 9, sizeof(double), cmpd);
        printf("%s\t%.0f\t1\n", line, v[4]);
        free(d);
    }
    fclose(lf);
    return 0;
}
