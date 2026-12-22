#!/usr/bin/env python3
"""sbbench output (+ C-driver timings of shim / c2rust) -> evidence/<t>/bench_summary.json."""
import json, sys, pathlib, math
ROOT = pathlib.Path(__file__).resolve().parent.parent
t = sys.argv[1]
ev = ROOT / "evidence" / t
b = json.loads((ev / "bench.json").read_text())
def load_ext(name):
    p = ev / f"bench_ext_{name}.txt"
    if not p.exists(): return None
    return {l.split()[0].removesuffix(".png"): float(l.split()[1]) for l in p.read_text().splitlines() if l.strip()}
ext = {k: load_ext(k) for k in ("c", "shim", "c2rust")}
gm = lambda xs: math.exp(sum(math.log(x) for x in xs) / len(xs)) if xs else None
med = lambda xs: sorted(xs)[len(xs) // 2] if xs else None
out = {"flags": b["flags"], "results": [{"name": r["name"], "ratio": r["ratio"], "c_ns": r["c_o2_ns"], "core_ns": r["core_ns"],
        "shim_ratio": r["shim_ratio"], "ratio_vs_o3": r["ratio_vs_o3"]} for r in b["results"]], "groups": b["groups"]}
c = ext["c"]
if c:
    for k in ("shim", "c2rust"):
        e = ext[k]
        if e:
            rs = {n: e[n] / c[n] for n in c if n in e}
            out[f"ext_{k}_ratios"] = rs
            out[f"ext_{k}_geomean"] = gm(list(rs.values()))
out["core_geomean"] = gm([r["ratio"] for r in b["results"]])
out["core_median"] = med([r["ratio"] for r in b["results"]])
(ev / "bench_summary.json").write_text(json.dumps(out, indent=1))
print(json.dumps({k: v for k, v in out.items() if k.endswith("geomean") or k.startswith("core_")}))
