Zero-filled heap. On corrupt JPEGs the C reads memory it never initialized, and the Rust matches only the calloc build. Do you call this:
(a) “C unspecified behavior; Rust is deterministic”, or
(b) a “deliberate fix”?
A: Accuracy and Reading uninitialized memory in C is not merely "unspecified"—it is Undefined Behavior under the C standard.

Untranslated formats. Either:
(a) the shim falls back to the original C, so it really is drop-in, or
(b) you keep returning NULL and call it a “PNG/JPEG-only replacement”.
A Keep drop in PNG to JPEG only is not enough

Rules added after the results came in (calloc/-fwrapv, the JPEG exclusion rule, the fuzz crash exclusion). Either:
(a) keep them and disclose each one as a post-hoc amendment, or
(b) treat the affected results as provisional until they’re re-run under rules registered beforehand.
Both : disclose now, and re-run in the long-run explicitly flag the data with a "Post-Hoc Amendment" disclaimer.

JPEG in the headline. JPEG doesn’t meet its pre-registered criteria: under 1M cases, fuzzing not met, never mutation-tested. Do you:
(a) keep it in “What the evidence says” with a clear “criteria not met” label, or
(b) move it to a separate “partial” section?
B: partial data is still usefull but it's not enough.

| Finding                                                        | Source       | Your mark           | Why (short) |
| report.py stale inputs, fake revision check                    | Audit #1     | fix now             | Tool defect: wrong output, fix the code |
| report.py name collision, dropped lines, median                | Audit #5-7   | fix now             | Tool defect: wrong output, fix the code |
| README fuzz "no crashes"                                       | Audit #2, RT | reword              | Runs did produce crashes/OOM; keep the count, drop "no crashes" |
| README 975k JPEG framing                                       | Audit #3, RT | reword              | Number is real but the framing overstates coverage |
| 54 -> 51 (README, PROJECT_GUIDE)                               | Audit #4, RT | fix now             | Plain wrong number in two docs; correct it |
| Upstream issues: README vs FINDINGS/MORNING contradiction      | Audit        | fix now             | Docs disagree; align to the correct statement |
| Mutation score covers only the PNG slice                       | Audit #12,RT | accept and disclose | Scope limit is real; state it wherever the score appears |
| 1.5% figure has no stated denominator                          | Audit, RT    | reword              | Value fine; add the denominator |
| 400 generated corpus files not checked in                      | Audit, RT    | accept and disclose | Corpus is not in the repo; say so (or check them in) |
| BENCHMARK figures with no log (T,B,RAM,disk,6.8 GB,1212)       | Audit #10    | later               | Needs a measurement/log run, not a wording fix |
| BENCHMARK L38 cites the stale 40% run; L47 says 4, was 23      | Audit #8-9   | fix now             | Stale citation + wrong count; correct both lines |
| Report's embedded FINDINGS numbers (20000, 400k)               | Audit #11    | fix now             | Stale numbers baked into th
| 
