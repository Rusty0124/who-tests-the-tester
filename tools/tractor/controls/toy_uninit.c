#include <stdio.h>
#include <stdlib.h>

__attribute__((noinline)) static unsigned read_byte(const unsigned char *p, int i)
{
    return p[i];
}

int main(void)
{
    volatile int stack_value;
    unsigned char *heap = (unsigned char *)malloc(16);
    if (!heap) return 2;
    printf("%d %u\n", stack_value, read_byte(heap, 7));
    free(heap);
    return 0;
}
