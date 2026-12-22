#!/usr/bin/env bash
# Run upstream's own tests against the original C and against the Rust shim.
# Usage: run_upstream_tests.sh <target> <evidence-dir>   -> <evidence-dir>/upstream_tests.json (+ raw logs)
set -u
ROOT="$(cd "$(dirname "$0")/.." && pwd)"; cd "$ROOT"
T="$1"; EVD="$2"; mkdir -p "$EVD"
B="$ROOT/build/upstream_$T"; rm -rf "$B"; mkdir -p "$B"
case "$T" in
heatshrink)
  U="$ROOT/targets/heatshrink/upstream"
  cargo build --release -q -p heatshrink-shim || exit 1
  SHIM="$ROOT/target/release/libheatshrink_rs.a"
  CF="-std=c99 -O2 -g -Wall -Wextra -DHEATSHRINK_DYNAMIC_ALLOC=1 -I$U"
  # --- original C (dynamic build) ---
  clang $CF -c "$U/heatshrink_encoder.c" -o "$B/enc.o" && clang $CF -c "$U/heatshrink_decoder.c" -o "$B/dec.o" || exit 1
  clang $CF -c "$U/test_heatshrink_dynamic.c" -o "$B/t.o" && clang $CF -c "$U/test_heatshrink_dynamic_theft.c" -o "$B/tt.o" || exit 1
  clang "$B/t.o" "$B/tt.o" "$B/enc.o" "$B/dec.o" -o "$B/test_c" || exit 1
  # --- Rust shim: same test objects, C encoder/decoder replaced by the shim ---
  clang "$B/t.o" "$B/tt.o" "$SHIM" -lpthread -ldl -lm -o "$B/test_shim" || exit 1
  # --- c2rust baseline (transpiled C, comparison only) ---
  cargo build --release -q --manifest-path "$ROOT/targets/heatshrink/c2rust_base/Cargo.toml" 2>/dev/null
  C2R="$ROOT/targets/heatshrink/c2rust_base/target/release/libheatshrink_c2rust.a"
  if [ -f "$C2R" ]; then clang "$B/t.o" "$B/tt.o" "$C2R" -lpthread -ldl -lm -o "$B/test_c2r" && timeout 600 "$B/test_c2r" > "$EVD/upstream_c2rust_dynamic.log" 2>&1; fi
  timeout 600 "$B/test_c"    > "$EVD/upstream_c_dynamic.log" 2>&1; rc_c=$?
  timeout 600 "$B/test_shim" > "$EVD/upstream_shim_dynamic.log" 2>&1; rc_s=$?
  # static-alloc suite: not supported by the shim (layout is the ABI) -> run on C only, report as unsupported
  clang -std=c99 -O2 -DHEATSHRINK_DYNAMIC_ALLOC=0 -I"$U" "$U/test_heatshrink_static.c" "$U/heatshrink_encoder.c" "$U/heatshrink_decoder.c" -o "$B/test_static_c" 2>/dev/null
  timeout 600 "$B/test_static_c" > "$EVD/upstream_c_static.log" 2>&1
  # --- supplementary (not upstream tests): CLI interop, C CLI vs shim CLI on the same files ---
  clang $CF -c "$U/heatshrink.c" -o "$B/cli.o" 2>/dev/null
  clang "$B/cli.o" "$B/enc.o" "$B/dec.o" -o "$B/hs_c" 2>/dev/null
  clang "$B/cli.o" "$SHIM" -lpthread -ldl -lm -o "$B/hs_shim" 2>/dev/null
  cli_ok=0; cli_n=0
  for f in "$U"/heatshrink_encoder.c "$U"/greatest.h "$ROOT"/target/release/hsdiff /usr/bin/clang; do
    [ -f "$f" ] || continue
    for w in "-w 8 -l 4" "-w 11 -l 4" "-w 14 -l 6"; do
      cli_n=$((cli_n+1))
      "$B/hs_c" -e $w "$f" "$B/c.hs" 2>/dev/null; "$B/hs_shim" -e $w "$f" "$B/s.hs" 2>/dev/null
      if cmp -s "$B/c.hs" "$B/s.hs"; then
        "$B/hs_c" -d $w "$B/s.hs" "$B/back.bin" 2>/dev/null; "$B/hs_shim" -d $w "$B/c.hs" "$B/back2.bin" 2>/dev/null
        if cmp -s "$f" "$B/back.bin" && cmp -s "$f" "$B/back2.bin"; then cli_ok=$((cli_ok+1)); fi
      fi
    done
  done
  python3 -I - "$EVD" "$rc_c" "$rc_s" "$cli_ok" "$cli_n" <<'PY'
import re, json, sys
evd, rc_c, rc_s, cli_ok, cli_n = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), int(sys.argv[4]), int(sys.argv[5])
def parse(p):
    t = open(p).read()
    m = re.findall(r"^Total: (\d+) tests.*\nPass: (\d+), fail: (\d+), skip: (\d+)", t, re.M)
    suites = re.findall(r"^\* Suite (\w+):\n(?:.*\n)*?(\d+) tests - (\d+) pass, (\d+) fail", t, re.M)
    return (int(m[-1][0]), int(m[-1][1]), int(m[-1][2])) if m else (0, 0, 0), suites
(c_t, c_p, c_f), c_suites = parse(f"{evd}/upstream_c_dynamic.log")
(s_t, s_p, s_f), s_suites = parse(f"{evd}/upstream_shim_dynamic.log")
(st_t, st_p, st_f), _ = parse(f"{evd}/upstream_c_static.log")
import os
(c2_t, c2_p, c2_f), _ = parse(f"{evd}/upstream_c2rust_dynamic.log") if os.path.exists(f"{evd}/upstream_c2rust_dynamic.log") else ((0, 0, 0), [])
cs = {n: (int(a), int(b)) for n, a, b, _ in c_suites}; ss = {n: (int(a), int(b)) for n, a, b, _ in s_suites}
suites = [{"suite": f"dynamic/{n}", "c": f"{cs[n][1]}/{cs[n][0]} pass", "shim": f"{ss.get(n,(0,0))[1]}/{ss.get(n,(0,0))[0]} pass", "class": "public API"} for n in cs]
suites.append({"suite": "static (test_heatshrink_static)", "c": f"{st_p}/{st_t} pass", "shim": "not supported", "class": "unsupported (static-alloc ABI = struct layout)"})
suites.append({"suite": "supplementary: CLI interop C vs shim (not upstream)", "c": "-", "shim": f"{cli_ok}/{cli_n} byte-identical + cross-decode", "class": "supplementary"})
json.dump({"c_total_public": c_t, "c_pass_public": c_p, "shim_total": s_t, "shim_pass": s_p, "shim_fail": s_f, "shim_exit": rc_s, "c_exit": rc_c,
           "c2rust_total": c2_t, "c2rust_pass": c2_p, "c2rust_fail": c2_f, "internal": 0, "unsupported": st_t, "suites": suites, "cli_ok": cli_ok, "cli_n": cli_n}, open(f"{evd}/upstream_tests.json", "w"), indent=1)
print(open(f"{evd}/upstream_tests.json").read())
PY
  ;;
cjson)
  U="$ROOT/targets/cjson/upstream"
  cargo build --release -q -p cjson-shim || exit 1
  SHIM="$ROOT/target/release/libcjson_rs.a"
  DEFS="-DCJSON_API_VISIBILITY -DCJSON_EXPORT_SYMBOLS -DENABLE_LOCALES"
  CF="-std=gnu99 -O2 -g -w $DEFS"
  # public view: copies of the test sources (verified identical) + stub ../cJSON.c (see tools/cjson_public_view/cJSON.c)
  PV="$B/pubview"; mkdir -p "$PV/tests"
  cp "$U/cJSON.h" "$U/cJSON_Utils.h" "$PV/"; cp "$ROOT/tools/cjson_public_view/cJSON.c" "$PV/cJSON.c"
  cp -r "$U/tests/unity" "$PV/tests/unity"; cp "$U/tests/common.h" "$U/tests/"*.c "$PV/tests/"; cp "$U/test.c" "$PV/test.c"
  for f in "$U"/tests/*.c "$U/tests/common.h" "$U/test.c"; do cmp -s "$f" "$PV/tests/$(basename "$f")" || cmp -s "$f" "$PV/$(basename "$f")" || { echo "test source copy differs: $f"; exit 1; }; done
  clang $CF -I"$U" -c "$U/cJSON.c" -o "$B/cjson_c.o" || exit 1
  clang $CF -I"$U" -c "$U/cJSON_Utils.c" -o "$B/utils.o" || exit 1
  clang -O2 -w -I"$U/tests/unity/src" -c "$U/tests/unity/src/unity.c" -o "$B/unity.o" || exit 1
  mkdir -p "$B/work"; cp -r "$U/tests/inputs" "$B/work/inputs"; cp -r "$U/tests/json-patch-tests" "$B/work/json-patch-tests"
  PROGS="parse_examples parse_number parse_hex4 parse_string parse_array parse_object parse_value print_string print_number print_array print_object print_value misc_tests parse_with_opts compare_tests cjson_add readme_examples minify_tests"
  UTILS="json_patch_tests old_utils_tests misc_utils_tests"
  for impl in c shim internal; do : > "$EVD/upstream_$impl.log"; done
  for t in $PROGS $UTILS cJSON_test; do
    if [ "$t" = cJSON_test ]; then psrc="$PV/test.c"; osrc="$U/test.c"; else psrc="$PV/tests/$t.c"; osrc="$U/tests/$t.c"; fi
    extra=""; case " $UTILS " in *" $t "*) extra="$B/utils.o";; esac
    if clang $CF -I"$PV" -I"$PV/tests" -I"$PV/tests/unity/src" -I"$PV/tests/unity/examples" -c "$psrc" -o "$B/$t.pub.o" 2> "$B/$t.pub.err"; then
      # public-API-only: run the very same object against the original C and against the Rust shim
      clang "$B/$t.pub.o" $extra "$B/unity.o" "$B/cjson_c.o" -lm -o "$B/${t}_c" 2> "$B/$t.linkc.err"
      clang "$B/$t.pub.o" $extra "$B/unity.o" "$SHIM" -lm -lpthread -ldl -o "$B/${t}_shim" 2> "$B/$t.links.err"
      for impl in c shim; do
        { echo "=== $t"; ( cd "$B/work" && timeout 120 "$B/${t}_$impl" 2>&1 ); echo "=== $t EXIT $?"; } >> "$EVD/upstream_$impl.log"
      done
    else
      # internal: includes/uses cJSON.c internals; can only run against the C implementation
      clang $CF -I"$U" -I"$U/tests" -I"$U/tests/unity/src" -I"$U/tests/unity/examples" -c "$osrc" -o "$B/$t.int.o" 2> "$B/$t.int.err"
      clang "$B/$t.int.o" $extra "$B/unity.o" -lm -o "$B/${t}_int" 2>> "$B/$t.int.err"
      { echo "=== $t"; ( cd "$B/work" && timeout 120 "$B/${t}_int" 2>&1 ); echo "=== $t EXIT $?"; } >> "$EVD/upstream_internal.log"
    fi
  done
  python3 -I - "$EVD" "$PROGS $UTILS cJSON_test" "$UTILS" <<'PY'
import re, json, sys
evd, progs, utils = sys.argv[1], sys.argv[2].split(), sys.argv[3].split()
def parse(path):
    txt = open(path).read()
    res = {}
    for block in re.split(r"^=== (?=\S+)", txt, flags=re.M)[1:]:
        name = block.split()[0]
        m = re.search(r"(\d+) Tests (\d+) Failures (\d+) Ignored", block)
        ex = re.search(r"EXIT (\d+)", block)
        d = res.setdefault(name, {"tests": 0, "failures": 0, "exit": -1})
        if m: d["tests"], d["failures"] = int(m.group(1)), int(m.group(2))
        if ex: d["exit"] = int(ex.group(1))
    return res
c, sh, it = parse(f"{evd}/upstream_c.log"), parse(f"{evd}/upstream_shim.log"), parse(f"{evd}/upstream_internal.log")
fmt = lambda a: f"{a.get('tests',0)-a.get('failures',0)}/{a.get('tests',0)} cases, exit {a.get('exit')}"
suites = []; pub = [p for p in progs if p in c]; internal = [p for p in progs if p in it]
for p in progs:
    if p in c:
        suites.append({"suite": p + (" (+C cJSON_Utils.c)" if p in utils else ""), "c": fmt(c[p]), "shim": fmt(sh.get(p, {})), "class": "public API"})
    else:
        suites.append({"suite": p, "c": fmt(it.get(p, {})), "shim": "n/a", "class": "internal (uses cJSON.c internals)"})
c_ok = sum(1 for p in pub if c[p]["exit"] == 0)
s_ok = sum(1 for p in pub if sh.get(p, {}).get("exit") == 0)
json.dump({"c_total_public": len(pub), "c_pass_public": c_ok, "shim_total": len(pub), "shim_pass": s_ok,
           "shim_fail": len(pub) - s_ok, "internal": len(internal), "internal_c_pass": sum(1 for p in internal if it[p]["exit"] == 0),
           "unsupported": 0, "unit": "test programs (exit code 0); Unity case counts per suite",
           "c_cases_public": sum(c[p]["tests"] - c[p]["failures"] for p in pub), "shim_cases_public": sum(sh.get(p, {}).get("tests", 0) - sh.get(p, {}).get("failures", 0) for p in pub),
           "suites": suites}, open(f"{evd}/upstream_tests.json", "w"), indent=1)
print(json.dumps({k: v for k, v in json.load(open(f"{evd}/upstream_tests.json")).items() if k != "suites"}, indent=1))
for x in suites: print(x["suite"], "|", x["class"], "|", x["c"], "|", x["shim"])
PY
  ;;
*) echo "unknown target $T"; exit 2;;
esac
