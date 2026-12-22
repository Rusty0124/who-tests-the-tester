#!/usr/bin/env python3
"""Summarises upstream test runs: C vs Rust shim, per program and case. Usage: upstream_summary.py <evidence-dir>
A case that passes on the C must pass on the shim, unless its input format is not translated yet (reported as
'unsupported', never as a pass). Programs with zero cases count as zero."""
import json, pathlib, sys, collections, importlib.util
ROOT = pathlib.Path(__file__).resolve().parent.parent
TOOLS = pathlib.Path(__file__).resolve().parent
# One shared classifier: evidence_lib.family, which maps an absolute case path from another
# checkout to the same repo-relative tail. report.py uses the same function (via its own copy).
_spec = importlib.util.spec_from_file_location("evidence_lib", TOOLS / "evidence_lib.py")
_EL = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_EL)
ev = pathlib.Path(sys.argv[1])
translated = set((ROOT / "targets/stb_image/translated_families.txt").read_text().split())

def family(path):
    return _EL.family(path)

def load(impl):
    f = ev / f"upstream_{impl}_cases.tsv"
    d = {}
    if f.exists():
        for l in f.read_text().splitlines():
            a = l.split("\t")
            if len(a) == 3: d[(a[0], a[1])] = a[2]
    return d

c, s = load("c"), load("shim")
progs = collections.OrderedDict()
for (prog, case), res in c.items():
    e = progs.setdefault(prog, collections.Counter())
    e["cases"] += 1
    if res != "PASS":
        e["c_fail"] += 1; continue
    e["c_pass"] += 1
    fam = family(case) if prog != "png_regress" else "png"
    sres = s.get((prog, case))
    if fam not in translated: e["unsupported"] += 1      # never counted as a pass, even if the program happens not to crash
    elif sres == "PASS": e["shim_pass"] += 1
    else: e["shim_fail"] += 1
meta = json.loads((ev / "upstream_c.json").read_text())["programs"] if (ev / "upstream_c.json").exists() else {}
out = {"programs": {}, "totals": collections.Counter()}
for k, v in meta.items():
    e = progs.get(k, collections.Counter())
    out["programs"][k] = {"cases": e["cases"], "c_pass": e["c_pass"], "c_fail": e["c_fail"], "shim_pass": e["shim_pass"],
                          "unsupported_not_translated": e["unsupported"], "shim_fail": e["shim_fail"], "note": v.get("note", "")}
    for kk in ("cases", "c_pass", "shim_pass", "unsupported", "shim_fail"): out["totals"][kk] += e[kk]
out["totals"] = dict(out["totals"])
if "--check" in sys.argv[2:]:
    want = json.dumps(out, indent=1)
    f = ev / "upstream_summary.json"
    have = f.read_text() if f.exists() else ""
    if have != want:
        print("upstream_summary.json: DIFFERS from a fresh regeneration from the raw tsv")
        sys.exit(1)
    print("upstream_summary.json: byte-identical to a fresh regeneration")
else:
    (ev / "upstream_summary.json").write_text(json.dumps(out, indent=1))
for k, v in out["programs"].items():
    print(f"{k:<18} cases={v['cases']:<4} C-pass={v['c_pass']:<4} shim-pass={v['shim_pass']:<4} unsupported(not translated)={v['unsupported_not_translated']:<3} shim-FAIL={v['shim_fail']}  [{v['note']}]")
t = out["totals"]
print(f"TOTAL: {t['shim_pass']} shim passes of {t['c_pass']} C passes; {t['unsupported']} unsupported (not translated); {t['shim_fail']} shim failures")
sys.exit(1 if t["shim_fail"] else 0)
