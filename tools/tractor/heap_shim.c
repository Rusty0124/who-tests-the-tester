/* LD_PRELOAD heap shim for the TRACTOR uninitialised-memory check.
 * TRACTOR_FILL=zero fills new memory with 0x00; TRACTOR_FILL=pattern fills with 0xA5.
 * malloc and the aligned allocators fill the full usable block; realloc fills only bytes grown.
 * calloc is left alone (C guarantees zero). */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <malloc.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

extern void *__libc_malloc(size_t);
extern void *__libc_calloc(size_t, size_t);
extern void *__libc_realloc(void *, size_t);
extern void __libc_free(void *);
extern void *__libc_memalign(size_t, size_t);

static unsigned char fill_byte(void)
{
    const char *e = getenv("TRACTOR_FILL");
    return (e && strcmp(e, "pattern") == 0) ? 0xA5 : 0x00;
}

static void fill(void *p)
{
    if (p)
        memset(p, fill_byte(), malloc_usable_size(p));
}

void *malloc(size_t n)
{
    void *p = __libc_malloc(n);
    fill(p);
    return p;
}

void *calloc(size_t n, size_t s)
{
    return __libc_calloc(n, s);
}

void *realloc(void *p, size_t n)
{
    size_t old = p ? malloc_usable_size(p) : 0;
    void *q = __libc_realloc(p, n);
    if (q) {
        size_t now = malloc_usable_size(q);
        if (now > old)
            memset((char *)q + old, fill_byte(), now - old);
    }
    return q;
}

void free(void *p)
{
    __libc_free(p);
}

int posix_memalign(void **out, size_t align, size_t n)
{
    static int (*real)(void **, size_t, size_t);
    if (!real)
        real = dlsym(RTLD_NEXT, "posix_memalign");
    int r = real(out, align, n);
    if (r == 0)
        fill(*out);
    return r;
}

void *aligned_alloc(size_t align, size_t n)
{
    static void *(*real)(size_t, size_t);
    if (!real)
        real = dlsym(RTLD_NEXT, "aligned_alloc");
    void *p = real(align, n);
    fill(p);
    return p;
}

void *memalign(size_t align, size_t n)
{
    void *p = __libc_memalign(align, n);
    fill(p);
    return p;
}
