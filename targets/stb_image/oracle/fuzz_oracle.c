/* In-process C oracle for the cargo-fuzz differential targets: the same request processor as the worker,
 * with STBI_ASSERT turned into a longjmp so a C assertion failure is reported instead of aborting the fuzzer. */
#include <setjmp.h>
static jmp_buf sb_jb;
#define STBI_ASSERT(x) do { if (!(x)) longjmp(sb_jb, 1); } while (0)
#include "worker_core.h"

/* returns 0 on success (response in *resp/*rl), 1 if the C library hit an assertion */
int sb_oracle_process(const uint8_t *req, uint32_t len, const uint8_t **resp, size_t *rl) {
  if (setjmp(sb_jb)) return 1;
  process_request(req, len);
  *resp = rbuf + 4; *rl = rlen - 4;
  return 0;
}
