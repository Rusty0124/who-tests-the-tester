#ifdef WITH_IMPL
#define STB_IMAGE_IMPLEMENTATION
#endif
#include "stb_image.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int main(int argc, char **argv) {
    setvbuf(stdout, NULL, _IONBF, 0);
    if (argc != 3) { fprintf(stderr, "usage: %s <info|load> <file>\n", argv[0]); return 2; }
    FILE *f = fopen(argv[2], "rb");
    if (!f) { perror(argv[2]); return 2; }
    if (fseek(f, 0, SEEK_END) != 0) return 2;
    long len = ftell(f);
    if (len < 8) { fprintf(stderr, "artifact shorter than the 8-byte control header\n"); return 2; }
    rewind(f);
    unsigned char *d = malloc((size_t)len);
    if (!d) return 2;
    if (fread(d, 1, (size_t)len, f) != (size_t)len) return 2;
    fclose(f);
    const unsigned char *payload = d + 8;
    int plen = (int)len - 8;
    int op = d[0] % 8, req_comp = d[1] % 6, flags = d[2] & 7, mode = d[3] & 1;
    int x = 0, y = 0, n = 0;
    if (mode != 0) { printf("mode=cb unsupported\n"); return 2; }
    if (strcmp(argv[1], "info") == 0) {
        int ok = stbi_info_from_memory(payload, plen, &x, &y, &n);
        printf("op=%d req_comp=%d flags=%d mode=%d info=%d dims=%dx%d comp=%d\n", op, req_comp, flags, mode, ok, x, y, n);
    } else {
        stbi_set_flip_vertically_on_load((flags & 1) != 0);
        stbi_set_unpremultiply_on_load((flags & 2) != 0);
        void *p = NULL;
        if (op <= 2) p = stbi_load_from_memory(payload, plen, &x, &y, &n, req_comp);
        else if (op == 3) p = stbi_load_16_from_memory(payload, plen, &x, &y, &n, req_comp);
        else if (op == 4) p = stbi_loadf_from_memory(payload, plen, &x, &y, &n, req_comp);
        else if (op == 5) { int ok = stbi_info_from_memory(payload, plen, &x, &y, &n); printf("op=5 info=%d dims=%dx%d comp=%d\n", ok, x, y, n); return 0; }
        else if (op == 6) { int ok = stbi_is_16_bit_from_memory(payload, plen); printf("op=6 is16=%d\n", ok); return 0; }
        else { int ok = stbi_is_hdr_from_memory(payload, plen); printf("op=7 ishdr=%d\n", ok); return 0; }
        if (p) {
            printf("op=%d req_comp=%d flags=%d mode=%d load=success dims=%dx%d comp=%d\n", op, req_comp, flags, mode, x, y, n);
            stbi_image_free(p);
        } else {
            const char *r = stbi_failure_reason();
            printf("op=%d req_comp=%d flags=%d mode=%d load=error reason=%s\n", op, req_comp, flags, mode, r ? r : "null");
        }
    }
    free(d);
    return 0;
}
