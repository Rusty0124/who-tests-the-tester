/* Persistent differential-test worker: framed requests on stdin, framed responses on stdout (see worker_core.h). */
#include "worker_core.h"

int main(void) {
  uint8_t *req = NULL; size_t reqcap = 0;
  for (;;) {
    uint32_t len; readn(&len, 4);
    if (len > reqcap) { reqcap = len; req = realloc(req, reqcap); if (!req) _exit(4); }
    readn(req, len);
    process_request(req, len);
    writen(rbuf, rlen);
  }
}
