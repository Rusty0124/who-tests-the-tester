/* Harness-independent interop check: uses only the public cJSON.h API. Parses one file and dumps the results
 * (parse status, error offset, unformatted and formatted print) to an output file, so the original C build and the
 * Rust-shim build can be compared byte for byte. Usage: interop <in.json> <out> */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "cJSON.h"

int main(int argc, char **argv) {
  if (argc != 3) return 2;
  FILE *f = fopen(argv[1], "rb"); if (!f) return 2;
  fseek(f, 0, SEEK_END); long n = ftell(f); fseek(f, 0, SEEK_SET);
  char *buf = malloc((size_t)n + 1); if (!buf || fread(buf, 1, (size_t)n, f) != (size_t)n) return 2;
  buf[n] = 0; fclose(f);
  FILE *o = fopen(argv[2], "wb"); if (!o) return 2;
  const char *end = NULL;
  cJSON *j = cJSON_ParseWithLengthOpts(buf, (size_t)n, &end, 0);
  fprintf(o, "parse=%d end=%ld\n", j != NULL, end ? (long)(end - buf) : -1L);
  if (j) {
    char *u = cJSON_PrintUnformatted(j), *p = cJSON_Print(j);
    fprintf(o, "unformatted=%s\nformatted=%s\n", u ? u : "(null)", p ? p : "(null)");
    cJSON_free(u); cJSON_free(p); cJSON_Delete(j);
  }
  fclose(o); free(buf);
  return 0;
}
